<?php

use Appwrite\Database\Factory as DatabaseFactory;
use Appwrite\Deployment\Deployments;
use Appwrite\Deployment\Retention;
use Appwrite\Distribution\Builds;
use Appwrite\Distribution\Stores;
use Appwrite\Event\Event;
use Appwrite\Event\Message\ProjectContext;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Event\Publisher\DistributionBuild as DistributionBuildPublisher;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Webhook;
use Appwrite\Usage\Context;
use OpenRuntimes\Orchestrator\Jobs;
use Utopia\Audit\Adapter\Database as AdapterDatabase;
use Utopia\Audit\Audit as UtopiaAudit;
use Utopia\Cache\Cache;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\Http\Http;
use Utopia\Pools\Group;
use Utopia\Queue\Message;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;
use Utopia\Registry\Registry;
use Utopia\Span\Span;
use Utopia\Storage\Device\Telemetry as TelemetryDevice;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;

/**
 * Register per-job resources on the given container.
 * These resources depend on the queue message or keep mutable state and
 * must be fresh for each worker job.
 */
return function (Container $container): void {
    $container->set('usage', fn () => new Context(), []);

    $container->set('authorization', function () {
        $authorization = new Authorization();
        $authorization->disable();

        return $authorization;
    }, []);

    $container->set('databaseFactory', fn (Registry $register, Group $pools, Cache $cache, Authorization $authorization) => $register->get('databaseFactory')(
        $pools,
        $cache,
        $authorization
    ), ['register', 'pools', 'cache', 'authorization']);

    $container->set('dbForPlatform', fn (DatabaseFactory $databaseFactory, Message $message) => $databaseFactory->platform(metadata: ['scope' => 'worker.' . $message->getQueue()]), ['databaseFactory', 'message']);

    $container->set('projectContext', function (Message $message): ProjectContext {
        $payload = $message->getPayload();
        $project = $payload['project'] ?? [];

        return ProjectContext::fromArray(\is_array($project) ? $project : []);
    }, ['message']);

    $container->set('project', function (Message $message, ProjectContext $projectContext, Document $console, Database $dbForPlatform) {
        $payload = $message->getPayload();
        $project = new Document($payload['project'] ?? []);

        if ($project->isEmpty()) {
            return $project;
        }

        if ($project->getId() === 'console') {
            return new Document($console->getArrayCopy());
        }

        $project = $dbForPlatform->getDocument('projects', $project->getId());

        Span::add('project.id', $project->getId());

        if ($projectContext->sequence !== '' && (string) $project->getSequence() !== $projectContext->sequence) {
            return new Document();
        }

        return $project;
    }, ['message', 'projectContext', 'console', 'dbForPlatform']);

    $container->set('dbForProject', fn (DatabaseFactory $databaseFactory, Document $project, Database $dbForPlatform, Message $message) => $project->isEmpty() || $project->getId() === 'console'
        ? $dbForPlatform
        : $databaseFactory->project(
            $project,
            APP_DATABASE_TIMEOUT_MILLISECONDS_WORKER,
            metadata: ['scope' => 'worker.' . $message->getQueue()],
        ), ['databaseFactory', 'project', 'dbForPlatform', 'message']);

    $container->set('getProjectDB', function (DatabaseFactory $databaseFactory, Database $dbForPlatform, Message $message) {
        return function (Document $project) use ($databaseFactory, $dbForPlatform, $message): Database {
            if ($project->getId() === 'console') {
                return $dbForPlatform;
            }

            // An empty project is one deleted after the job was queued, never the platform.
            if ($project->isEmpty()) {
                throw new \Exception('Project not found');
            }

            return $databaseFactory->project(
                $project,
                APP_DATABASE_TIMEOUT_MILLISECONDS_WORKER,
                metadata: ['scope' => 'worker.' . $message->getQueue()],
            );
        };
    }, ['databaseFactory', 'dbForPlatform', 'message']);

    $container->set('getDatabasesDB', function (DatabaseFactory $databaseFactory, Document $messageProject, Message $message) {
        return function (Document $database, ?Document $project = null) use ($databaseFactory, $messageProject, $message): Database {
            $project ??= $messageProject;

            // Backwards-compatibility: older or seeded legacy databases may not have a DSN stored
            // in the "database" attribute. In that case, fall back to the project's database DSN.
            $databaseConfig = $database->getAttribute('database', '') === ''
                ? new Document(\array_merge($database->getArrayCopy(), ['database' => $project->getAttribute('database', '')]))
                : $database;

            return $databaseFactory->tenant(
                $databaseConfig,
                $project,
                APP_DATABASE_TIMEOUT_MILLISECONDS_WORKER,
                metadata: ['scope' => 'worker.' . $message->getQueue()],
            );
        };
    }, ['databaseFactory', 'project', 'message']);

    $container->set('abuseRetention', function () {
        return \time() - (int) System::getEnv('_APP_MAINTENANCE_RETENTION_ABUSE', 86400); // 1 day
    }, []);

    $container->set('auditRetention', function (Document $project) {
        if ($project->getId() === 'console') {
            return DateTime::addSeconds(new \DateTime(), -1 * (int) System::getEnv('_APP_MAINTENANCE_RETENTION_AUDIT_CONSOLE', 15778800)); // 6 months
        }

        return DateTime::addSeconds(new \DateTime(), -1 * (int) System::getEnv('_APP_MAINTENANCE_RETENTION_AUDIT', 1209600)); // 14 days
    }, ['project']);

    $container->set('executionRetention', function () {
        return DateTime::addSeconds(new \DateTime(), -1 * (int) System::getEnv('_APP_MAINTENANCE_RETENTION_EXECUTION', 1209600)); // 14 days
    }, []);

    $container->set('queueForEvents', function (Publisher $publisher) {
        return new Event($publisher);
    }, ['publisher']);

    $container->set('queueForWebhooks', function (Publisher $publisher) {
        return new Webhook($publisher);
    }, ['publisher']);

    $container->set('publisherForNotifications', fn (Publisher $publisher) => new NotificationPublisher(
        $publisher,
        new Queue(System::getEnv('_APP_NOTIFICATIONS_QUEUE_NAME', Event::NOTIFICATIONS_QUEUE_NAME))
    ), ['publisher']);

    $container->set('publisherForFunctions', fn (Publisher $publisher) => new FunctionPublisher(
        $publisher,
        new Queue(System::getEnv('_APP_FUNCTIONS_QUEUE_NAME', Event::FUNCTIONS_QUEUE_NAME), 'utopia-queue', Event::FUNCTIONS_QUEUE_TTL)
    ), ['publisher']);

    $container->set('queueForRealtime', function () {
        return new Realtime();
    }, []);

    $container->set('deviceForSites', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_SITES . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForMigrations', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_IMPORTS . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForFunctions', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_FUNCTIONS . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForFiles', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForPlatformFiles', function (Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_UPLOADS . '/app-console'));
    }, ['telemetry']);

    $container->set('deviceForBuilds', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_BUILDS . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForCache', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_CACHE . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForVideos', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_VIDEOS . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    $container->set('deviceForDistribution', function (Document $project, Telemetry $telemetry) {
        return new TelemetryDevice($telemetry, getDevice(APP_STORAGE_DISTRIBUTION . '/app-' . $project->getId()));
    }, ['project', 'telemetry']);

    // Only the Builds worker uses this, handing template-into-repo pushes to
    // the jobs-service.
    $container->set('deployments', function (Jobs $jobs, Database $dbForProject, Document $project, array $platform, BuildPublisher $publisherForBuilds) {
        return new Deployments($jobs, $dbForProject, $project, $platform, $publisherForBuilds);
    }, ['jobs', 'dbForProject', 'project', 'platform', 'publisherForBuilds']);

    $container->set('distributionBuilds', function (Jobs $jobsForDistribution, Jobs $jobsForDistributionSigning, Database $dbForProject, Database $dbForPlatform, Document $project, array $platform, DistributionBuildPublisher $publisherForDistributionBuilds, Cache $cache) {
        return new Builds($jobsForDistribution, $jobsForDistributionSigning, $dbForProject, $dbForPlatform, $project, $platform, $publisherForDistributionBuilds, $cache);
    }, ['jobsForDistribution', 'jobsForDistributionSigning', 'dbForProject', 'dbForPlatform', 'project', 'platform', 'publisherForDistributionBuilds', 'cache']);

    $container->set('distributionStores', fn () => new Stores(
        System::getEnv('_APP_DISTRIBUTION_APPLE_ENDPOINT', ''),
        System::getEnv('_APP_DISTRIBUTION_GOOGLE_ENDPOINT', ''),
        Http::isProduction(),
    ), []);

    $container->set('getAudit', function (Database $dbForPlatform, callable $getProjectDB) {
        return function (Document $project) use ($dbForPlatform, $getProjectDB) {
            if ($project->isEmpty() || $project->getId() === 'console') {
                $adapter = new AdapterDatabase($dbForPlatform);

                return new UtopiaAudit($adapter);
            }

            $dbForProject = $getProjectDB($project);
            $adapter = new AdapterDatabase($dbForProject);

            return new UtopiaAudit($adapter);
        };
    }, ['dbForPlatform', 'getProjectDB']);

    $container->set('executionsRetentionCount', function (Document $project, array $plan) {
        if ($project->getId() === 'console' || empty($plan)) {
            return 0;
        }

        return (int) ($plan['executionsRetentionCount'] ?? 100);
    }, ['project', 'plan']);

    $container->set('deploymentRetention', fn (): Retention => new Retention(), []);
};
