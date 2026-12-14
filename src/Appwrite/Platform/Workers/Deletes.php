<?php

namespace Appwrite\Platform\Workers;

use Appwrite\Alert\Monitors;
use Appwrite\Bus\Events\RuleDeleted;
use Appwrite\Deletes\Identities;
use Appwrite\Deletes\Targets;
use Appwrite\Deployment\Deployments;
use Appwrite\Deployment\Retention;
use Appwrite\Deployment\Retention\Reason;
use Appwrite\Distribution\Artifact\Status as ArtifactStatus;
use Appwrite\Distribution\Build\Status as BuildStatus;
use Appwrite\Distribution\Builds;
use Appwrite\Distribution\Platform;
use Appwrite\Distribution\Schedules;
use Appwrite\Distribution\Submission\Status as SubmissionStatus;
use Appwrite\Distribution\Submissions;
use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Message\Usage;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\DistributionBuild as DistributionBuildPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Execution\Store;
use Appwrite\Extend\Exception;
use Appwrite\Logs\Logs;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Modules\Videos\Base as VideosBase;
use Appwrite\Presences\State as PresenceState;
use Appwrite\Storage\Uploads;
use Appwrite\Usage\Connection as UsageConnection;
use Appwrite\Usage\Context as UsageContext;
use Executor\Executor;
use OpenRuntimes\Orchestrator\Jobs;
use Throwable;
use Utopia\Abuse\Adapter\TimeLimit\Database as AbuseDatabase;
use Utopia\Bus\Bus;
use Utopia\Cache\Adapter\Filesystem;
use Utopia\Cache\Adapter\Storage;
use Utopia\Cache\Cache;
use Utopia\Cdn\Certificates\Provider;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Exception\Conflict;
use Utopia\Database\Exception\Restricted;
use Utopia\Database\Exception\Structure;
use Utopia\Database\Query;
use Utopia\DSN\DSN;
use Utopia\Lock\Distributed;
use Utopia\Lock\Exception\Contention as LockContention;
use Utopia\Platform\Action;
use Utopia\Pools\Group;
use Utopia\Queue\Message;
use Utopia\Span\Span;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\Storage\Device\Telemetry as TelemetryDevice;
use Utopia\Storage\Exception\NotFoundException;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Usage\Tenant as UsageTenant;

use function Swoole\Coroutine\batch;

class Deletes extends Action
{
    protected array $selects = ['$sequence', '$id', '$collection', '$permissions', '$updatedAt'];
    public const PROCESSING_STUCK_RETENTION_SECONDS = 3 * 24 * 60 * 60; // 3 days

    private const UPLOAD_ABORT_ATTEMPTS = 3; // Daily runs before a failing abort falls back to deleting the path

    private const DEPLOYMENT_BATCH_SIZE = 50; // Deployments carry build logs, a default batch of full rows exceeds the worker memory limit

    /**
     * How long a review may stay queued or processing without a report before maintenance fails
     * it. A review takes minutes; one this old was lost by the review service, whose worker died
     * under it on every delivery the queue allowed.
     */
    private const REVIEW_STUCK_RETENTION_SECONDS = 12 * 60 * 60; // 12 hours

    public static function getName(): string
    {
        return 'deletes';
    }

    /**
     * @throws Exception
     */
    public function __construct()
    {
        $this
            ->desc('Deletes worker')
            ->inject('message')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('getDatabasesDB')
            ->inject('deviceForFiles')
            ->inject('deviceForFunctions')
            ->inject('deviceForSites')
            ->inject('deviceForBuilds')
            ->inject('deviceForVideos')
            ->inject('deviceForDistribution')
            ->inject('telemetry')
            ->inject('mqtt')
            ->inject('certificates')
            ->inject('executor')
            ->inject('executionRetention')
            ->inject('executionsRetentionCount')
            ->inject('deploymentRetention')
            ->inject('publisherForDeletes')
            ->inject('publisherForUsage')
            ->inject('bus')
            ->inject('executionStore')
            ->inject('queueForRealtime')
            ->inject('distributionBuilds')
            ->inject('locks')
            ->inject('logs')
            ->inject('uploads')
            ->inject('jobsForDistribution')
            ->inject('jobsForDistributionSigning')
            ->inject('platform')
            ->inject('publisherForDistributionBuilds')
            ->inject('cache')
            ->inject('pools');

        if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted') {
            $this
                ->inject('usageConnection')
                ->callback($this->actionWithUsage(...));
            return;
        }

        $this->callback($this->action(...));
    }

    public function actionWithUsage(
        Message $message,
        Document $project,
        Database $dbForPlatform,
        callable $getProjectDB,
        callable $getDatabasesDB,
        Device $deviceForFiles,
        Device $deviceForFunctions,
        Device $deviceForSites,
        Device $deviceForBuilds,
        Device $deviceForVideos,
        Device $deviceForDistribution,
        Telemetry $telemetry,
        Mqtt $mqtt,
        Provider $certificates,
        Executor $executor,
        string $executionRetention,
        int $executionsRetentionCount,
        Retention $deploymentRetention,
        DeletePublisher $publisherForDeletes,
        UsagePublisher $publisherForUsage,
        Bus $bus,
        Store $executionStore,
        Realtime $queueForRealtime,
        Builds $distributionBuilds,
        callable $locks,
        Logs $logs,
        Uploads $uploads,
        Jobs $jobsForDistribution,
        Jobs $jobsForDistributionSigning,
        array $platform,
        DistributionBuildPublisher $publisherForDistributionBuilds,
        Cache $cache,
        Group $pools,
        UsageConnection $usageConnection,
    ): void {
        $payload = $message->getPayload();
        $deleteMessage = DeleteMessage::fromArray($payload);
        $document = $deleteMessage->document ?? new Document();
        $tenants = $usageConnection->isEnabled()
            ? $this->usageTenants($deleteMessage->type, $document, $dbForPlatform)
            : [];

        // Purge before the delete: the project records are the only mapping
        // back to their tenants, so a purge failure must fail the message
        // while a retry can still resolve them.
        $this->purgeUsage($usageConnection, $tenants);

        $this->action(
            $message,
            $project,
            $dbForPlatform,
            $getProjectDB,
            $getDatabasesDB,
            $deviceForFiles,
            $deviceForFunctions,
            $deviceForSites,
            $deviceForBuilds,
            $deviceForVideos,
            $deviceForDistribution,
            $telemetry,
            $mqtt,
            $certificates,
            $executor,
            $executionRetention,
            $executionsRetentionCount,
            $deploymentRetention,
            $publisherForDeletes,
            $publisherForUsage,
            $bus,
            $executionStore,
            $queueForRealtime,
            $distributionBuilds,
            $locks,
            $logs,
            $uploads,
            $jobsForDistribution,
            $jobsForDistributionSigning,
            $platform,
            $publisherForDistributionBuilds,
            $cache,
            $pools,
        );

        // Sweep rows that landed between the purge and the delete. The
        // mapping is gone now, so a failure here strands only in-flight
        // stragglers; log it rather than failing a delete that completed.
        try {
            $this->purgeUsage($usageConnection, $tenants);
        } catch (Throwable $th) {
            Console::error('Failed to sweep usage tenants after delete: ' . $th->getMessage());
            Span::add('usage.sweep.status', 'failure');
            Span::add('usage.sweep.error', $th->getMessage());
            Span::add('usage.sweep.exception', $th::class);
            Span::add('usage.sweep.tenants', \implode(',', $tenants));
            Span::add('usage.sweep.delete_type', $deleteMessage->type);
            Span::add('project.id', $project->getId());
        }
    }

    /**
     * @param list<string> $tenants
     * @throws \RuntimeException
     */
    protected function purgeUsage(UsageConnection $usageConnection, array $tenants): void
    {
        if ($tenants === []) {
            return;
        }

        $usage = $usageConnection->getUsage();
        foreach ($tenants as $tenant) {
            if (!(new UsageTenant($usage, $tenant))->purge()) {
                throw new \RuntimeException('Usage purge returned false for tenant: ' . $tenant);
            }
        }
    }

    /**
     * Collect usage tenants before the delete runs. Team-owned projects are
     * removed from the platform DB inside the action, so sequences must be
     * captured while those documents still exist.
     *
     * @return list<string>
     */
    protected function usageTenants(string $type, Document $document, Database $dbForPlatform): array
    {
        if ($type === DELETE_TYPE_DOCUMENT && $document->getCollection() === DELETE_TYPE_PROJECTS) {
            $tenant = (string) $document->getSequence();
            return $tenant === '' ? [] : [$tenant];
        }

        if ($type !== DELETE_TYPE_TEAM_PROJECTS || $document->getSequence() === '') {
            return [];
        }

        $projects = $dbForPlatform->find('projects', [
            Query::equal('teamInternalId', [$document->getSequence()]),
            Query::equal('region', [System::getEnv('_APP_REGION', 'default')]),
        ]);

        $tenants = [];
        foreach ($projects as $project) {
            $tenant = (string) $project->getSequence();
            if ($tenant !== '') {
                $tenants[] = $tenant;
            }
        }

        return $tenants;
    }

    /**
     * @throws Exception
     * @throws Throwable
     */
    public function action(
        Message $message,
        Document $project,
        Database $dbForPlatform,
        callable $getProjectDB,
        callable $getDatabasesDB,
        Device $deviceForFiles,
        Device $deviceForFunctions,
        Device $deviceForSites,
        Device $deviceForBuilds,
        Device $deviceForVideos,
        Device $deviceForDistribution,
        Telemetry $telemetry,
        Mqtt $mqtt,
        Provider $certificates,
        Executor $executor,
        string $executionRetention,
        int $executionsRetentionCount,
        Retention $deploymentRetention,
        DeletePublisher $publisherForDeletes,
        UsagePublisher $publisherForUsage,
        Bus $bus,
        Store $executionStore,
        Realtime $queueForRealtime,
        Builds $distributionBuilds,
        ?callable $locks = null,
        ?Logs $logs = null,
        ?Uploads $uploads = null,
        ?Jobs $jobsForDistribution = null,
        ?Jobs $jobsForDistributionSigning = null,
        ?array $platform = null,
        ?DistributionBuildPublisher $publisherForDistributionBuilds = null,
        ?Cache $cache = null,
        ?Group $pools = null,
    ): void {
        $payload = $message->getPayload();

        if (empty($payload)) {
            throw new Exception('Missing payload');
        }

        $deleteMessage = DeleteMessage::fromArray($payload);
        $type = $deleteMessage->type;
        $datetime = $deleteMessage->datetime;
        $resource = $deleteMessage->resource;
        $resourceType = $deleteMessage->resourceType;
        $document = $deleteMessage->document ?? new Document();

        Span::add('project.id', $project->getId());
        Span::add('type', $type);

        // The project was deleted after the job was queued: getProjectDB() refuses it, and its own deletion removes its data.
        if ($project->isEmpty() && !$this->runsWithoutProject(\strval($type), $document)) {
            Span::add('project.id', $deleteMessage->project?->getId() ?? '');
            Span::add('skipped', 'deleted');
            return;
        }

        switch (\strval($type)) {
            case DELETE_TYPE_DOCUMENT:
                switch ($document->getCollection()) {
                    case DELETE_TYPE_PROJECTS:
                        $this->deleteProject($dbForPlatform, $getProjectDB, $getDatabasesDB, $telemetry, $certificates, $document, $bus, $executionStore, $logs, $jobsForDistribution, $jobsForDistributionSigning, $platform, $publisherForDistributionBuilds, $cache, $pools);
                        break;
                    case DELETE_TYPE_SITES:
                        $this->deleteSite($dbForPlatform, $getProjectDB, $deviceForSites, $deviceForBuilds, $deviceForFiles, $document, $certificates, $project, $bus, $executionStore, $logs);
                        break;
                    case DELETE_TYPE_FUNCTIONS:
                        $this->deleteFunction($dbForPlatform, $getProjectDB, $deviceForFunctions, $deviceForBuilds, $certificates, $document, $project, $executor, $bus, $executionStore, $logs);
                        break;
                    case DELETE_TYPE_DEPLOYMENTS:
                        $this->deleteDeployment($dbForPlatform, $getProjectDB, $deviceForFunctions, $deviceForSites, $deviceForBuilds, $deviceForFiles, $document, $certificates, $project, $executor, $bus);
                        break;
                    case DELETE_TYPE_USERS:
                        $this->deleteUser($getProjectDB, $document, $project, $mqtt, $queueForRealtime, $publisherForUsage);
                        break;
                    case DELETE_TYPE_TEAMS:
                        $this->deleteTeam($getProjectDB, $document, $project);
                        break;
                    case DELETE_TYPE_BUCKETS:
                        $this->deleteBucket($dbForPlatform, $getProjectDB, $deviceForFiles, $document, $project);
                        break;
                    case DELETE_TYPE_VIDEOS:
                        $this->deleteVideo($getProjectDB, $deviceForVideos, $document, $project);
                        break;
                    case DELETE_TYPE_VIDEOS_RENDITIONS:
                        $this->deleteVideoRendition($getProjectDB, $deviceForVideos, $document, $project);
                        break;
                    case DELETE_TYPE_VIDEOS_CAPTIONS:
                        $this->deleteVideoCaption($getProjectDB, $deviceForVideos, $document, $project);
                        break;
                    case DELETE_TYPE_INSTALLATIONS:
                        $this->deleteInstallation($dbForPlatform, $getProjectDB, $document, $project);
                        break;
                    case DELETE_TYPE_RULES:
                        $this->deleteRule($dbForPlatform, $document, $certificates, $bus);
                        break;
                    case DELETE_TYPE_TRANSACTIONS:
                        $this->deleteTransactionLogs($getProjectDB, $document, $project);
                        break;
                    case DELETE_TYPE_DISTRIBUTION_APPS:
                        $this->deleteDistributionApp($dbForPlatform, $getProjectDB, $deviceForDistribution, $distributionBuilds, $document, $project, $pools);
                        break;
                    case DELETE_TYPE_DISTRIBUTION_BUILDS:
                        $this->deleteDistributionBuild($dbForPlatform, $getProjectDB, $deviceForDistribution, $distributionBuilds, $document, $project);
                        break;
                    case DELETE_TYPE_DISTRIBUTION_ARTIFACTS:
                        $this->deleteDistributionArtifact($dbForPlatform, $deviceForDistribution, $distributionBuilds, $document, $project);
                        break;
                    case DELETE_TYPE_DISTRIBUTION_RELEASES:
                        $this->deleteDistributionRelease($dbForPlatform, $getProjectDB, $document, $project, $pools);
                        break;
                    default:
                        Console::error('No lazy delete operation available for document of type: ' . $document->getCollection());
                        break;
                }
                break;
            case DELETE_TYPE_FILES:
                if ($resource === null || $resource === '') {
                    throw new Exception('Missing file version path');
                }
                // The message owns an obsolete immutable path, never the current file ID.
                $deviceForFiles->delete($resource);
                break;
            case DELETE_TYPE_TEAM_PROJECTS:
                $this->deleteProjectsByTeam($dbForPlatform, $getProjectDB, $getDatabasesDB, $telemetry, $certificates, $document, $bus, $executionStore, $logs, $jobsForDistribution, $jobsForDistributionSigning, $platform, $publisherForDistributionBuilds, $cache, $pools);
                break;
            case DELETE_TYPE_EXECUTIONS:
                $this->deleteExecutionLogs($project, $getProjectDB, $executionRetention, executionStore: $executionStore);
                break;
            case DELETE_TYPE_EXECUTIONS_LIMIT:
                $resourceInternalId = $payload['resource'] ?? null;
                $resourceType = $payload['resourceType'] ?? null;
                if ($resourceInternalId) {
                    $this->deleteExecutionsByLimit(
                        $project,
                        $getProjectDB,
                        $executionsRetentionCount,
                        $resourceInternalId,
                        $resourceType,
                        $executionStore,
                    );
                }
                break;
            case DELETE_TYPE_REALTIME:
                $this->deleteRealtimeUsage($dbForPlatform, $datetime);
                break;
            case DELETE_TYPE_SESSIONS:
                $this->deleteExpiredSessions($project, $getProjectDB, $datetime);
                break;
            case DELETE_TYPE_CACHE_BY_RESOURCE:
                $this->deleteCacheByResource($project, $getProjectDB, $resource, $resourceType);
                break;
            case DELETE_TYPE_CACHE_BY_TIMESTAMP:
                $this->deleteCacheByDate($project, $getProjectDB, $datetime);
                break;
            case DELETE_TYPE_SCHEDULES:
                $this->deleteSchedules($dbForPlatform, $getProjectDB, $datetime);
                break;
            case DELETE_TYPE_ALERTS:
                $this->deleteAlerts($dbForPlatform, $datetime);
                break;
            case DELETE_TYPE_TOPIC:
                $this->deleteTopic($project, $getProjectDB, $document, $mqtt);
                break;
            case DELETE_TYPE_TARGET:
                Targets::deleteSubscribers($getProjectDB($project), $document, $mqtt, $project->getId());
                break;
            case DELETE_TYPE_EXPIRED_TARGETS:
                $this->deleteExpiredTargets($project, $getProjectDB, $mqtt);
                break;
            case DELETE_TYPE_SESSION_TARGETS:
                $this->deleteSessionTargets($project, $getProjectDB, $document, $mqtt);
                break;
            case DELETE_TYPE_CSV_EXPORTS:
                $this->deleteOldExports($dbForPlatform, $deviceForFiles);
                break;
            case DELETE_TYPE_MAINTENANCE:
                $this->deleteExpiredTargets($project, $getProjectDB, $mqtt);
                $this->deleteExecutionLogs($project, $getProjectDB, $executionRetention, executionStore: $executionStore);
                $this->deleteExpiredSessions($project, $getProjectDB);
                $this->deleteExpiredDevices($project, $getProjectDB);
                $this->deleteExpiredTokens($project, $getProjectDB);
                $this->deleteExpiredChallenges($project, $getProjectDB);
                $this->deleteExpiredTransactions($project, $getProjectDB);
                $this->deleteExpiredPresences($project, $getProjectDB, $publisherForUsage);
                $this->deleteExpiredPushLedger($project, $getProjectDB);
                $this->deleteExpiredUploads($project, $getProjectDB, $deviceForFiles, $locks, $uploads);
                $this->deleteExpiredDistributionArtifacts($dbForPlatform, $project, $getProjectDB, $deviceForDistribution, $distributionBuilds, $locks);
                $this->deleteComputeRetention($dbForPlatform, $publisherForDeletes, $project, $getProjectDB, $deploymentRetention, $executionsRetentionCount, $executionStore);
                $this->updateProcessingMigrations($project, $getProjectDB);
                $this->abortStaleRenditions($project, $getProjectDB, $telemetry);
                $this->abortStaleCaptions($project, $getProjectDB, $telemetry);
                $this->failStaleReviews($project, $getProjectDB, $publisherForUsage);
                break;
            case DELETE_TYPE_REPORT:
                $this->deleteReport($dbForPlatform, $project, $document);
                break;
            default:
                throw new \Exception('No delete operation for type: ' . \strval($type));
        }
    }

    /**
     * Platform-wide jobs, and documents that live in the platform database, still run once their project is gone.
     */
    private function runsWithoutProject(string $type, Document $document): bool
    {
        if ($type === DELETE_TYPE_DOCUMENT) {
            return \in_array($document->getCollection(), [DELETE_TYPE_PROJECTS, DELETE_TYPE_RULES], true);
        }

        return \in_array($type, [
            DELETE_TYPE_FILES,
            DELETE_TYPE_TEAM_PROJECTS,
            DELETE_TYPE_REALTIME,
            DELETE_TYPE_SCHEDULES,
            DELETE_TYPE_ALERTS,
            DELETE_TYPE_CSV_EXPORTS,
            DELETE_TYPE_REPORT,
        ], true);
    }

    private function deleteReport(Database $dbForPlatform, Document $project, Document $report): void
    {
        $projectInternalId = $project->getSequence();
        $reportInternalId = $report->getSequence();

        $this->deleteByGroup('insights', [
            Query::equal('projectInternalId', [$projectInternalId]),
            Query::equal('reportInternalId', [$reportInternalId]),
        ], $dbForPlatform);
    }

    private function cleanDatabase(
        Document $databaseDoc,
        callable $executionActionPerDatabase,
        bool $projectTables,
        array $projectCollectionIds
    ): void {
        $executionActionPerDatabase(
            $databaseDoc,
            fn (Database $dbForDatabases) => $this->cleanDatabaseCollections(
                $dbForDatabases,
                $projectTables,
                $projectCollectionIds
            )
        );
    }

    private function cleanDatabaseCollections(
        Database $dbForDatabases,
        bool $projectTables,
        array $projectCollectionIds
    ): void {
        foreach ($dbForDatabases->cursor(Database::METADATA, batchSize: 25) as $collection) {
            $collectionId = $collection->getId();

            try {
                if ($projectTables || !\in_array($collectionId, $projectCollectionIds, true)) {
                    $dbForDatabases->deleteCollection($collectionId);
                    continue;
                }

                $this->deleteByGroup(
                    $collectionId,
                    [Query::orderAsc()],
                    database: $dbForDatabases
                );
            } catch (Throwable $e) {
                Console::error('Error deleting ' . $collectionId . ' ' . $e->getMessage());
            }
        }
    }

    /**
     * Stop a deleted project's schedules, and leave removing them to the sweep.
     *
     * The schedulers sync from the rows whose resourceUpdatedAt moved, and a
     * removed row never moves: its entry keeps firing from memory until the next
     * full snapshot, minutes later, into a worker that can no longer find the
     * project. A deactivated row reaches them on their next sync, and
     * deleteSchedules() removes it once it is older than the retention.
     */
    protected function deactivateSchedules(Database $dbForPlatform, string $projectId): void
    {
        $dbForPlatform->updateDocuments('schedules', new Document([
            'active' => false,
            'resourceUpdatedAt' => DateTime::now(),
        ]), [
            Query::equal('projectId', [$projectId]),
        ]);
    }

    /**
     * @param Database $dbForPlatform
     * @param callable $getProjectDB
     * @param string $datetime
     * @return void
     * @throws Conflict
     * @throws Restricted
     * @throws Structure
     * @throws DatabaseException|Exception
     */
    /**
     * Removes this region's alerts that resolved before the retention cutoff;
     * a firing alert is kept however old it is.
     */
    private function deleteAlerts(Database $dbForPlatform, string $datetime): void
    {
        $this->deleteByGroup('monitorAlerts', [
            Query::equal('region', [System::getEnv('_APP_REGION', 'default')]),
            Query::equal('status', ['resolved']),
            Query::lessThan('resolvedAt', $datetime),
        ], $dbForPlatform);
    }

    private function deleteSchedules(Database $dbForPlatform, callable $getProjectDB, string $datetime): void
    {
        $this->listByGroup(
            'schedules',
            [
                Query::equal('region', [System::getEnv('_APP_REGION', 'default')]),
                Query::lessThanEqual('resourceUpdatedAt', $datetime),
                Query::equal('active', [false]),
                Query::orderDesc('resourceUpdatedAt'),
                Query::orderDesc('$sequence'),
            ],
            $dbForPlatform,
            function (Document $document) use ($dbForPlatform, $getProjectDB) {
                $resourceType = $document->getAttribute('resourceType');
                $resourceId = $document->getAttribute('resourceId');

                // Monitors live in the platform database, and a monitor need not
                // belong to a project, so their rows go once the monitor is gone.
                // An alert's escalation timer is stopped once it has nothing left to fire.
                if ($resourceType === SCHEDULE_RESOURCE_TYPE_ESCALATION) {
                    $dbForPlatform->deleteDocument('schedules', $document->getId());
                    Console::success('Deleting escalation schedule for alert ' . $resourceId);
                    return;
                }

                if ($resourceType === SCHEDULE_RESOURCE_TYPE_MONITOR) {
                    if ($dbForPlatform->getDocument('monitors', $resourceId)->isEmpty()) {
                        $dbForPlatform->deleteDocument('schedules', $document->getId());
                        Console::success('Deleting schedule for monitor ' . $resourceId);
                    }
                    return;
                }

                // Stopped once their artifact, build or submission settles or their signing identity expires; the next write recreates the row.
                if (\in_array($resourceType, [SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_BUILD, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SIGNING_IDENTITY], true)) {
                    $dbForPlatform->deleteDocument('schedules', $document->getId());
                    Console::success('Deleting schedule for ' . $resourceType . ' ' . $resourceId);
                    return;
                }

                $project = $dbForPlatform->getDocument('projects', $document->getAttribute('projectId'));

                if ($project->isEmpty()) {
                    $dbForPlatform->deleteDocument('schedules', $document->getId());
                    Console::success('Deleted schedule for deleted project ' . $document->getAttribute('projectId'));
                    return;
                }

                // One-shot execution schedules are claimed then deleted by the
                // functions worker; this sweeper does not reap them.
                if ($resourceType === 'execution') {
                    return;
                }

                try {
                    $resource = match ($resourceType) {
                        'function' => $getProjectDB($project)->getDocument('functions', $resourceId),
                        'message' => $getProjectDB($project)->getDocument('messages', $resourceId),
                        default => throw new \Exception('Unknown resource type: ' . $resourceType),
                    };
                } catch (Throwable $e) {
                    Console::error('Failed to get resource for schedule ' . $document->getId() . ' ' . $e->getMessage());
                    return;
                }

                $delete = $resourceType === 'function' ? $resource->isEmpty() : true;

                if ($delete) {
                    $dbForPlatform->deleteDocument('schedules', $document->getId());
                    Console::success('Deleting schedule for ' . $document->getAttribute('resourceType') . ' ' . $document->getAttribute('resourceId'));
                }
            }
        );
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @param Document $topic
     * @throws Exception
     */
    private function deleteTopic(Document $project, callable $getProjectDB, Document $topic, Mqtt $mqtt)
    {
        if ($topic->isEmpty()) {
            Console::error('Failed to delete subscribers. Topic not found');
            return;
        }

        $dbForProject = $getProjectDB($project);

        $this->deleteByGroup(
            'subscribers',
            [
                Query::equal('topicInternalId', [$topic->getSequence()]),
                Query::orderAsc(),
            ],
            $dbForProject,
            function (Document $subscriber) use ($project, $topic, $mqtt) {
                // The topic itself is gone, so every subscriber row deleted here is the user's
                // last one for it; unlike Targets::deleteSubscribers(), no other-row check is needed.
                try {
                    $mqtt->revokeTopic($project->getId(), $subscriber->getAttribute('userId'), $topic->getId());
                } catch (\Throwable $error) {
                    Console::error('Failed to unsubscribe MQTT connection: ' . $error->getMessage());
                }
            }
        );

        if ($dbForProject->findCollection('pushLedger') === null) {
            return;
        }

        $this->deleteByGroup(
            'pushLedger',
            [
                Query::equal('topicInternalId', [$topic->getSequence()]),
                Query::orderAsc(),
            ],
            $dbForProject
        );
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @return void
     * @throws Exception
     */
    private function deleteExpiredTargets(Document $project, callable $getProjectDB, Mqtt $mqtt): void
    {
        Console::info('Delete expired targets');
        Targets::delete($getProjectDB($project), Query::equal('expired', [true]), $mqtt, $project->getId());
    }

    private function deleteSessionTargets(Document $project, callable $getProjectDB, Document $session, Mqtt $mqtt): void
    {
        Console::info('Delete session targets');
        Targets::delete($getProjectDB($project), Query::equal('sessionInternalId', [$session->getSequence()]), $mqtt, $project->getId());
    }

    private function updateProcessingMigrations(Document $project, callable $getProjectDB): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Update processing migrations');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $date = DateTime::addSeconds(new \DateTime(), -self::PROCESSING_STUCK_RETENTION_SECONDS);

        $queries = [
            Query::select($this->selects),
            Query::equal('status', ['processing']),
            Query::lessThan('$updatedAt', $date),
        ];

        $this->listByGroup(
            'migrations',
            $queries,
            $dbForProject,
            function (Document $migration) use ($dbForProject, $project) {
                try {
                    $dbForProject->updateDocument('migrations', $migration->getId(), new Document([
                        'status' => 'failed'
                    ]));
                } catch (Throwable $th) {
                    Console::error("Failed to update processing migration {$migration->getId()} for project {$project->getId()}: " . $th->getMessage());
                }
            }
        );
    }

    /**
     * Park in-flight renditions that have not progressed past the retention window.
     *
     * Encode already stops when the row leaves `started` and will not overwrite
     * `aborted`, so a live ffmpeg that outlives this pass still settles safely.
     */
    private function abortStaleRenditions(Document $project, callable $getProjectDB, Telemetry $telemetry): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Abort stale video renditions');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $retention = (int) System::getEnv('_APP_MAINTENANCE_RETENTION_RENDITION', '43200');
        $reason = 'Aborted: no progress for ' . ($retention >= 3600
            ? \max(1, (int) \round($retention / 3600)) . ' hours'
            : \max(1, (int) \round($retention / 60)) . ' minutes');
        $date = DateTime::addSeconds(new \DateTime(), -1 * $retention);

        $queries = [
            Query::select([...$this->selects, 'status', 'progress', 'videoId']),
            Query::equal('status', [
                VideosBase::STATUS_PENDING,
                VideosBase::STATUS_STARTED,
                VideosBase::STATUS_ENDED,
            ]),
            Query::lessThanEqual('$updatedAt', $date),
        ];

        $aborted = 0;
        $failed = 0;

        $sweep = function (Document $rendition) use ($dbForProject, $project, $reason, $date, &$aborted, &$failed) {
            try {
                // Re-check status and staleness: progress can refresh $updatedAt
                // after the list query and before this write.
                $updated = VideosBase::updateDocumentIf(
                    $dbForProject,
                    'videosRenditions',
                    $rendition->getId(),
                    [
                        Query::equal('status', [
                            VideosBase::STATUS_PENDING,
                            VideosBase::STATUS_STARTED,
                            VideosBase::STATUS_ENDED,
                        ]),
                        Query::lessThanEqual('$updatedAt', $date),
                    ],
                    new Document([
                        'status' => VideosBase::STATUS_ABORTED,
                        'endedAt' => DateTime::now(),
                        'error' => $reason,
                    ])
                );
                $videoId = (string) $rendition->getAttribute('videoId', '');
                if ($updated === null) {
                    // A concurrent sweep may have parked the row without
                    // finishing scratch cleanup; still remove this
                    // rendition's folder when the row is already aborted.
                    $current = $dbForProject->getDocument('videosRenditions', $rendition->getId());
                    if (
                        $current->isEmpty()
                        || $current->getAttribute('status') !== VideosBase::STATUS_ABORTED
                    ) {
                        return;
                    }
                    $videoId = (string) ($current->getAttribute('videoId') ?: $videoId);
                } else {
                    // The video carries its renditions, so its cached copy is now stale.
                    $dbForProject->purgeCachedDocument('videos', $videoId);
                    $aborted++;
                    $age = \max(0, \time() - (int) \strtotime((string) $rendition->getUpdatedAt()));
                    Console::info(
                        'Aborted stale rendition ' . $rendition->getId()
                        . ' for project ' . $project->getId()
                        . ' status=' . $rendition->getAttribute('status', '')
                        . ' progress=' . $rendition->getAttribute('progress', '0')
                        . ' age=' . $age . 's'
                    );
                }
                if ($videoId !== '') {
                    $this->deleteVideoTmpJobs(
                        $project->getId(),
                        $videoId,
                        VideosBase::JOB_RENDITION . '-' . $rendition->getId()
                    );
                }
            } catch (Throwable $th) {
                $failed++;
                Console::error("Failed to abort stale rendition {$rendition->getId()} for project {$project->getId()}: " . $th->getMessage());
            }
        };

        $dbForProject->skipFilters(
            fn () => $this->listByGroup('videosRenditions', $queries, $dbForProject, $sweep),
            APP_VIDEOS_SUBQUERIES,
        );

        Span::add('videos.renditions.aborted', $aborted);
        Span::add('videos.renditions.abort_failed', $failed);

        if ($aborted > 0) {
            try {
                $telemetry->createCounter('worker.videos.renditions.aborted', null, 'Renditions parked by the maintenance sweep')->add($aborted);
            } catch (Throwable) {
                // Metrics are best-effort.
            }
        }
    }

    /**
     * Park in-flight captions that have not progressed past the retention window.
     *
     * Caption already stops when the row leaves `started` and will not overwrite
     * `aborted`, so a live job that outlives this pass still settles safely.
     */
    private function abortStaleCaptions(Document $project, callable $getProjectDB, Telemetry $telemetry): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Abort stale video captions');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $retention = (int) System::getEnv('_APP_MAINTENANCE_RETENTION_RENDITION', '43200');
        $reason = 'Aborted: no progress for ' . ($retention >= 3600
            ? \max(1, (int) \round($retention / 3600)) . ' hours'
            : \max(1, (int) \round($retention / 60)) . ' minutes');
        $date = DateTime::addSeconds(new \DateTime(), -1 * $retention);

        $queries = [
            Query::select([...$this->selects, 'status', 'videoId']),
            Query::equal('status', [
                VideosBase::STATUS_PENDING,
                VideosBase::STATUS_STARTED,
            ]),
            Query::lessThanEqual('$updatedAt', $date),
        ];

        $aborted = 0;
        $failed = 0;

        $sweep = function (Document $caption) use ($dbForProject, $project, $reason, $date, &$aborted, &$failed) {
            try {
                // Re-check status and staleness: progress can refresh $updatedAt
                // after the list query and before this write.
                $updated = VideosBase::updateDocumentIf(
                    $dbForProject,
                    'videosCaptions',
                    $caption->getId(),
                    [
                        Query::equal('status', [
                            VideosBase::STATUS_PENDING,
                            VideosBase::STATUS_STARTED,
                        ]),
                        Query::lessThanEqual('$updatedAt', $date),
                    ],
                    new Document([
                        'status' => VideosBase::STATUS_ABORTED,
                        'error' => $reason,
                    ])
                );
                if ($updated === null) {
                    return;
                }
                // The video carries its captions, so its cached copy is now stale.
                $dbForProject->purgeCachedDocument('videos', (string) $caption->getAttribute('videoId', ''));
                $aborted++;
                $age = \max(0, \time() - (int) \strtotime((string) $caption->getUpdatedAt()));
                Console::info(
                    'Aborted stale caption ' . $caption->getId()
                    . ' for project ' . $project->getId()
                    . ' status=' . $caption->getAttribute('status', '')
                    . ' age=' . $age . 's'
                );
            } catch (Throwable $th) {
                $failed++;
                Console::error("Failed to abort stale caption {$caption->getId()} for project {$project->getId()}: " . $th->getMessage());
            }
        };

        $dbForProject->skipFilters(
            fn () => $this->listByGroup('videosCaptions', $queries, $dbForProject, $sweep),
            APP_VIDEOS_SUBQUERIES,
        );

        Span::add('videos.captions.aborted', $aborted);
        Span::add('videos.captions.abort_failed', $failed);

        if ($aborted > 0) {
            try {
                $telemetry->createCounter('worker.videos.captions.aborted', null, 'Captions parked by the maintenance sweep')->add($aborted);
            } catch (Throwable) {
                // Metrics are best-effort.
            }
        }
    }

    /**
     * Scans functions and sites once per maintenance run to enforce both per-resource execution
     * count limits and deployment retention policies.
     */
    private function deleteComputeRetention(
        Database $dbForPlatform,
        DeletePublisher $publisherForDeletes,
        Document $project,
        callable $getProjectDB,
        Retention $retention,
        ?int $executionsRetentionCount = 0,
        ?Store $executionStore = null,
    ): void {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Delete old deployments');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $callback = function (Document $resource) use (
            $dbForPlatform,
            $dbForProject,
            $publisherForDeletes,
            $project,
            $getProjectDB,
            $retention,
            $executionsRetentionCount,
            $executionStore,
        ): void {
            if ($executionsRetentionCount > 0 && $executionStore !== null) {
                $this->deleteExecutionsByLimit(
                    $project,
                    $getProjectDB,
                    $executionsRetentionCount,
                    $resource->getSequence(),
                    $resource->getCollection(),
                    $executionStore,
                );
            }

            $this->deleteResourceDeployments(
                $dbForPlatform,
                $dbForProject,
                $publisherForDeletes,
                $project,
                $resource,
                $retention,
            );
        };

        foreach ([RESOURCE_TYPE_FUNCTIONS, RESOURCE_TYPE_SITES] as $collection) {
            $this->listByGroup(
                $collection,
                [],
                $dbForProject,
                $callback,
            );
        }
    }

    private function deleteResourceDeployments(
        Database $dbForPlatform,
        Database $dbForProject,
        DeletePublisher $publisherForDeletes,
        Document $project,
        Document $resource,
        Retention $retention,
    ): void {
        $requested = (int) $resource->getAttribute('deploymentRetention', 0);

        if ($requested === 0 && $retention->days === 0 && $retention->maxDays === 0 && $retention->maxCount === 0) {
            return;
        }

        $now = new \DateTime();

        $resourceQueries = [
            Query::equal('resourceInternalId', [$resource->getSequence()]),
            Query::equal('resourceType', [$resource->getCollection()]),
        ];

        try {
            /** @var list<Query>|null $countQueries */
            $countQueries = null;

            foreach ($retention->passes(
                $dbForProject,
                $resourceQueries,
                $requested,
                $now,
                function () use ($dbForPlatform, $dbForProject, $project, &$resource, $resourceQueries, &$countQueries): array {
                    $refreshed = $dbForProject->getDocument($resource->getCollection(), $resource->getId());
                    if (!$refreshed->isEmpty()) {
                        $resource = $refreshed;
                    }

                    return $countQueries = $this->deploymentRetentionQueries(
                        $dbForPlatform,
                        $dbForProject,
                        $project,
                        $resource,
                        $resourceQueries,
                    );
                },
            ) as $pass) {
                if ($pass->reason === Reason::Count && $countQueries !== null) {
                    $queries = $countQueries;
                } else {
                    // Probe the project DB before querying platform rules: when no non-active
                    // deployment matches the age window, no rule lookup or deletion is needed.
                    $probeQueries = $resourceQueries;
                    $activeDeploymentId = $resource->getAttribute('deploymentId', '');
                    if ($activeDeploymentId !== '') {
                        $probeQueries[] = Query::notEqual('$id', $activeDeploymentId);
                    }

                    if ($dbForProject->findOne('deployments', [...$probeQueries, ...$pass->queries, Query::select(['$id'])])->isEmpty()) {
                        continue;
                    }

                    $refreshed = $dbForProject->getDocument($resource->getCollection(), $resource->getId());
                    if ($refreshed->isEmpty()) {
                        return;
                    }
                    $resource = $refreshed;

                    $queries = $this->deploymentRetentionQueries(
                        $dbForPlatform,
                        $dbForProject,
                        $project,
                        $resource,
                        $resourceQueries,
                    );
                }

                $this->retireDeployments($pass->reason, [...$queries, ...$pass->queries], $retention, $resource, $dbForProject, $publisherForDeletes, $project);
            }
        } catch (Throwable $th) {
            Console::error("Failed to retire deployments of {$resource->getCollection()} {$resource->getId()} in project {$project->getId()}: {$th->getMessage()}");
        }
    }

    /**
     * Deployments retention must never delete while a manual rule still serves them.
     * Branch-pinned rules follow that branch's newest ready VCS build, which may not
     * match deploymentId until the build worker repoints the rule.
     *
     * @return list<string>
     */
    private function deploymentIdsProtectedFromRetention(
        Database $dbForPlatform,
        Database $dbForProject,
        Document $project,
        Document $resource,
    ): array {
        $kept = [];
        $activeDeploymentId = $resource->getAttribute('deploymentId', '');
        if ($activeDeploymentId !== '') {
            $kept[] = $activeDeploymentId;
        }

        /** @var array<string, true> $checkedBranches */
        $checkedBranches = [];
        $this->listByGroup(
            'rules',
            [
                Query::select([...$this->selects, 'deploymentId', 'deploymentVcsProviderBranch']),
                Query::equal('projectInternalId', [$project->getSequence()]),
                Query::equal('type', ['deployment']),
                Query::equal('trigger', ['manual']),
                Query::equal('deploymentResourceType', [$resource->getCollection() === 'sites' ? 'site' : 'function']),
                Query::equal('deploymentResourceInternalId', [$resource->getSequence()]),
            ],
            $dbForPlatform,
            function (Document $rule) use (&$kept, &$checkedBranches, $dbForProject, $resource): void {
                $deploymentId = $rule->getAttribute('deploymentId', '');
                if ($deploymentId !== '') {
                    $kept[] = $deploymentId;
                }

                $branch = $rule->getAttribute('deploymentVcsProviderBranch', '');
                if ($branch === '' || isset($checkedBranches[$branch])) {
                    return;
                }
                $checkedBranches[$branch] = true;

                $branchDeployment = $dbForProject->findOne('deployments', [
                    Query::equal('resourceType', [$resource->getCollection()]),
                    Query::equal('resourceInternalId', [$resource->getSequence()]),
                    Query::equal('providerBranch', [$branch]),
                    Query::equal('status', ['ready']),
                    Query::isNotNull('installationId'),
                    Query::notEqual('installationId', ''),
                    Query::orderDesc('$createdAt'),
                    Query::orderDesc('$sequence'),
                ]);

                if (! $branchDeployment->isEmpty()) {
                    $kept[] = $branchDeployment->getId();
                }
            }
        );

        return \array_values(\array_unique($kept));
    }

    /**
     * Resource-scoped deployment queries with protected builds excluded from retention passes.
     *
     * @param list<Query> $resourceQueries
     * @return list<Query>
     */
    private function deploymentRetentionQueries(
        Database $dbForPlatform,
        Database $dbForProject,
        Document $project,
        Document $resource,
        array $resourceQueries,
    ): array {
        $queries = $resourceQueries;
        foreach ($this->deploymentIdsProtectedFromRetention($dbForPlatform, $dbForProject, $project, $resource) as $deploymentId) {
            $queries[] = Query::notEqual('$id', $deploymentId);
        }

        return $queries;
    }

    /**
     * Retires the deployments of a function or site that match the queries, for one reason.
     *
     * @param array<Query> $queries
     */
    protected function retireDeployments(Reason $reason, array $queries, Retention $retention, Document $resource, Database $dbForProject, DeletePublisher $publisherForDeletes, Document $project): void
    {
        Console::info("Retiring deployments of {$resource->getCollection()} {$resource->getId()} by {$reason->value} retention");

        $this->deleteByGroup(
            'deployments',
            $queries,
            $dbForProject,
            function (Document $deployment) use ($publisherForDeletes, $project) {
                $publisherForDeletes->enqueue(new DeleteMessage(
                    project: $project,
                    type: DELETE_TYPE_DOCUMENT,
                    document: $deployment,
                ));
            },
            self::DEPLOYMENT_BATCH_SIZE
        );
    }

    /**
     * Every place a project's cached responses can be, whatever percentage is routed
     * to the device: lowering it later must not bring a purged entry back.
     *
     * @return array<Cache>
     */
    private function getResponseCaches(string $projectId): array
    {
        $root = APP_STORAGE_CACHE . DIRECTORY_SEPARATOR . 'app-' . $projectId;
        $connection = System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '');

        return $connection === ''
            ? [new Cache(new Filesystem($root))]
            : [new Cache(new Filesystem($root)), new Cache(new Storage(getDevice($root, $connection)))];
    }

    /**
     * The row is gone by the time this runs, so an entry left behind is never served. A store
     * that fails is dropped for the rest of the run: each attempt can wait out a client timeout.
     *
     * @param array<int, Cache> $caches
     */
    private function purgeResponseCaches(array &$caches, string $key): void
    {
        foreach ($caches as $index => $cache) {
            try {
                $cache->purge($key);
            } catch (Throwable $th) {
                unset($caches[$index]);
                Console::error('Failed to purge cache file ' . $key . ': ' . $th->getMessage());
            }
        }
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @param string $resource
     * @param string|null $resourceType
     * @return void
     * @throws Exception
     */
    private function deleteCacheByResource(Document $project, callable $getProjectDB, string $resource, ?string $resourceType = null): void
    {
        $projectId = $project->getId();
        $dbForProject = $getProjectDB($project);

        $caches = $this->getResponseCaches($projectId);

        $queries = [
            Query::equal('resource', [$resource])
        ];

        if (!empty($resourceType)) {
            $queries[] = Query::equal('resourceType', [$resourceType]);
        }

        $queries[] = Query::select($this->selects);
        $queries[] = Query::orderAsc();

        $this->deleteByGroup(
            'cache',
            $queries,
            $dbForProject,
            function (Document $document) use (&$caches, $projectId) {
                $this->purgeResponseCaches($caches, $document->getId());

                Console::success('Deleted cache file: ' . APP_STORAGE_CACHE . DIRECTORY_SEPARATOR . 'app-' . $projectId . DIRECTORY_SEPARATOR . $document->getId());
            }
        );
    }

    /**
     * Document $project
     * @param Document $project
     * @param callable $getProjectDB
     * @param string $datetime
     * @return void
     * @throws Exception
     */
    private function deleteCacheByDate(Document $project, callable $getProjectDB, string $datetime): void
    {
        $projectId = $project->getId();
        $dbForProject = $getProjectDB($project);

        $caches = $this->getResponseCaches($projectId);

        $queries = [
            Query::select([...$this->selects, 'accessedAt']),
            Query::lessThan('accessedAt', $datetime),
            Query::orderDesc('accessedAt'),
            Query::orderDesc(),
        ];

        $this->deleteByGroup(
            'cache',
            $queries,
            $dbForProject,
            function (Document $document) use (&$caches, $projectId) {
                $this->purgeResponseCaches($caches, $document->getId());

                Console::success('Deleted cache file: ' . APP_STORAGE_CACHE . DIRECTORY_SEPARATOR . 'app-' . $projectId . DIRECTORY_SEPARATOR . $document->getId());
            }
        );
    }

    /**
     * @param callable $getProjectDB
     * @param Document $document teams document
     * @param Document $project
     * @return void
     * @throws Exception
     */
    public function deleteMemberships(callable $getProjectDB, Document $document, Document $project): void
    {
        $dbForProject = $getProjectDB($project);
        $teamInternalId = $document->getSequence();

        // Delete Memberships
        $this->deleteByGroup(
            'memberships',
            [
                Query::equal('teamInternalId', [$teamInternalId]),
                Query::orderAsc()
            ],
            $dbForProject,
            function (Document $membership) use ($dbForProject) {
                $userId = $membership->getAttribute('userId');
                $dbForProject->purgeCachedDocument('users', $userId);
            }
        );
    }

    /**
     * @param Database $dbForPlatform
     * @param Document $document
     * @return void
     * @throws DatabaseException
     * @throws Conflict
     * @throws Restricted
     * @throws Structure
     * @throws Exception
     */
    protected function deleteProjectsByTeam(Database $dbForPlatform, callable $getProjectDB, callable $getDatabasesDB, Telemetry $telemetry, Provider $certificates, Document $document, Bus $bus, ?Store $executionStore = null, ?Logs $logs = null, ?Jobs $jobsForDistribution = null, ?Jobs $jobsForDistributionSigning = null, ?array $platform = null, ?DistributionBuildPublisher $publisherForDistributionBuilds = null, ?Cache $cache = null, ?Group $pools = null): void
    {
        $projects = $dbForPlatform->find('projects', [
            Query::equal('teamInternalId', [$document->getSequence()]),
            Query::equal('region', [System::getEnv('_APP_REGION', 'default')])
        ]);

        foreach ($projects as $project) {
            $this->deleteProject($dbForPlatform, $getProjectDB, $getDatabasesDB, $telemetry, $certificates, $project, $bus, $executionStore, $logs, $jobsForDistribution, $jobsForDistributionSigning, $platform, $publisherForDistributionBuilds, $cache, $pools);
            $dbForPlatform->deleteDocument('projects', $project->getId());
        }

        // The organization's escalations go with it.
        try {
            $this->deleteByGroup('escalations', [
                Query::equal('teamInternalId', [$document->getSequence()]),
                Query::orderAsc(),
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete escalations: ' . $th->getMessage());
        }
    }

    protected function deleteProject(Database $dbForPlatform, callable $getProjectDB, callable $getDatabasesDB, Telemetry $telemetry, Provider $certificates, Document $document, Bus $bus, ?Store $executionStore = null, ?Logs $logs = null, ?Jobs $jobsForDistribution = null, ?Jobs $jobsForDistributionSigning = null, ?array $platform = null, ?DistributionBuildPublisher $publisherForDistributionBuilds = null, ?Cache $cache = null, ?Group $pools = null): void
    {
        $projectId = $document->getId();

        if ($projectId === '') {
            throw new \Exception('Missing project ID');
        }

        $projectInternalId = $document->getSequence();

        $executionStore?->deleteProject($projectId);
        try {
            $logs?->delete($projectId);
        } catch (\Throwable $th) {
            // Rows expire with their TTL, so an unreachable log store must not block the deletion.
            Console::error("Failed to delete logs of project {$projectId}: " . $th->getMessage());
        }

        try {
            $dsn = new DSN($document->getAttribute('database', 'console'));
        } catch (\InvalidArgumentException) {
            // TODO: Temporary until all projects are using shared tables
            $dsn = new DSN('mysql://' . $document->getAttribute('database', 'console'));
        }

        // Delete Platforms
        try {
            $this->deleteByGroup('platforms', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete platforms: ' . $th->getMessage());
        }

        // Delete project and function rules
        try {
            $this->deleteByGroup('rules', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform, function (Document $document) use ($dbForPlatform, $certificates, $bus) {
                $this->deleteRule($dbForPlatform, $document, $certificates, $bus);
            });
        } catch (Throwable $th) {
            Console::error('Failed to delete rules: ' . $th->getMessage());
        }

        // Delete rule records
        try {
            $this->deleteByGroup('ruleRecords', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete rule records: ' . $th->getMessage());
        }

        // Delete Keys
        try {
            $this->deleteByGroup('keys', [
                Query::equal('resourceType', ['projects']),
                Query::equal('resourceInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete keys: ' . $th->getMessage());
        }

        // Delete Transfers
        try {
            $this->deleteByGroup('transfers', [
                Query::equal('resourceType', ['projects']),
                Query::equal('resourceInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete transfers: ' . $th->getMessage());
        }

        // Delete Webhooks
        try {
            $this->deleteByGroup('webhooks', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete webhooks: ' . $th->getMessage());
        }

        // Delete monitors and the alerts they raised
        foreach (['monitors', 'monitorAlerts'] as $collection) {
            try {
                $this->deleteByGroup($collection, [
                    Query::equal('projectInternalId', [$projectInternalId]),
                    Query::orderAsc()
                ], $dbForPlatform);
            } catch (Throwable $th) {
                Console::error("Failed to delete {$collection}: " . $th->getMessage());
            }
        }

        // Delete VCS Installations
        try {
            $this->deleteByGroup('installations', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete installations: ' . $th->getMessage());
        }

        // Delete VCS Repositories
        try {
            $this->deleteByGroup('repositories', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete repositories: ' . $th->getMessage());
        }

        // Delete VCS comments
        try {
            $this->deleteByGroup('vcsComments', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete VCS comments: ' . $th->getMessage());
        }

        if ($jobsForDistribution !== null && $jobsForDistributionSigning !== null && $platform !== null && $publisherForDistributionBuilds !== null && $cache !== null) {
            try {
                $dbForProject = $getProjectDB($document);
                $this->cancelDistributionBuilds($dbForProject, new Builds($jobsForDistribution, $jobsForDistributionSigning, $dbForProject, $dbForPlatform, $document, $platform, $publisherForDistributionBuilds, $cache));
            } catch (Throwable $th) {
                Console::error('Failed to cancel distribution builds: ' . $th->getMessage());
            }
        }

        if ($pools !== null) {
            try {
                $this->listByGroup('distributionSubmissions', [], $getProjectDB($document), function (Document $submission) use ($pools) {
                    Submissions::unclaim($pools, $submission);
                });
            } catch (Throwable $th) {
                Console::error('Failed to free distribution claims: ' . $th->getMessage());
            }
        }

        try {
            $this->deleteByGroup('distributionLeases', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete distribution leases: ' . $th->getMessage());
        }

        // Stop Schedules
        try {
            $this->deactivateSchedules($dbForPlatform, $projectId);
        } catch (Throwable $th) {
            Console::error('Failed to deactivate schedules: ' . $th->getMessage());
        }

        // Delete Notifications
        try {
            $this->deleteByGroup('notifications', [
                Query::equal('projectId', [$projectId]),
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete notifications: ' . $th->getMessage());
        }

        // Delete Advisor insights
        try {
            $this->deleteByGroup('insights', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete insights: ' . $th->getMessage());
        }

        // Delete Advisor reports
        try {
            $this->deleteByGroup('reports', [
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        } catch (Throwable $th) {
            Console::error('Failed to delete reports: ' . $th->getMessage());
        }

        /**
         * @var Database $dbForProject
         */
        $dbForProject = $getProjectDB($document);

        try {
            /**
             * Disable validation because of Cursor validation on $id underscores
             */
            $dbForProject->setValidation(false);


            $projectCollectionIds = [
                ...\array_keys(Config::getParam('collections', [])['projects']),
                AbuseDatabase::COLLECTION,
            ];

            $sharedTables = \explode(',', System::getEnv('_APP_DATABASE_SHARED_TABLES', ''));

            $projectTables = !\in_array($dsn->getHost(), $sharedTables);

            $allDatabases = [
                new Document([
                    'database' => $document->getAttribute('database')
                ]),
                ...$dbForProject->find('databases', [
                    Query::equal('type', [DATABASE_TYPE_DOCUMENTSDB, DATABASE_TYPE_VECTORSDB]),
                    Query::limit(5000),
                ]),
            ];
            $databasesToClean = [];

            foreach ($allDatabases as $db) {
                $key = $db->getAttribute('database');

                if ($key) {
                    $databasesToClean[$key] ??= $db;
                }
            }

            $databasesToClean = array_values($databasesToClean);

            $executionActionPerDatabase = function (Document $databaseDoc, $callback) use ($getDatabasesDB, $document) {
                /**
                * @var Database $dbForDatabases
                */
                $dbForDatabases = $getDatabasesDB($databaseDoc, $document);
                $callback($dbForDatabases);
            };

            batch(array_map(
                fn ($databaseDoc) => function () use ($databaseDoc, $executionActionPerDatabase, $projectTables, $projectCollectionIds) {
                    try {
                        $this->cleanDatabase(
                            $databaseDoc,
                            $executionActionPerDatabase,
                            $projectTables,
                            $projectCollectionIds
                        );
                    } catch (Throwable $th) {
                        Console::error('Failed to delete database ' . $databaseDoc->getAttribute('database') . ': ' . $th->getMessage());
                    }
                },
                $databasesToClean
            ));

            // Delete metadata table
            if ($projectTables) {
                batch(array_map(
                    fn ($databaseDoc) => function () use ($databaseDoc, $executionActionPerDatabase) {
                        try {
                            $executionActionPerDatabase(
                                $databaseDoc,
                                fn (Database $dbForDatabases) =>
                                    $dbForDatabases->deleteCollection(Database::METADATA)
                            );
                        } catch (Throwable $th) {
                            Console::error('Failed to delete metadata table for database ' . $databaseDoc->getAttribute('database') . ': ' . $th->getMessage());
                        }
                    },
                    $databasesToClean
                ));
            } else {
                $queries = \array_map(
                    fn ($id) => Query::notEqual('$id', $id),
                    $projectCollectionIds
                );

                $queries[] = Query::orderAsc();

                try {
                    $this->deleteByGroup(
                        Database::METADATA,
                        $queries,
                        $dbForProject
                    );
                } catch (Throwable $th) {
                    Console::error('Failed to delete metadata documents: ' . $th->getMessage());
                }
            }

            // Delete all storage directories
            try {
                $deviceForFiles = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_UPLOADS . '/app-' . $projectId));
                $deviceForFiles->delete($deviceForFiles->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete files storage directory: ' . $th->getMessage());
            }

            try {
                $deviceForSites = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_SITES . '/app-' . $projectId));
                $deviceForSites->delete($deviceForSites->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete sites storage directory: ' . $th->getMessage());
            }

            try {
                $deviceForFunctions = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_FUNCTIONS . '/app-' . $projectId));
                $deviceForFunctions->delete($deviceForFunctions->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete functions storage directory: ' . $th->getMessage());
            }

            try {
                $deviceForBuilds = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_BUILDS . '/app-' . $projectId));
                $deviceForBuilds->delete($deviceForBuilds->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete builds storage directory: ' . $th->getMessage());
            }

            // Where the API writes: always the local directory, and the device once one is set.
            $cacheRoot = APP_STORAGE_CACHE . '/app-' . $projectId;
            $cacheConnection = System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '');
            foreach ($cacheConnection === '' ? [new Local($cacheRoot)] : [new Local($cacheRoot), getDevice($cacheRoot, $cacheConnection)] as $device) {
                try {
                    $deviceForCache = new TelemetryDevice($telemetry, $device);
                    $deviceForCache->delete($deviceForCache->getRoot(), true);
                } catch (Throwable $th) {
                    Console::error('Failed to delete cache storage directory: ' . $th->getMessage());
                }
            }

            try {
                $deviceForVideos = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_VIDEOS . '/app-' . $projectId));
                $deviceForVideos->delete($deviceForVideos->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete videos storage directory: ' . $th->getMessage());
            }

            try {
                $deviceForDistribution = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_DISTRIBUTION . '/app-' . $projectId));
                $deviceForDistribution->delete($deviceForDistribution->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete distribution storage directory: ' . $th->getMessage());
            }

            try {
                $this->deleteVideoTmpJobs($projectId);
            } catch (Throwable $th) {
                Console::error('Failed to delete videos temp jobs: ' . $th->getMessage());
            }

            try {
                $deviceForImports = new TelemetryDevice($telemetry, getDevice(APP_STORAGE_IMPORTS . '/app-' . $projectId));
                $deviceForImports->delete($deviceForImports->getRoot(), true);
            } catch (Throwable $th) {
                Console::error('Failed to delete imports storage directory: ' . $th->getMessage());
            }

        } finally {
            $dbForProject->setValidation(true);
        }
    }

    private function deleteTeam(callable $getProjectDB, Document $document, Document $project): void
    {
        $teamId = $document->getId();
        $teamInternalId = $document->getSequence();
        $dbForProject = $getProjectDB($project);

        if ($project->getId() === 'console') {
            // Delete Keys
            $this->deleteByGroup('keys', [
                Query::equal('resourceInternalId', [$teamInternalId]),
                Query::equal('resourceType', ['teams']),
                Query::orderAsc()
            ], $dbForProject);
        }

        $dbForProject->purgeCachedDocument('teams', $teamId);

        // The trailing slash keeps the prefix match from reaching a team whose ID starts the same
        getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId())->deletePath(APP_STORAGE_TEAM_PHOTOS . '/' . $teamId . '/');
    }

    /**
     * @param callable $getProjectDB
     * @param Document $document user document
     * @param Document $project
     * @return void
     * @throws Exception
     */
    private function deleteUser(callable $getProjectDB, Document $document, Document $project, Mqtt $mqtt, Realtime $queueForRealtime, UsagePublisher $publisherForUsage): void
    {
        $userId = $document->getId();
        $userInternalId = $document->getSequence();
        $dbForProject = $getProjectDB($project);

        // Delete all sessions of this user from the sessions table and update the sessions field of the user record
        $this->deleteByGroup('sessions', [
            Query::equal('userInternalId', [$userInternalId]),
            Query::orderAsc()
        ], $dbForProject);

        if ($project->getId() === 'console') {
            // Delete Keys
            $this->deleteByGroup('keys', [
                Query::equal('resourceInternalId', [$userInternalId]),
                Query::equal('resourceType', ['users']),
                Query::orderAsc()
            ], $dbForProject);
        }

        $dbForProject->purgeCachedDocument('users', $userId);

        // Delete Memberships and decrement team membership counts
        $this->deleteByGroup('memberships', [
            Query::equal('userInternalId', [$userInternalId]),
            Query::orderAsc()
        ], $dbForProject, function (Document $document) use ($dbForProject) {
            if ($document->getAttribute('confirm')) { // Count only confirmed members
                $teamId = $document->getAttribute('teamId');
                $team = $dbForProject->getDocument('teams', $teamId);
                if (!$team->isEmpty()) {
                    $dbForProject->decreaseDocumentAttribute('teams', $teamId, 'total', 1, 0);
                }
            }
        });

        // Delete tokens
        $this->deleteByGroup('tokens', [
            Query::equal('userInternalId', [$userInternalId]),
            Query::orderAsc()
        ], $dbForProject);

        // Delete authenticators, including passkeys, and their pending challenges
        $this->deleteByGroup('authenticators', [
            Query::equal('userInternalId', [$userInternalId]),
            Query::orderAsc()
        ], $dbForProject);

        $this->deleteByGroup('challenges', [
            Query::equal('userInternalId', [$userInternalId]),
            Query::orderAsc()
        ], $dbForProject);

        // Delete identities
        Identities::delete($dbForProject, Query::equal('userInternalId', [$userInternalId]));

        // Delete targets
        Targets::delete($dbForProject, Query::equal('userInternalId', [$userInternalId]), $mqtt, $project->getId());

        // Delete presences, in case removing them while deleting the user failed
        $usage = new UsageContext();
        (new PresenceState())->deleteForUser($dbForProject, $project, $document, $queueForRealtime, $usage);
        if (!empty($usage->getMetrics())) {
            $publisherForUsage->enqueue(new Usage(
                project: $project,
                metrics: $usage->getMetrics(),
            ));
        }

        // Delete photos, including files a racing upload or delete left behind.
        // The trailing slash keeps the prefix match from reaching a user whose ID starts the same.
        getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId())->deletePath(APP_STORAGE_USER_PHOTOS . '/' . $userId . '/');
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @param string $datetime
     * @param int|null $executionsRetentionCount
     * @return void
     * @throws Exception|DatabaseException
     */
    private function deleteExecutionLogs(Document $project, callable $getProjectDB, string $datetime, ?int $executionsRetentionCount = 0, ?Store $executionStore = null): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Delete execution logs');

        $executionStore?->deleteBefore($project->getId(), $datetime);

        /* delete based on custom retention, if any */
        $this->deleteExecutionsByLimit($project, $getProjectDB, $executionsRetentionCount, executionStore: $executionStore);
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @param int|null $executionsRetentionCount
     * @param string|null $resourceInternalId
     * @param string|null $resourceType
     * @return void
     * @throws DatabaseException
     */
    protected function deleteExecutionsByLimit(
        Document $project,
        callable $getProjectDB,
        ?int $executionsRetentionCount = 0,
        ?string $resourceInternalId = null,
        ?string $resourceType = null,
        ?Store $executionStore = null,
    ): void {
        if ($executionsRetentionCount <= 0 || $project->getId() === 'console' || $executionStore === null) {
            return;
        }

        /* delete log for a given $resourceInternalId */
        $delete = function (string $resourceInternalId, string $resourceType) use ($executionsRetentionCount, $executionStore, $project) {
            $cutoffTime = $executionStore->retentionCutoff(
                $project->getId(),
                $resourceInternalId,
                $resourceType,
                $executionsRetentionCount,
            );
            if ($cutoffTime === null) {
                return;
            }

            $executionStore->deleteByResource($project->getId(), $resourceInternalId, $resourceType, $cutoffTime);
        };

        if (!empty($resourceInternalId)) {
            // fast path, no need to list anything!
            $delete($resourceInternalId, $resourceType);
            return;
        }

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        foreach ([RESOURCE_TYPE_SITES, RESOURCE_TYPE_FUNCTIONS] as $type) {
            $this->listByGroup(
                collection: $type,
                queries: [Query::select(['$id', '$sequence'])],
                database: $dbForProject,
                callback: function (Document $resource) use ($delete, $type) {
                    $delete($resource->getSequence(), $type);
                }
            );
        }
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @return void
     * @throws Exception|Throwable
     */
    private function deleteExpiredDevices(Document $project, callable $getProjectDB): void
    {
        Console::info('Delete expired devices');

        $dbForProject = $getProjectDB($project);

        // Devices carry their own expiry; the sessions they held are cleaned up separately.
        $this->deleteByGroup('devices', [
            Query::lessThanEqual('expire', DateTime::now()),
            Query::orderAsc('expire'),
            Query::orderAsc(),
        ], $dbForProject);
    }

    private function deleteExpiredSessions(Document $project, callable $getProjectDB, ?string $invalidatedAt = null): void
    {
        Console::info('Delete expired sessions');

        $dbForProject = $getProjectDB($project);

        if ($invalidatedAt !== null) {
            $cutoff = $invalidatedAt;
        } else {
            $duration = $project->getAttribute('auths', [])['duration'] ?? TOKEN_EXPIRATION_LOGIN_LONG;
            $cutoff = DateTime::addSeconds(new \DateTime(), -1 * $duration);
        }

        // Delete Sessions
        $this->deleteByGroup('sessions', [
            Query::select([...$this->selects, '$createdAt', 'userId']),
            Query::lessThanEqual('$createdAt', $cutoff),
            Query::orderDesc('$createdAt'),
            Query::orderDesc(),
        ], $dbForProject, function (Document $session) use ($dbForProject) {
            $userId = $session->getAttribute('userId');

            if (!empty($userId)) {
                $dbForProject->purgeCachedDocument('users', $userId);
            }
        });
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @return void
     * @throws Exception|Throwable
     */
    private function deleteExpiredTokens(Document $project, callable $getProjectDB): void
    {
        Console::info('Delete expired tokens');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);
        $collection = $dbForProject->findCollection('tokens');
        if ($collection === null) {
            return;
        }

        $expire = DateTime::format(new \DateTime());

        foreach ($collection->indexes() as $index) {
            if (($index->attributes[0] ?? null) === 'expire') {
                $this->deleteByGroup('tokens', [
                    Query::select([...$this->selects, 'expire']),
                    Query::lessThan('expire', $expire),
                    Query::orderAsc('expire'),
                    Query::orderAsc(),
                ], $dbForProject);
                return;
            }
        }

        // Fallback for databases that have not received `_key_expire` yet and only have {`type`, `expire`}.
        $types = [
            TOKEN_TYPE_LOGIN,
            TOKEN_TYPE_VERIFICATION,
            TOKEN_TYPE_RECOVERY,
            TOKEN_TYPE_INVITE,
            TOKEN_TYPE_MAGIC_URL,
            TOKEN_TYPE_PHONE,
            TOKEN_TYPE_OAUTH2,
            TOKEN_TYPE_GENERIC,
            TOKEN_TYPE_EMAIL,
            TOKEN_TYPE_VERIFICATION_OTP,
            TOKEN_TYPE_RECOVERY_OTP,
            TOKEN_TYPE_QR,
        ];

        foreach ($types as $type) {
            $this->deleteByGroup('tokens', [
                Query::select([...$this->selects, 'expire']),
                Query::equal('type', [$type]),
                Query::lessThan('expire', $expire),
                Query::orderDesc('expire'),
                Query::orderDesc(),
            ], $dbForProject);
        }
    }

    /**
     * @param Document $project
     * @param callable $getProjectDB
     * @return void
     * @throws Exception|Throwable
     */
    private function deleteExpiredChallenges(Document $project, callable $getProjectDB): void
    {
        Console::info('Delete expired challenges');

        $this->deleteByGroup('challenges', [
            Query::select([...$this->selects, 'expire']),
            Query::lessThan('expire', DateTime::format(new \DateTime())),
            Query::orderAsc('expire'),
            Query::orderAsc(),
        ], $getProjectDB($project));
    }

    /**
     * The platform default bucket only holds migration transfer files: CSV and JSON
     * export results, and files the Console stages there for imports. Export rows are
     * named after the user's filename, without an extension, so the bucket is the only
     * reliable marker. Every file in it expires with the export's download link.
     *
     * @throws Exception|Throwable
     */
    private function deleteOldExports(Database $dbForPlatform, Device $deviceForFiles): void
    {
        $bucket = $dbForPlatform->getDocument('buckets', 'default');

        if ($bucket->isEmpty()) {
            Console::warning('Default bucket not found, skipping export cleanup');
            return;
        }

        $expiry = DateTime::addSeconds(new \DateTime(), -1 * DATA_EXPORT_RETENTION);
        $stranded = new \DateTime(DateTime::addSeconds(new \DateTime(), -2 * DATA_EXPORT_RETENTION));

        Console::info('Deleting export files older than ' . $expiry);

        $collection = 'bucket_' . $bucket->getSequence();

        $this->listByGroup($collection, [
            Query::select([...$this->selects, '$createdAt', 'name', 'path']),
            Query::equal('bucketId', [$bucket->getId()]),
            Query::createdBefore($expiry),
            Query::orderDesc('$createdAt'),
            Query::orderDesc(),
        ], $dbForPlatform, function (Document $file) use ($collection, $dbForPlatform, $deviceForFiles, $stranded) {
            $path = $file->getAttribute('path');

            // Workers with different storage devices can share this database, and an S3 delete
            // of a missing key still succeeds: only the worker holding the object drops the row.
            // A row past twice the retention has outlived a full cycle of every worker, so one
            // whose object is gone (deleted before its row, say) is stranded and dropped.
            if (!$deviceForFiles->exists($path)) {
                if (new \DateTime($file->getCreatedAt() ?? 'now') < $stranded) {
                    $dbForPlatform->deleteDocument($collection, $file->getId());
                    Console::success('Deleted stranded export row: ' . $file->getId());
                }
                return;
            }

            if (!$deviceForFiles->delete($path)) {
                Console::warning('Failed to delete export file, keeping its row for the next run: ' . $path);
                return;
            }

            $dbForPlatform->deleteDocument($collection, $file->getId());
            Console::success('Deleted export file: ' . $file->getAttribute('name'));
        });
    }

    /**
     * @param Database $dbForPlatform
     * @param string $datetime
     * @return void
     * @throws Exception
     */
    private function deleteRealtimeUsage(Database $dbForPlatform, string $datetime): void
    {
        // Delete Dead Realtime Logs
        $this->deleteByGroup('realtime', [
            Query::lessThan('timestamp', $datetime),
            Query::orderDesc('timestamp'),
            Query::orderAsc(),
        ], $dbForPlatform);
    }

    /**
     * @param callable $getProjectDB
     * @param Device $deviceForSites
     * @param Device $deviceForBuilds
     * @param Document $document function document
     * @param Document $project
     * @return void
     * @throws Exception
     */
    private function deleteSite(Database $dbForPlatform, callable $getProjectDB, Device $deviceForSites, Device $deviceForBuilds, Device $deviceForFiles, Document $document, Provider $certificates, Document $project, Bus $bus, ?Store $executionStore = null, ?Logs $logs = null): void
    {
        $dbForProject = $getProjectDB($project);
        $siteId = $document->getId();
        $siteInternalId = $document->getSequence();

        // Monitors scoped to the site go with it; their alert history stays.
        (new Monitors($dbForPlatform))->deleteWatching($project, 'site', $document);

        /**
         * Delete rules for site
         */
        Console::info("Deleting rules for site " . $siteId);
        $this->deleteByGroup('rules', [
            Query::equal('deploymentResourceType', ['site']),
            Query::equal('deploymentResourceInternalId', [$siteInternalId]),
            Query::equal('projectInternalId', [$project->getSequence()])
        ], $dbForPlatform, function (Document $document) use ($dbForPlatform, $certificates, $bus) {
            $this->deleteRule($dbForPlatform, $document, $certificates, $bus);
        });

        /**
         * Delete Variables
         */
        Console::info("Deleting variables for site " . $siteId);
        $this->deleteByGroup('variables', [
            Query::equal('resourceType', ['site']),
            Query::equal('resourceInternalId', [$siteInternalId])
        ], $dbForProject);

        /**
         * Delete Deployments
         */
        Console::info("Deleting deployments for site " . $siteId);
        $deploymentInternalIds = [];
        $deploymentIds = [];
        $this->deleteByGroup('deployments', [
            Query::equal('resourceInternalId', [$siteInternalId]),
            Query::equal('resourceType', ['sites']),
            Query::orderAsc()
        ], $dbForProject, function (Document $document) use ($deviceForSites, $deviceForBuilds, $deviceForFiles, $dbForPlatform, &$deploymentInternalIds, &$deploymentIds) {
            $deploymentInternalIds[] = $document->getSequence();
            $deploymentIds[] = $document->getId();
            $this->deleteBuildFiles($deviceForBuilds, $document);
            $this->deleteDeploymentFiles($deviceForSites, $document);
            $this->deleteDeploymentScreenshots($deviceForFiles, $dbForPlatform, $document);
        });
        $this->deleteBuildCache($deviceForBuilds, $project, $document);

        /**
         * Delete Logs
         */
        Console::info("Deleting logs for site " . $siteId);
        $executionStore?->deleteByResource($project->getId(), (string) $siteInternalId, RESOURCE_TYPE_SITES);
        try {
            $logs?->delete($project->getId(), RESOURCE_TYPE_SITES, (string) $siteInternalId);
        } catch (\Throwable $th) {
            Console::error("Failed to delete logs of site {$siteId} in project {$project->getId()}: " . $th->getMessage());
        }

        /**
         * Delete VCS Repositories and VCS Comments
         */
        Console::info("Deleting VCS repositories and comments linked to site " . $siteId);
        $this->deleteByGroup('repositories', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('resourceInternalId', [$siteInternalId]),
            Query::equal('resourceType', ['site']),
        ], $dbForPlatform, function (Document $document) use ($dbForPlatform) {
            $providerRepositoryId = $document->getAttribute('providerRepositoryId', '');
            $projectInternalId = $document->getAttribute('projectInternalId', '');
            $this->deleteByGroup('vcsComments', [
                Query::equal('providerRepositoryId', [$providerRepositoryId]),
                Query::equal('projectInternalId', [$projectInternalId]),
            ], $dbForPlatform);
        });
    }

    /**
     * @param callable $getProjectDB
     * @param Device $deviceForFunctions
     * @param Device $deviceForBuilds
     * @param Document $document function document
     * @param Document $project
     * @param Executor $executor
     * @return void
     * @throws Exception
     */
    private function deleteFunction(Database $dbForPlatform, callable $getProjectDB, Device $deviceForFunctions, Device $deviceForBuilds, Provider $certificates, Document $document, Document $project, Executor $executor, Bus $bus, ?Store $executionStore = null, ?Logs $logs = null): void
    {
        $projectId = $project->getId();
        $dbForProject = $getProjectDB($project);
        $functionId = $document->getId();
        $functionInternalId = $document->getSequence();

        // Monitors scoped to the function go with it; their alert history stays.
        (new Monitors($dbForPlatform))->deleteWatching($project, 'function', $document);

        /**
         * Delete rules
         */
        Console::info("Deleting rules for function " . $functionId);
        $this->deleteByGroup('rules', [
            Query::equal('deploymentResourceType', ['function']),
            Query::equal('deploymentResourceInternalId', [$functionInternalId]),
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::orderAsc()
        ], $dbForPlatform, function (Document $document) use ($dbForPlatform, $certificates, $bus) {
            $this->deleteRule($dbForPlatform, $document, $certificates, $bus);
        });

        /**
         * Delete Variables
         */
        Console::info("Deleting variables for function " . $functionId);
        $this->deleteByGroup('variables', [
            Query::equal('resourceInternalId', [$functionInternalId]),
            Query::equal('resourceType', ['function']),
            Query::orderAsc()
        ], $dbForProject);

        /**
         * Delete Deployments
         */
        Console::info("Deleting deployments for function " . $functionId);

        $deploymentInternalIds = [];
        $this->deleteByGroup('deployments', [
            Query::equal('resourceInternalId', [$functionInternalId]),
            Query::equal('resourceType', ['functions']),
            Query::orderAsc()
        ], $dbForProject, function (Document $document) use ($deviceForFunctions, $deviceForBuilds, &$deploymentInternalIds) {
            $deploymentInternalIds[] = $document->getSequence();
            $this->deleteDeploymentFiles($deviceForFunctions, $document);
            $this->deleteBuildFiles($deviceForBuilds, $document);
        });
        $this->deleteBuildCache($deviceForBuilds, $project, $document);

        /**
         * Delete Executions
         */
        Console::info("Deleting executions for function " . $functionId);
        $executionStore?->deleteByResource($project->getId(), (string) $functionInternalId, RESOURCE_TYPE_FUNCTIONS);
        try {
            $logs?->delete($project->getId(), RESOURCE_TYPE_FUNCTIONS, (string) $functionInternalId);
        } catch (\Throwable $th) {
            Console::error("Failed to delete logs of function {$functionId} in project {$project->getId()}: " . $th->getMessage());
        }

        /**
         * Delete VCS Repositories and VCS Comments
         */
        Console::info("Deleting VCS repositories and comments linked to function " . $functionId);
        $this->deleteByGroup('repositories', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('resourceInternalId', [$functionInternalId]),
            Query::equal('resourceType', ['function']),
            Query::orderAsc()
        ], $dbForPlatform, function (Document $document) use ($dbForPlatform) {
            $providerRepositoryId = $document->getAttribute('providerRepositoryId', '');
            $projectInternalId = $document->getAttribute('projectInternalId', '');

            $this->deleteByGroup('vcsComments', [
                Query::equal('providerRepositoryId', [$providerRepositoryId]),
                Query::equal('projectInternalId', [$projectInternalId]),
                Query::orderAsc()
            ], $dbForPlatform);
        });

        /**
         * Request executor to delete all deployment containers
         */
        Console::info("Requesting executor to delete all deployment containers for function " . $functionId);
        $this->deleteRuntimes($getProjectDB, $document, $project, $executor);
    }

    private function deleteDeploymentScreenshots(Device $deviceForFiles, Database $dbForPlatform, Document $deployment): void
    {
        $screenshotIds = [];
        if (!empty($deployment->getAttribute('screenshotLight', ''))) {
            $screenshotIds[] = $deployment->getAttribute('screenshotLight', '');
        }
        if (!empty($deployment->getAttribute('screenshotDark', ''))) {
            $screenshotIds[] = $deployment->getAttribute('screenshotDark', '');
        }

        if (empty($screenshotIds)) {
            return;
        }
        Console::info("Deleting screenshots for deployment " . $deployment->getId());

        $bucket = $dbForPlatform->getDocument('buckets', 'screenshots');
        if ($bucket->isEmpty()) {
            Console::error('Failed to get bucket for deployment screenshots');
            return;
        }

        foreach ($screenshotIds as $id) {
            $file = $dbForPlatform->getDocument('bucket_' . $bucket->getSequence(), $id);

            if ($file->isEmpty()) {
                Console::error('Failed to get deployment screenshot: ' . $id);
                continue;
            }

            $path = $file->getAttribute('path', '');

            try {
                // Local devices report false for an object that is already gone; the row goes either way then.
                if (!$deviceForFiles->delete($path) && $deviceForFiles->exists($path)) {
                    Console::error('Failed to delete deployment screenshot: ' . $path);
                    continue;
                }

                $dbForPlatform->deleteDocument('bucket_' . $bucket->getSequence(), $id);
                Console::success('Deleted deployment screenshot: ' . $path);
            } catch (\Throwable $th) {
                Console::error('Failed to delete deployment screenshot: ' . $path);
                Console::error('[Error] Type: ' . get_class($th));
                Console::error('[Error] Message: ' . $th->getMessage());
                Console::error('[Error] File: ' . $th->getFile());
                Console::error('[Error] Line: ' . $th->getLine());
            }
        }
    }

    /**
     * @param Device $device
     * @param Document $deployment
     * @return void
     */
    private function deleteDeploymentFiles(Device $device, Document $deployment): void
    {
        $deploymentId = $deployment->getId();
        $deploymentPath = $deployment->getAttribute('sourcePath', '');

        if (empty($deploymentPath)) {
            Console::info("No deployment files for deployment " . $deploymentId);
            return;
        }

        Console::info("Deleting deployment files for deployment " . $deploymentId);

        try {
            if ($device->delete($deploymentPath)) {
                Console::success('Deleted deployment files: ' . $deploymentPath);
            } else {
                Console::error('Failed to delete deployment files: ' . $deploymentPath);
            }
        } catch (Throwable $th) {
            Console::error('Failed to delete deployment files: ' . $deploymentPath);
            Console::error('[Error] Type: ' . get_class($th));
            Console::error('[Error] Message: ' . $th->getMessage());
            Console::error('[Error] File: ' . $th->getFile());
            Console::error('[Error] Line: ' . $th->getLine());
        }
    }

    /**
     * @param Device $device
     * @param Document $deployment
     * @return void
     */
    /**
     * The build cache belongs to the function or site, not to a deployment,
     * so deleting the deployments leaves it behind.
     */
    private function deleteBuildCache(Device $deviceForBuilds, Document $project, Document $resource): void
    {
        try {
            $path = Deployments::resourceCachePath($project->getId(), $resource);
        } catch (Exception $th) {
            // A runtime that is no longer offered has no image to key a cache by
            Console::warning('Skipped build cache for ' . $resource->getId() . ': ' . $th->getMessage());
            return;
        }

        try {
            if ($deviceForBuilds->delete($path)) {
                Console::success('Deleted build cache: ' . $path);
            }
        } catch (Throwable $th) {
            Console::error('Failed to delete build cache: ' . $path);
            Console::error('[Error] Type: ' . get_class($th));
            Console::error('[Error] Message: ' . $th->getMessage());
        }
    }

    private function deleteBuildFiles(Device $device, Document $deployment): void
    {
        $deploymentId = $deployment->getId();
        $buildPath = $deployment->getAttribute('buildPath', '');
        $directory = $device->getPath($deploymentId);

        // The whole directory, not just buildPath: a build canceled or deleted
        // before it completed leaves its staged source there (see
        // Deployments::payload()), and other files besides the artifact.
        try {
            if (Deployments::deleteBuildDirectory($device, $deploymentId)) {
                Console::success('Deleted build directory: ' . $directory);
            } else {
                Console::error('Failed to delete build directory: ' . $directory);
            }
        } catch (Throwable $th) {
            Console::error('Failed to delete build directory: ' . $directory);
            Console::error('[Error] Message: ' . $th->getMessage());
        }

        // A buildPath outside that directory is deleted on its own.
        if (empty($buildPath) || \str_starts_with($buildPath, $directory . '/')) {
            return;
        }

        try {
            if ($device->delete($buildPath)) {
                Console::success('Deleted build files: ' . $buildPath);
            } else {
                Console::error('Failed to delete build files: ' . $buildPath);
            }
        } catch (Throwable $th) {
            Console::error('Failed to delete deployment files: ' . $buildPath);
            Console::error('[Error] Type: ' . get_class($th));
            Console::error('[Error] Message: ' . $th->getMessage());
            Console::error('[Error] File: ' . $th->getFile());
            Console::error('[Error] Line: ' . $th->getLine());
        }
    }

    /**
     * @param callable $getProjectDB
     * @param Device $deviceForFunctions
     * @param Device $deviceForSites
     * @param Device $deviceForBuilds
     * @param Document $document
     * @param Document $project
     * @param Executor $executor
     * @return void
     * @throws Exception
     */
    private function deleteDeployment(Database $dbForPlatform, callable $getProjectDB, Device $deviceForFunctions, Device $deviceForSites, Device $deviceForBuilds, Device $deviceForFiles, Document $document, Provider $certificates, Document $project, Executor $executor, Bus $bus): void
    {
        $projectId = $project->getId();
        $dbForProject = $getProjectDB($project);
        $deploymentId = $document->getId();
        $deploymentInternalId = $document->getSequence();

        $this->updateLatestDeployment($dbForProject, $document);

        /**
         * Delete deployment files
         */
        match ($document->getAttribute('resourceType')) {
            'functions' => $this->deleteDeploymentFiles($deviceForFunctions, $document),
            'sites' => $this->deleteDeploymentFiles($deviceForSites, $document),
            default => throw new Exception('Invalid resource type')
        };

        /**
         * Delete deployment screenshots
         */
        $this->deleteDeploymentScreenshots($deviceForFiles, $dbForPlatform, $document);

        /**
         * Delete deployment build
         */
        $this->deleteBuildFiles($deviceForBuilds, $document);

        /**
         * Delete rules associated with the deployment
         */
        Console::info("Deleting rules for deployment " . $deploymentId);
        $this->deleteByGroup('rules', [
            Query::equal('trigger', ['deployment']),
            Query::equal('type', ['deployment']),
            Query::equal('deploymentInternalId', [$deploymentInternalId]),
            Query::equal('projectInternalId', [$project->getSequence()])
        ], $dbForPlatform, function (Document $document) use ($dbForPlatform, $certificates, $bus) {
            $this->deleteRule($dbForPlatform, $document, $certificates, $bus);
        });

        /**
         * Request executor to delete the deployment container
         */
        Console::info("Requesting executor to delete deployment container for deployment " . $deploymentId);
        try {
            $executor->deleteRuntime($project->getId(), $deploymentId);
        } catch (Throwable $th) {
            Console::warning("Runtime for deployment {$deploymentId} skipped: " . $th->getMessage());
        }
    }

    /**
     * Point the function or site at its newest remaining deployment when its latest one no longer exists.
     * Retention deletes deployments here, without the delete endpoints that do the same, and an endpoint
     * may have picked a deployment that a parallel request was deleting.
     */
    private function updateLatestDeployment(Database $dbForProject, Document $deployment): void
    {
        $collection = $deployment->getAttribute('resourceType', '');
        if (!\in_array($collection, [RESOURCE_TYPE_FUNCTIONS, RESOURCE_TYPE_SITES], true)) {
            return;
        }

        $dbForProject->withTransaction(function () use ($dbForProject, $collection, $deployment): void {
            $resource = $dbForProject->getDocument($collection, $deployment->getAttribute('resourceId', ''), [Query::select(['$id', '$sequence', 'latestDeploymentId'])], forUpdate: true);
            if ($resource->isEmpty() || !$dbForProject->getDocument('deployments', $resource->getAttribute('latestDeploymentId', ''))->isEmpty()) {
                return;
            }

            $latest = $dbForProject->findOne('deployments', [
                Query::equal('resourceType', [$collection]),
                Query::equal('resourceInternalId', [$resource->getSequence()]),
                Query::orderDesc('$createdAt'),
                Query::orderDesc('$sequence'),
            ]);

            $dbForProject->updateDocument($collection, $resource->getId(), new Document([
                'latestDeploymentId' => $latest->getId(),
                'latestDeploymentInternalId' => $latest->isEmpty() ? '' : $latest->getSequence(),
                'latestDeploymentCreatedAt' => $latest->isEmpty() ? null : $latest->getCreatedAt(),
                'latestDeploymentStatus' => $latest->getAttribute('status', ''),
            ]));
        });
    }

    /**
     * @param string $collection collectionID
     * @param array $queries
     * @param Database $database
     * @param ?callable $callback
     * @param int $batchSize
     * @return void
     * @throws DatabaseException
     */
    protected function deleteByGroup(
        string $collection,
        array $queries,
        Database $database,
        ?callable $callback = null,
        int $batchSize = Database::BATCH_SIZE
    ): void {
        $start = \microtime(true);

        $message = 'collection:'.$database->getNamespace().'_'.$collection;
        if ($database->hasSharedTables()) {
            $message .= ' Tenant:'.$database->getTenant();
        }

        /**
         * deleteDocuments uses a cursor, we need to add a unique order by field or use default
         */
        try {
            $count = $database->deleteDocuments(
                $collection,
                $queries,
                $batchSize,
                onNext: $callback
            );
        } catch (Throwable $th) {
            $tenant = $database->hasSharedTables() ? 'Tenant:'. $database->getTenant() : '';
            Console::error("Failed to delete documents for {$message} :{$th->getMessage()}");
            return;
        }

        $end = \microtime(true);
        Console::info("Deleted {$count} documents by group in " . ($end - $start) . " seconds {$message}");
    }

    /**
     * @param string $collection collectionID
     * @param Query[] $queries
     * @param Database $database
     * @param callable|null $callback
     * @return void
     * @throws Exception
     */
    protected function listByGroup(string $collection, array $queries, Database $database, ?callable $callback = null): void
    {
        $count = 0;
        $start = \microtime(true);

        foreach ($database->cursor($collection, $queries, batchSize: 1000) as $document) {
            if ($callback !== null) {
                $callback($document);
            }
            $count++;
        }

        $end = \microtime(true);

        $message = 'collection:'.$database->getNamespace().'_'.$collection;
        if ($database->hasSharedTables()) {
            $message .= ' Tenant:'.$database->getTenant();
        }

        Console::info("Listed {$count} documents by group in " . ($end - $start) . " seconds {$message}");
    }

    /**
     * @param Database $dbForPlatform
     * @param Document $document rule document
     * @return void
     */
    protected function deleteRule(Database $dbForPlatform, Document $document, Provider $certificates, Bus $bus): void
    {
        $domain = $document->getAttribute('domain');

        // A queued deletion can outlive its rule. Leave TLS and routing alone
        // when the domain has since been recreated.
        if ($dbForPlatform->findOne('rules', [Query::equal('domain', [$domain])])->isEmpty()) {
            $bus->dispatch(new RuleDeleted($document->getArrayCopy()));
            $certificates->deleteCertificate($domain, $document->getAttribute('deploymentResourceType', $document->getAttribute('type')));
        }

        // Delete certificate document, so Appwrite is aware of change
        if (isset($document['certificateId'])) {
            $dbForPlatform->deleteDocument('certificates', $document['certificateId']);
        }

        // Record checks belong to this rule alone, even when its domain was recreated
        $dbForPlatform->deleteDocuments('ruleRecords', [
            Query::equal('ruleInternalId', [$document->getSequence()]),
        ]);
    }

    /**
     * @param callable $getProjectDB
     * @param Device $deviceForFiles
     * @param Document $document
     * @param Document $project
     * @return void
     */
    private function deleteBucket(Database $dbForPlatform, callable $getProjectDB, Device $deviceForFiles, Document $document, Document $project): void
    {
        // Monitors scoped to the bucket go with it; their alert history stays.
        (new Monitors($dbForPlatform))->deleteWatching($project, 'bucket', $document);

        $dbForProject = $getProjectDB($project);

        $dbForProject->deleteCollection('bucket_' . $document->getSequence());

        $deviceForFiles->deletePath($document->getId());
    }

    /**
     * Cascades a video deletion across its timelines, renditions and captions —
     * including the per-rendition and per-caption segment rows — then removes the
     * transcoded output tree and this video's scratch jobs under videos-tmp/jobs.
     *
     * @param callable $getProjectDB
     * @param Device $deviceForVideos
     * @param Document $document
     * @param Document $project
     * @return void
     * @throws Exception
     */
    private function deleteVideo(callable $getProjectDB, Device $deviceForVideos, Document $document, Document $project): void
    {
        $dbForProject = $getProjectDB($project);
        $videoInternalId = $document->getSequence();

        VideosBase::deleteMatchingDocuments($dbForProject, 'videosTimelines', [
            Query::equal('videoInternalId', [$videoInternalId]),
        ]);

        // Child documents still exist here (the HTTP action only deleted the
        // video row), so reuse the per-child cleaners for segments and files
        // before dropping the parent rows.
        // Child cleanup never uses the segments lists, so read the rows without them.
        $dbForProject->skipFilters(function () use ($dbForProject, $getProjectDB, $deviceForVideos, $project, $videoInternalId): void {
            $this->listByGroup('videosRenditions', [
                Query::equal('videoInternalId', [$videoInternalId]),
            ], $dbForProject, function (Document $rendition) use ($getProjectDB, $deviceForVideos, $project) {
                $this->deleteVideoRendition($getProjectDB, $deviceForVideos, $rendition, $project);
            });

            VideosBase::deleteMatchingDocuments($dbForProject, 'videosRenditions', [
                Query::equal('videoInternalId', [$videoInternalId]),
            ]);

            $this->listByGroup('videosCaptions', [
                Query::equal('videoInternalId', [$videoInternalId]),
            ], $dbForProject, function (Document $caption) use ($getProjectDB, $deviceForVideos, $project) {
                $this->deleteVideoCaption($getProjectDB, $deviceForVideos, $caption, $project);
            });

            VideosBase::deleteMatchingDocuments($dbForProject, 'videosCaptions', [
                Query::equal('videoInternalId', [$videoInternalId]),
            ]);
        }, APP_VIDEOS_SUBQUERIES);

        try {
            $deviceForVideos->deletePath($document->getId());
        } catch (Throwable $th) {
            Console::error('Failed to delete video storage directory: ' . $th->getMessage());
        }

        try {
            $this->deleteVideoTmpJobs($project->getId(), $document->getId());
        } catch (Throwable $th) {
            Console::error('Failed to delete video temp jobs: ' . $th->getMessage());
        }
    }

    /**
     * Remove scratch folders under videos-tmp/jobs for a project, one video,
     * or one job when `$job` is set (for example `rendition-{id}`).
     *
     * Each videos job clears its own folder, but one killed mid-run leaves it
     * behind. In cloud that scratch is a per-pod emptyDir this worker does not
     * mount, so the root is missing and this is a no-op. On Docker Compose it
     * is a named volume that outlives restarts, and only this sweep removes a
     * deleted project's or video's leftovers.
     */
    private function deleteVideoTmpJobs(string $projectId, string $videoId = '', string $job = ''): void
    {
        $root = VideosBase::tmpJobsRoot();
        if (!\is_dir($root)) {
            return;
        }

        foreach (\scandir($root) ?: [] as $name) {
            if ($name[0] === '.' || !VideosBase::jobMatches($name, $projectId, $videoId, $job)) {
                continue;
            }

            $path = $root . '/' . $name;
            // The device walks the tree itself; no shell, no escaping. A job
            // clearing its own folder at the same time fails the walk but
            // leaves nothing behind, which is all that matters here.
            if (!(new Local($root))->deletePath($name)) {
                if (\is_dir($path)) {
                    Console::error('Failed removing video tmp [' . $path . ']');
                }
                continue;
            }

            Console::info('Removed video tmp [' . $path . ']');
        }
    }

    /**
     * Removes a rendition's segment rows and packaged output directory.
     *
     * Safe to run after the rendition row itself is already gone: the
     * document snapshot in the delete message still carries `$sequence` and
     * `path`. Safe to run twice — `deleteByGroup` is a no-op on an empty
     * match and missing storage is ignored.
     *
     * @param callable $getProjectDB
     * @param Device $deviceForVideos
     * @param Document $document
     * @param Document $project
     * @return void
     */
    private function deleteVideoRendition(callable $getProjectDB, Device $deviceForVideos, Document $document, Document $project): void
    {
        $dbForProject = $getProjectDB($project);

        VideosBase::deleteMatchingDocuments($dbForProject, 'videosRenditionsSegments', [
            Query::equal('renditionInternalId', [$document->getSequence()]),
        ]);

        $path = $document->getAttribute('path', '');

        if ($path === '') {
            return;
        }

        try {
            // `path` is an absolute getPath() value. deletePath() prefixes the
            // device root, so an absolute argument would miss the directory.
            $deviceForVideos->delete($path, true);
        } catch (Throwable $th) {
            Console::error('Failed to delete rendition storage directory: ' . $th->getMessage());
        }
    }

    /**
     * Removes a caption's segment rows and packaged VTT file.
     *
     * @param callable $getProjectDB
     * @param Device $deviceForVideos
     * @param Document $document
     * @param Document $project
     * @return void
     */
    private function deleteVideoCaption(callable $getProjectDB, Device $deviceForVideos, Document $document, Document $project): void
    {
        $dbForProject = $getProjectDB($project);

        VideosBase::deleteMatchingDocuments($dbForProject, 'videosCaptionsSegments', [
            Query::equal('captionInternalId', [$document->getSequence()]),
        ]);

        $path = $document->getAttribute('path', '');

        if ($path === '') {
            return;
        }

        try {
            $deviceForVideos->delete($path);
        } catch (Throwable $th) {
            Console::error('Failed to delete caption storage file: ' . $th->getMessage());
        }
    }

    private function deleteDistributionApp(Database $dbForPlatform, callable $getProjectDB, Device $deviceForDistribution, Builds $distributionBuilds, Document $app, Document $project, ?Group $pools): void
    {
        $dbForProject = $getProjectDB($project);
        $schedules = new Schedules($dbForPlatform);
        $appInternalId = $app->getSequence();

        $this->listByGroup('distributionBuilds', [
            Query::equal('appInternalId', [$appInternalId]),
        ], $dbForProject, function (Document $build) use ($dbForPlatform, $getProjectDB, $deviceForDistribution, $distributionBuilds, $project) {
            $this->deleteDistributionBuild($dbForPlatform, $getProjectDB, $deviceForDistribution, $distributionBuilds, $build, $project);
        });
        $this->deleteByGroup('distributionBuilds', [
            Query::equal('appInternalId', [$appInternalId]),
            Query::orderAsc(),
        ], $dbForProject);

        $this->listByGroup('distributionSubmissions', [
            Query::equal('appInternalId', [$appInternalId]),
        ], $dbForProject, function (Document $submission) use ($schedules, $project, $pools) {
            $schedules->stop($project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $submission->getId());

            if ($pools !== null) {
                Submissions::unclaim($pools, $submission);
            }
        });
        $this->deleteByGroup('distributionSubmissions', [
            Query::equal('appInternalId', [$appInternalId]),
            Query::orderAsc(),
        ], $dbForProject);

        $this->listByGroup('distributionArtifacts', [
            Query::equal('appInternalId', [$appInternalId]),
        ], $dbForProject, function (Document $artifact) use ($dbForPlatform, $deviceForDistribution, $distributionBuilds, $project) {
            $this->deleteDistributionArtifact($dbForPlatform, $deviceForDistribution, $distributionBuilds, $artifact, $project);
        });
        $this->deleteByGroup('distributionArtifacts', [
            Query::equal('appInternalId', [$appInternalId]),
            Query::orderAsc(),
        ], $dbForProject);

        $image = Config::getParam('distribution')['images'][Platform::Android->value];
        $this->listByGroup('distributionTargets', [
            Query::equal('appInternalId', [$appInternalId]),
        ], $dbForProject, function (Document $target) use ($deviceForDistribution, $project, $image) {
            $this->deleteDistributionPath($deviceForDistribution, \dirname(Builds::cache($project, $target->getId(), $image)));
        });

        $this->listByGroup('distributionListings', [
            Query::equal('appInternalId', [$appInternalId]),
        ], $dbForProject, function (Document $listing) use ($deviceForDistribution) {
            $this->deleteDistributionPath($deviceForDistribution, 'listings/' . $listing->getId());
        });

        foreach (['distributionListings', 'distributionReleases', 'distributionTargets'] as $collection) {
            $this->deleteByGroup($collection, [
                Query::equal('appInternalId', [$appInternalId]),
                Query::orderAsc(),
            ], $dbForProject);
        }

        $this->deleteByGroup('variables', [
            Query::equal('resourceType', [RESOURCE_TYPE_DISTRIBUTION_APPS]),
            Query::equal('resourceInternalId', [$appInternalId]),
            Query::orderAsc(),
        ], $dbForProject);

        // The link row only: vcsComments are keyed by repository, and Distribution writes none.
        $this->deleteByGroup('repositories', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('resourceInternalId', [$appInternalId]),
            Query::equal('resourceType', [RESOURCE_TYPE_DISTRIBUTION_APPS]),
            Query::orderAsc(),
        ], $dbForPlatform);
    }

    private function deleteDistributionBuild(Database $dbForPlatform, callable $getProjectDB, Device $deviceForDistribution, Builds $distributionBuilds, Document $build, Document $project): void
    {
        $this->cancelDistributionJob($distributionBuilds, $build);

        $this->deleteByGroup('distributionLeases', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('buildId', [$build->getId()]),
            Query::orderAsc(),
        ], $dbForPlatform);

        (new Schedules($dbForPlatform))->stop($project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_BUILD, $build->getId());

        $this->deleteByGroup('distributionLogs', [
            Query::equal('buildInternalId', [$build->getSequence()]),
            Query::orderAsc(),
        ], $getProjectDB($project));

        $this->deleteDistributionPath($deviceForDistribution, 'builds/' . $build->getId());
    }

    private function deleteDistributionArtifact(Database $dbForPlatform, Device $deviceForDistribution, Builds $distributionBuilds, Document $artifact, Document $project): void
    {
        $this->cancelDistributionJob($distributionBuilds, $artifact);

        (new Schedules($dbForPlatform))->stop($project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_BUILD, $artifact->getId());

        $this->deleteDistributionPath($deviceForDistribution, 'signed/' . $artifact->getId());
        $this->deleteDistributionPath($deviceForDistribution, 'signing/' . $artifact->getId());

        $path = $artifact->getAttribute('path', '');

        if ($path === '') {
            return;
        }

        if ($artifact->getAttribute('status') === ArtifactStatus::Uploading->value) {
            try {
                $deviceForDistribution->abort($path, $artifact->getAttribute('metadata', [])['uploadId'] ?? '');
            } catch (Throwable $th) {
                Console::warning('Failed to abort artifact upload ' . $artifact->getId() . ': ' . $th->getMessage());
            }
        }

        try {
            $deviceForDistribution->delete($path);
        } catch (Throwable $th) {
            Console::error('Failed to delete artifact file ' . $artifact->getId() . ': ' . $th->getMessage());
        }
    }

    private function deleteDistributionRelease(Database $dbForPlatform, callable $getProjectDB, Document $release, Document $project, ?Group $pools): void
    {
        $dbForProject = $getProjectDB($project);
        $schedules = new Schedules($dbForPlatform);

        $this->listByGroup('distributionSubmissions', [
            Query::equal('releaseInternalId', [$release->getSequence()]),
        ], $dbForProject, function (Document $submission) use ($dbForProject, $schedules, $project, $pools) {
            if (Submissions::isActive($submission->getAttribute('status', ''), (float) $submission->getAttribute('rollout', 1))) {
                Console::warning('Keeping active submission ' . $submission->getId() . ' of a deleted release');
                return;
            }

            $schedules->stop($project, SCHEDULE_RESOURCE_TYPE_DISTRIBUTION_SUBMISSION, $submission->getId());

            if ($pools !== null) {
                Submissions::unclaim($pools, $submission);
            }

            $dbForProject->deleteDocument('distributionSubmissions', $submission->getId());
        });
    }

    private function deleteExpiredDistributionArtifacts(Database $dbForPlatform, Document $project, callable $getProjectDB, Device $deviceForDistribution, Builds $distributionBuilds, ?callable $locks): void
    {
        $dbForProject = $getProjectDB($project);
        if ($dbForProject->findCollection('distributionArtifacts') === null) {
            return;
        }

        Console::info('Delete expired distribution artifacts');

        $abandoned = DateTime::addSeconds(new \DateTime(), -APP_STORAGE_UPLOAD_RETENTION);

        $this->listByGroup('distributionArtifacts', [
            Query::select(['$id', 'appId']),
            Query::equal('status', [ArtifactStatus::Uploading->value]),
            Query::updatedBefore($abandoned),
        ], $dbForProject, function (Document $artifact) use ($dbForPlatform, $dbForProject, $project, $deviceForDistribution, $distributionBuilds, $locks, $abandoned) {
            $deleteUpload = function (?Distributed $lock = null) use ($dbForPlatform, $dbForProject, $project, $deviceForDistribution, $distributionBuilds, $artifact, $abandoned): void {
                // Re-read under the lock: a chunk may have landed since the listing.
                $artifact = $dbForProject->getDocument('distributionArtifacts', $artifact->getId());
                if (
                    $artifact->isEmpty()
                    || $artifact->getAttribute('status') !== ArtifactStatus::Uploading->value
                    || \strtotime($artifact->getUpdatedAt()) >= \strtotime($abandoned)
                ) {
                    return;
                }

                if ($lock !== null && !$lock->refresh()) {
                    return;
                }

                $this->deleteDistributionArtifact($dbForPlatform, $deviceForDistribution, $distributionBuilds, $artifact, $project);
                $dbForProject->deleteDocument('distributionArtifacts', $artifact->getId());
            };

            if (\is_null($locks)) {
                $deleteUpload();
                return;
            }

            try {
                // Same key as the upload endpoint, so a resuming chunk and the cleanup never interleave.
                $locks('distribution:artifact:' . $project->getId() . ':' . $artifact->getAttribute('appId', '') . ':' . $artifact->getId(), 600, $deleteUpload);
            } catch (LockContention) {
                Console::info('Artifact upload in progress, skipping cleanup: ' . $artifact->getId());
            }
        });

        $this->listByGroup('distributionArtifacts', [
            Query::lessThan('expiresAt', DateTime::now()),
            Query::notEqual('status', ArtifactStatus::Uploading->value),
        ], $dbForProject, function (Document $artifact) use ($dbForPlatform, $dbForProject, $project, $deviceForDistribution, $distributionBuilds) {
            $reference = Query::equal('artifactInternalId', [$artifact->getSequence()]);

            if (
                $dbForProject->count('distributionSubmissions', [$reference, Query::equal('status', Submissions::ACTIVE)], 1) > 0
                || $dbForProject->count('distributionSubmissions', [$reference, Query::equal('status', [SubmissionStatus::Published->value]), Query::lessThan('rollout', 1.0)], 1) > 0
            ) {
                return;
            }

            $this->deleteDistributionArtifact($dbForPlatform, $deviceForDistribution, $distributionBuilds, $artifact, $project);
            $dbForProject->deleteDocument('distributionArtifacts', $artifact->getId());
        });
    }

    /**
     * Each build is made terminal first, so the exit of its killed job is not retried.
     */
    private function cancelDistributionBuilds(Database $dbForProject, Builds $distributionBuilds): void
    {
        $this->listByGroup('distributionBuilds', [
            Query::equal('status', Builds::ACTIVE),
        ], $dbForProject, function (Document $build) use ($dbForProject, $distributionBuilds) {
            $dbForProject->updateDocument('distributionBuilds', $build->getId(), new Document([
                'status' => BuildStatus::Canceled->value,
            ]));
            $this->cancelDistributionJob($distributionBuilds, $build);
        });
    }

    private function cancelDistributionJob(Builds $distributionBuilds, Document $subject): void
    {
        try {
            $distributionBuilds->cancel($subject);
        } catch (Throwable $th) {
            Console::error('Failed to cancel distribution job of ' . $subject->getId() . ': ' . $th->getMessage());
        }
    }

    private function deleteDistributionPath(Device $deviceForDistribution, string $path): void
    {
        try {
            $deviceForDistribution->deletePath($path);
        } catch (Throwable $th) {
            Console::error('Failed to delete distribution path ' . $path . ': ' . $th->getMessage());
        }
    }

    /**
     * @param Database $dbForPlatform
     * @param callable $getProjectDB
     * @param Document $installation
     * @param Document $project
     * @return void
     * @throws Exception
     */
    private function deleteInstallation(Database $dbForPlatform, callable $getProjectDB, Document $installation, Document $project): void
    {
        $dbForProject = $getProjectDB($project);

        foreach (['sites', 'functions', 'distributionApps'] as $collection) {
            $this->listByGroup($collection, [
                Query::equal('installationInternalId', [$installation->getSequence()])
            ], $dbForProject, function (Document $document) use ($collection, $dbForProject, $dbForPlatform) {
                $repositoryId = $document->getAttribute('repositoryId', '');
                if (!empty($repositoryId)) {
                    $dbForPlatform->deleteDocument('repositories', $repositoryId);
                }

                $changes = [
                    'installationId' => '',
                    'installationInternalId' => '',
                    'providerRepositoryId' => '',
                    'providerBranch' => '',
                    'providerSilentMode' => false,
                    'providerRootDirectory' => '',
                    'repositoryId' => '',
                    'repositoryInternalId' => '',
                ];

                if ($collection === 'distributionApps') {
                    $changes['providerBranches'] = [];
                    $changes['providerPaths'] = [];
                    $changes['providerTags'] = [];
                }

                $dbForProject->updateDocument($collection, $document->getId(), new Document($changes));
            });
        }
    }

    /**
     * @param callable $getProjectDB
     * @param ?Document $function
     * @param Document $project
     * @param Executor $executor
     * @return void
     * @throws Exception
     */
    private function deleteRuntimes(callable $getProjectDB, ?Document $function, Document $project, Executor $executor): void
    {
        $deleteByFunction = function (Document $function) use ($getProjectDB, $project, $executor) {
            $this->listByGroup(
                'deployments',
                [
                    Query::equal('resourceInternalId', [$function->getSequence()]),
                    Query::equal('resourceType', ['functions']),
                ],
                $getProjectDB($project),
                function (Document $deployment) use ($project, $executor) {
                    $deploymentId = $deployment->getId();

                    try {
                        $executor->deleteRuntime($project->getId(), $deploymentId);
                        Console::info("Runtime for deployment {$deploymentId} deleted.");
                    } catch (Throwable $th) {
                        Console::warning("Runtime for deployment {$deploymentId} skipped:");
                        Console::error('[Error] Type: ' . get_class($th));
                        Console::error('[Error] Message: ' . $th->getMessage());
                        Console::error('[Error] File: ' . $th->getFile());
                        Console::error('[Error] Line: ' . $th->getLine());
                    }
                }
            );
        };

        if ($function !== null) {
            // Delete function runtimes
            $deleteByFunction($function);
        } else {
            // Delete all project runtimes
            $this->listByGroup(
                'functions',
                [],
                $getProjectDB($project),
                function (Document $function) use ($deleteByFunction) {
                    $deleteByFunction($function);
                }
            );
        }
    }

    private function deleteTransactionLogs(callable $getProjectDB, Document $document, Document $project): void
    {
        $dbForProject = $getProjectDB($project);
        $transactionId = $document->getId();
        $transactionInternalId = $document->getSequence();

        try {
            $dbForProject->deleteDocuments('transactionLogs', [
                Query::equal('transactionInternalId', [$transactionInternalId]),
            ]);
            Console::info("Transaction logs for transaction {$transactionId} deleted.");
        } catch (Throwable $th) {
            Console::error("Failed to delete transaction logs for transaction {$transactionId}: " . $th->getMessage());
        }
    }

    private function deleteExpiredTransactions(Document $project, callable $getProjectDB): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Delete expired transactions');

        $dbForProject = $getProjectDB($project);
        $transactionInternalIds = [];

        try {
            $dbForProject->deleteDocuments('transactions', [
                Query::lessThan('expiresAt', DateTime::format(new \DateTime())),
            ], onNext: function (Document $transaction) use (&$transactionInternalIds) {
                $transactionInternalIds[] = $transaction->getSequence();
            });
        } catch (Throwable $th) {
            Console::error("Failed to find expired transactions for project {$project->getId()}: " . $th->getMessage());
        }

        if (empty($transactionInternalIds)) {
            return;
        }

        foreach (\array_chunk($transactionInternalIds, \max(1, $dbForProject->getMaxQueryValues())) as $batch) {
            $dbForProject->deleteDocuments('transactionLogs', [
                Query::equal('transactionInternalId', $batch),
            ]);
        }
    }

    /**
     * The push ledger (pushLedger) is the append-only record of QoS 1 push
     * messages the MQTT broker keeps so it can replay any a client missed while offline.
     * Replay only ever reaches back one week, so entries older than that are dead weight
     * and are pruned here, mirroring how expired presences are cleaned up.
     */
    private function deleteExpiredPushLedger(Document $project, callable $getProjectDB): void
    {
        Console::info('Delete expired push ledger messages');

        $dbForProject = $getProjectDB($project);
        if ($dbForProject->findCollection('pushLedger') === null) {
            return;
        }

        $expired = DateTime::addSeconds(new \DateTime(), -APP_PUSH_LEDGER_RETENTION);

        $dbForProject->deleteDocuments('pushLedger', [
            Query::lessThan('$createdAt', $expired),
        ]);
    }

    private function deleteExpiredUploads(Document $project, callable $getProjectDB, Device $deviceForFiles, ?callable $locks, ?Uploads $uploads): void
    {
        $dbForProject = $getProjectDB($project);
        $expired = DateTime::addSeconds(new \DateTime(), -APP_STORAGE_UPLOAD_RETENTION);

        $deleteExpired = function (Document $bucket) use ($project, $dbForProject, $deviceForFiles, $locks, $expired): bool {
            $collection = 'bucket_' . $bucket->getSequence();

            // Every chunk updates the document, and its signature stays empty until the upload completes.
            try {
                $this->listByGroup($collection, [
                    Query::select(['$id']),
                    Query::equal('signature', ['']),
                    Query::updatedBefore($expired),
                ], $dbForProject, function (Document $file) use ($project, $bucket, $collection, $dbForProject, $deviceForFiles, $locks, $expired) {
                    $deleteUpload = function (?Distributed $lock = null) use ($collection, $file, $dbForProject, $deviceForFiles, $expired): void {
                        // Re-read under the lock: a chunk may have landed since the listing.
                        $file = $dbForProject->getDocument($collection, $file->getId());
                        if (
                            $file->isEmpty()
                            || $file->getAttribute('signature') !== ''
                            || $file->getAttribute('chunksUploaded', 0) >= $file->getAttribute('chunksTotal', 1)
                            || \strtotime($file->getUpdatedAt()) >= \strtotime($expired)
                        ) {
                            return;
                        }

                        // Renewing before each step fences it: a lapsed lease stops here, and each step gets a full TTL.
                        if ($lock !== null && !$lock->refresh()) {
                            return;
                        }

                        $path = $file->getAttribute('path');
                        $metadata = $file->getAttribute('metadata', []);
                        try {
                            $aborted = $deviceForFiles->abort($path, $metadata['uploadId'] ?? '');
                        } catch (NotFoundException) {
                            $aborted = true;
                        } catch (Throwable $th) {
                            Console::warning('Failed to abort upload ' . $file->getId() . ': ' . $th->getMessage());
                            $aborted = false;
                        }

                        if ($lock !== null && !$lock->refresh()) {
                            return;
                        }

                        $attempts = ($metadata['abortAttempts'] ?? 0) + 1;
                        if (!$aborted && $attempts < self::UPLOAD_ABORT_ATTEMPTS) {
                            // Keep the upload ID for the next run; preserved dates keep the row idle.
                            $metadata['abortAttempts'] = $attempts;
                            $dbForProject->withPreserveDates(true, fn () => $dbForProject->updateDocument($collection, $file->getId(), new Document([
                                '$updatedAt' => $file->getUpdatedAt(),
                                'metadata' => $metadata,
                            ])));
                            return;
                        }

                        // A stale upload ID can fail every abort, so after the last attempt remove the path and drop the row.
                        if (!$aborted) {
                            try {
                                $deviceForFiles->delete($path, true);
                            } catch (Throwable $th) {
                                Console::warning('Failed to delete upload ' . $file->getId() . ': ' . $th->getMessage());
                            }

                            if ($lock !== null && !$lock->refresh()) {
                                return;
                            }
                        }

                        $dbForProject->deleteDocument($collection, $file->getId());
                    };

                    if (\is_null($locks)) {
                        $deleteUpload();
                        return;
                    }

                    try {
                        // Same key as the upload endpoint, so a resuming chunk and the cleanup never interleave.
                        $locks('storage:file:' . $project->getId() . ':' . $bucket->getId() . ':' . $file->getId(), 600, $deleteUpload);
                    } catch (LockContention) {
                        Console::info('Upload in progress, skipping cleanup: ' . $file->getId());
                    }
                });
            } catch (Throwable $th) {
                Console::error('Failed to delete expired uploads in bucket ' . $bucket->getId() . ': ' . $th->getMessage());
                return false;
            }

            return true;
        };

        // Without a hint, or once per retention period, every bucket is scanned: hints can be lost.
        $pending = null;
        if ($uploads !== null) {
            try {
                $pending = $uploads->claimScan($project->getId()) ? null : $uploads->buckets($project->getId());
            } catch (Throwable $th) {
                Console::warning('Failed to read pending uploads: ' . $th->getMessage());
            }
        }

        if ($uploads === null || $pending === null) {
            Console::info('Delete expired uploads in every bucket');
            $this->listByGroup('buckets', [
                Query::select(['$id', '$sequence']),
            ], $dbForProject, function (Document $bucket) use ($deleteExpired, $project, $uploads): void {
                if ($deleteExpired($bucket)) {
                    return;
                }

                // The next full scan is days away, so the hourly runs retry this bucket.
                try {
                    $uploads?->track($project->getId(), $bucket->getId());
                } catch (Throwable $th) {
                    Console::warning('Failed to track bucket ' . $bucket->getId() . ' for retry: ' . $th->getMessage());
                }
            });
            return;
        }

        Console::info('Delete expired uploads in ' . \count($pending) . ' buckets');
        foreach ($pending as $bucketId) {
            try {
                $bucket = $dbForProject->getDocument('buckets', $bucketId, [Query::select(['$id', '$sequence'])]);
                if (!$bucket->isEmpty()) {
                    $deleteExpired($bucket);
                }

                // The next chunked upload to this bucket tracks it again.
                if ($bucket->isEmpty() || $dbForProject->findOne('bucket_' . $bucket->getSequence(), [
                    Query::select(['$id']),
                    Query::equal('signature', ['']),
                ])->isEmpty()) {
                    $uploads->forget($project->getId(), $bucketId);
                }
            } catch (Throwable $th) {
                Console::error('Failed to check pending uploads in bucket ' . $bucketId . ': ' . $th->getMessage());
            }
        }
    }

    private function deleteExpiredPresences(Document $project, callable $getProjectDB, UsagePublisher $publisherForUsage): void
    {
        Console::info('Delete expired presences');

        $dbForProject = $getProjectDB($project);

        $now = DateTime::format(new \DateTime());

        $deleted = $dbForProject->deleteDocuments('presenceLogs', [
            Query::lessThan('expiresAt', $now),
        ]);

        if ($deleted > 0) {
            $usage = (new UsageContext())->addMetric(METRIC_USERS_PRESENCE, -$deleted);
            $publisherForUsage->enqueue(new Usage(
                project: $project,
                metrics: $usage->getMetrics(),
            ));
        }
    }

    /**
     * Fail reviews the review service never finished. A worker that dies under a review on every
     * delivery leaves its message dead-lettered by the queue and the review queued or processing
     * for good. Failed reviews are not billed, so this only ends them; they count as failed
     * like any other.
     */
    private function failStaleReviews(Document $project, callable $getProjectDB, UsagePublisher $publisherForUsage): void
    {
        if ($project->getId() === 'console') {
            return;
        }

        Console::info('Fail stale reviews');

        /** @var Database $dbForProject */
        $dbForProject = $getProjectDB($project);

        $date = DateTime::addSeconds(new \DateTime(), -self::REVIEW_STUCK_RETENTION_SECONDS);
        $reason = 'The review did not finish within ' . (self::REVIEW_STUCK_RETENTION_SECONDS / 3600) . ' hours.';

        $queries = [
            Query::select([...$this->selects, 'repositoryId', 'repositoryInternalId']),
            Query::equal('status', ['queued', 'processing']),
            Query::lessThan('$updatedAt', $date),
        ];

        /** @var array<string, array{internalId: string, count: int}> $failed by repository */
        $failed = [];

        $sweep = function (Document $review) use ($dbForProject, $project, $date, $reason, &$failed) {
            try {
                // Re-read under a row lock: a report that landed after the list query wins.
                $ended = $dbForProject->withTransaction(function () use ($dbForProject, $review, $date, $reason): bool {
                    $current = $dbForProject->getDocument('reviews', $review->getId(), forUpdate: true);
                    if (
                        !\in_array($current->getAttribute('status'), ['queued', 'processing'], true)
                        || \strtotime((string) $current->getUpdatedAt()) >= \strtotime($date)
                    ) {
                        return false;
                    }

                    $dbForProject->updateDocument('reviews', $review->getId(), new Document([
                        'status' => 'failed',
                        'reason' => $reason,
                        'completedAt' => DateTime::now(),
                    ]));

                    return true;
                });
            } catch (Throwable $th) {
                Console::error("Failed to fail stale review {$review->getId()} for project {$project->getId()}: " . $th->getMessage());

                return;
            }

            if (!$ended) {
                return;
            }

            Console::info("Failed stale review {$review->getId()} for project {$project->getId()}");

            $repositoryId = $review->getAttribute('repositoryId', '');
            $failed[$repositoryId] ??= ['internalId' => $review->getAttribute('repositoryInternalId', ''), 'count' => 0];
            $failed[$repositoryId]['count']++;
        };

        $this->listByGroup('reviews', $queries, $dbForProject, $sweep);

        foreach ($failed as $repositoryId => $repository) {
            $usage = (new UsageContext())
                ->setService('reviews')
                ->setResource('repository')
                ->setResourceId($repositoryId)
                ->setResourceInternalId($repository['internalId'])
                ->addMetric(METRIC_REVIEWS_FAILED, $repository['count']);

            $publisherForUsage->enqueue(new Usage(
                project: $project,
                metrics: $usage->getMetrics(),
            ));
        }

        Span::add('reviews.stale.failed', \array_sum(\array_column($failed, 'count')));
    }
}
