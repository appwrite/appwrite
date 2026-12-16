<?php

namespace Appwrite\Platform\Modules\Functions\Workers;

use Appwrite\Bus\Events\RuleUpdated;
use Appwrite\Deployment\BuildRedactor;
use Appwrite\Deployment\Deployments;
use Appwrite\Deployment\Detection;
use Appwrite\Deployment\GitAction;
use Appwrite\Deployment\Output;
use Appwrite\Deployment\Overrides;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Func as FunctionMessage;
use Appwrite\Event\Message\Jobs as JobsMessage;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Jobs as JobsPublisher;
use Appwrite\Event\Publisher\Screenshot as ScreenshotPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Webhook;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Base;
use Appwrite\Usage\Build as BuildUsage;
use Appwrite\Usage\Context as UsageContext;
use Appwrite\Utopia\Response\Model\Deployment;
use Appwrite\Vcs\Factory as VcsFactory;
use Executor\Executor;
use OpenRuntimes\Orchestrator\Callback\JobArtifact;
use OpenRuntimes\Orchestrator\Callback\JobExit;
use OpenRuntimes\Orchestrator\Callback\JobLog;
use OpenRuntimes\Orchestrator\Enum\CallbackEvent;
use OpenRuntimes\Orchestrator\Enum\ErrorCode;
use Swoole\Coroutine\Channel;
use Utopia\Bus\Bus;
use Utopia\Cache\Cache;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Lock\Distributed;
use Utopia\Lock\Exception\Contention;
use Utopia\Platform\Action;
use Utopia\Psr7\Stream;
use Utopia\Queue\Message;
use Utopia\Queue\PermanentFailure;
use Utopia\Span\Span;
use Utopia\Storage\Device;
use Utopia\Storage\DeviceType;
use Utopia\System\System;

/**
 * Applies open-runtimes jobs-service callbacks to a deployment. The API
 * callback endpoint verifies + enqueues the CloudEvent; this worker owns the
 * deployment state transitions: log streaming and the ready/failed outcome.
 *
 * Callbacks arrive concurrently and out of order (one log line each), so
 * processing for a deployment is serialized under a per-deployment lock — that
 * keeps its buildLogs a clean, monotonic append while letting different
 * deployments build in parallel. Log callbacks waiting in one process for the
 * same deployment are appended together by whichever of them takes the lock,
 * so a burst of build output costs one write per process rather than one per
 * line batch. Callbacks are at-least-once, so events are
 * de-duplicated inside the lock. Logs and their dedupe marker are written before
 * the log transaction commits; state callbacks are marked after application.
 *
 * Handlers are protected extension points: downstream workers (e.g. cloud)
 * override finalize() and wrap parent:: for post-activation work.
 *
 * The ready transition can be deferred. Once a build has passed every check this
 * worker makes, onVerified() runs and deferred() is asked whether the deployment
 * may be called ready yet; a subclass with work of its own to finish first starts
 * it in the former and answers true from the latter until it is done. Both are
 * no-ops here, where a verified build has nothing left to wait for. Whatever the
 * subclass is waiting on reports back as its own callback on this queue, handled
 * in onCallback(), so the waiting happens between callbacks rather than inside one
 * and nothing holds the deployment lock while it is outstanding.
 */
class Jobs extends Action
{
    private const DEDUPE_TTL = 3600;

    /** How often a deployment's secret values are reread for log redaction, so a new one is picked up. */
    private const SECRETS_REFRESH = 30;

    /** How long secret values outlive the longest a deployment's build may run. */
    private const SECRETS_TTL = 3600;
    private const LOCK_TTL = 90;
    private const LOCK_TIMEOUT = 10.0;

    private const string INTERNAL_ERROR_MESSAGE = 'Internal server error. Please try again.';

    private const string ACTIVATION_SKIPPED_MESSAGE = 'Automatic activation skipped: the previous runtime could not be stopped. Activate this deployment manually.';

    private const string OVERRIDES_REMOVED_MESSAGE = 'Automatic activation skipped: the preview overrides were removed, but the previous runtime could not be stopped. Activate this deployment manually, or redeploy from the git branch to restore its preview variables.';

    private const array USER_ARTIFACT_ERRORS = [
        ErrorCode::ArchiveEmpty->value => 'The source archive is empty.',
        ErrorCode::ArchiveUnknownFormat->value => 'The source archive format is not recognized.',
        ErrorCode::ArchiveCorrupt->value => 'The source archive is corrupt or incomplete. Re-create it and try again.',
        ErrorCode::ArchivePathInvalid->value => 'The source archive contains a path or link that points outside the archive.',
        ErrorCode::ArchiveLayoutMismatch->value => 'No files found in the source archive at the configured root directory.',
        ErrorCode::CloneFailed->value => 'Failed to clone the repository. Check that the repository and branch exist and are accessible.',
    ];

    // Repository sources only: an uploaded source is downloaded from Appwrite.
    private const array USER_SOURCE_ERRORS = [
        'Download failed with status 401' => 'Access to the repository was denied. Check that it is still accessible to your Git installation.',
        'Download failed with status 403' => 'Access to the repository was denied. Check that it is still accessible to your Git installation.',
        'Download failed with status 404' => 'The repository, branch or commit could not be found. Check that it still exists.',
    ];

    /**
     * Log callbacks of this process not yet appended, keyed by deployment lock,
     * in arrival order. The action instance is shared by every coroutine of the
     * worker, so the one holding the lock appends the others' lines with its own.
     *
     * @var array<string, array<int, array{id: string, chunk: string}>>
     */
    private array $logs = [];

    private int $entries = 0;

    /**
     * One coroutine per deployment per process contends for the lock; the rest
     * wait here, usually to find their lines already appended.
     *
     * @var array<string, Channel>
     */
    private array $gates = [];

    /**
     * Leases of the deployment locks this process holds, keyed by lock. Only the
     * holder of a lock writes its entry, so coroutines never share one.
     *
     * @var array<string, Distributed>
     */
    private array $leases = [];

    protected Executor $executor;

    /**
     * The log redaction of each deployment's build, keyed by deployment lock.
     *
     * @var array<string, array{refreshed: float, expires: float, redactor: BuildRedactor}>
     */
    private array $secrets = [];

    protected static function userMessage(Document $deployment, JobArtifact $artifact): ?string
    {
        $code = $artifact->error?->code;
        if ($code === ErrorCode::DownloadHttpError && $deployment->getAttribute('type') === 'vcs') {
            return self::USER_SOURCE_ERRORS[$artifact->error->message] ?? null;
        }

        return self::USER_ARTIFACT_ERRORS[$code->value ?? ''] ?? null;
    }

    public static function getName(): string
    {
        return 'jobs';
    }

    public function __construct()
    {
        $this
            ->desc('Jobs worker')
            ->groups(['jobs'])
            ->inject('message')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('queueForRealtime')
            ->inject('queueForEvents')
            ->inject('queueForWebhooks')
            ->inject('publisherForFunctions')
            ->inject('publisherForJobs')
            ->inject('publisherForScreenshots')
            ->inject('publisherForUsage')
            ->inject('usage')
            ->inject('deviceForBuilds')
            ->inject('deviceForFunctions')
            ->inject('deviceForSites')
            ->inject('vcsFactory')
            ->inject('cache')
            ->inject('locks')
            ->inject('platform')
            ->inject('plan')
            ->inject('bus')
            ->inject('executor')
            ->callback($this->action(...));
    }

    public function action(
        Message $message,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        Realtime $queueForRealtime,
        Event $queueForEvents,
        Webhook $queueForWebhooks,
        FunctionPublisher $publisherForFunctions,
        JobsPublisher $publisherForJobs,
        ScreenshotPublisher $publisherForScreenshots,
        UsagePublisher $publisherForUsage,
        UsageContext $usage,
        Device $deviceForBuilds,
        Device $deviceForFunctions,
        Device $deviceForSites,
        VcsFactory $vcsFactory,
        Cache $cache,
        callable $locks,
        array $platform,
        array $plan,
        Bus $bus,
        Executor $executor,
    ): void {
        $this->executor = $executor;
        $event = JobsMessage::fromArray($message->getPayload());

        $deploymentId = $event->data['meta']['deploymentId'] ?? '';
        if ($deploymentId === '') {
            return;
        }

        // The project was deleted after the callback was queued, and its deployments with it.
        if ($project->isEmpty()) {
            Span::add('project.id', $event->project->getId());
            Span::add('deployment.id', $deploymentId);
            Span::add('skipped', 'deleted');
            return;
        }

        $callback = CallbackEvent::tryFrom($event->event);
        if ($callback === CallbackEvent::Log) {
            try {
                $this->log($event, $project, $dbForProject, $dbForPlatform, $queueForRealtime, $vcsFactory, $cache, $locks, $platform, $deploymentId);
            } catch (Contention) {
                $this->requeue($publisherForJobs, $event);
            }
            return;
        }

        $outputAvailable = null;
        if ($callback === CallbackEvent::Complete && $deviceForBuilds->getType() !== DeviceType::Local) {
            $deployment = $dbForProject->getDocument('deployments', $deploymentId);
            if (!$deployment->isEmpty()
                && !\in_array($deployment->getAttribute('status'), ['ready', 'failed', 'canceled'], true)) {
                // Do not hold the deployment lock while waiting: the output
                // and exit callbacks must be free to arrive in the meantime.
                $outputAvailable = Output::wait($deviceForBuilds, (string) $deployment->getAttribute('buildPath', ''));
            }
        }

        $failure = null;

        $apply = function () use ($event, $callback, $outputAvailable, $project, $dbForProject, $dbForPlatform, $queueForRealtime, $queueForEvents, $queueForWebhooks, $publisherForFunctions, $publisherForScreenshots, $publisherForUsage, $usage, $deviceForBuilds, $deviceForFunctions, $deviceForSites, $vcsFactory, $cache, $platform, $plan, $deploymentId, $bus, &$failure): void {
            if ($event->id !== '') {
                $key = 'jobs-event-' . $project->getSequence() . '-' . $event->id;
                if ($cache->load($key, self::DEDUPE_TTL) !== false) {
                    return; // already processed
                }
            }

            $deployment = $dbForProject->getDocument('deployments', $deploymentId);
            if ($deployment->isEmpty() || $deployment->getAttribute('status') === 'canceled') {
                return;
            }

            $statusBefore = $deployment->getAttribute('status');
            $durationBefore = $deployment->getAttribute('buildDuration');

            $artifact = $callback === CallbackEvent::Artifact ? JobArtifact::fromArray($event->data) : null;

            if ($outputAvailable === false && Deployments::isArtifact($deviceForBuilds, (string) $deployment->getAttribute('buildPath', ''))) {
                $outputAvailable = true;
            }

            $deployment = match ($callback) {
                CallbackEvent::Artifact => $this->onArtifact($dbForProject, $dbForPlatform, $project, $deployment, $artifact, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $deviceForFunctions, $deviceForSites, $vcsFactory, $cache, $platform, $plan, $bus),
                CallbackEvent::Exit => $this->onExit($dbForProject, $dbForPlatform, $project, $deployment, JobExit::fromArray($event->data), $event->time, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus),
                CallbackEvent::Complete => $this->onComplete($dbForProject, $dbForPlatform, $project, $deployment, $event->time, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $deviceForFunctions, $deviceForSites, $vcsFactory, $cache, $platform, $plan, $bus),
                default => $this->onCallback($event->event, $dbForProject, $dbForPlatform, $project, $deployment, $event->data, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus),
            };

            // Deleted while the callback ran: there is nothing left to finalize or announce.
            if ($deployment->isEmpty()) {
                Span::add('deployment.id', $deploymentId);
                Span::add('skipped', 'deleted');
                return;
            }

            if ($outputAvailable === false) {
                // onComplete may already have finalized via an output callback
                // received during the wait. finalize() preserves that outcome.
                $deployment = $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, 'Build output artifact delivery did not complete.', $publisherForScreenshots, $vcsFactory, $platform, $bus);
            }

            // Outcome and runtime arrive independently. Publish when the second
            // becomes known, once under the per-deployment callback lock.
            if (\in_array($deployment->getAttribute('status'), ['ready', 'failed'], true)
                && $deployment->getAttribute('buildDuration') !== null
                && (!\in_array($statusBefore, ['ready', 'failed'], true) || $durationBefore === null)) {
                $resource = $dbForProject->getDocument($deployment->getAttribute('resourceType', 'functions'), $deployment->getAttribute('resourceId'));
                if (!$resource->isEmpty()) {
                    BuildUsage::publish($usage, $resource, $deployment, $project, $publisherForUsage);
                }
            } elseif ($statusBefore === 'failed'
                && $deployment->getAttribute('status') === 'failed'
                && $durationBefore !== null
                && (int) $deployment->getAttribute('buildDuration') > (int) $durationBefore) {
                // A failed build was published at its exit; its complete adds the output upload.
                $resource = $dbForProject->getDocument($deployment->getAttribute('resourceType', 'functions'), $deployment->getAttribute('resourceId'));
                if (!$resource->isEmpty()) {
                    BuildUsage::publishExtension($usage, $resource, $deployment, $project, $publisherForUsage, (int) $deployment->getAttribute('buildDuration') - (int) $durationBefore);
                }
            }

            // Console realtime on every callback (log stream + status).
            $this->broadcast($queueForRealtime, $project, $deployment, $deploymentId);

            // On a real terminal outcome (not a concurrently-canceled build),
            // notify webhooks + event-triggered functions of the deployment
            // update (mirrors the executor Builds worker). The transition can
            // land on either the exit (failures) or the complete callback
            // (success), so key off the status change rather than the event.
            if ($statusBefore !== $deployment->getAttribute('status') && \in_array($deployment->getAttribute('status'), ['ready', 'failed'], true)) {
                $this->dispatchUpdate($queueForEvents, $queueForWebhooks, $publisherForFunctions, $project, $deployment);
            }

            // Artifacts after a failed build fail for want of output.
            if ($artifact?->status === 'failed'
                && $statusBefore !== 'failed'
                && !\in_array($artifact->artifactId, ['cache', 'manifest'], true)
                && static::userMessage($deployment, $artifact) === null) {
                Span::add('deployment.id', $deploymentId);
                Span::add('artifact.id', $artifact->artifactId);
                Span::add('artifact.type', $artifact->artifactType);
                Span::add('artifact.error.code', $artifact->error?->code->value);
                $failure = new PermanentFailure("Build artifact '{$artifact->artifactId}' failed: " . ($artifact->error->message ?? 'no error reported'), 500);
            }

            if ($event->id !== '' && $cache->save($key, true, ttl: self::DEDUPE_TTL) === false) {
                throw new \RuntimeException('Failed to record processed build callback.');
            }
        };

        if (! $this->guard($locks, Deployments::lock($project->getSequence(), $deploymentId), $apply)) {
            $this->requeue($publisherForJobs, $event);
            return;
        }

        if ($failure !== null) {
            throw $failure;
        }

        // Deleted mid-build: the deletes worker has already cleared the build
        // directory, so output written after it is removed here. Outside the
        // callback's dedupe, so a redelivery after a failed cleanup tries again.
        if ($dbForProject->getDocument('deployments', $deploymentId)->isEmpty()
            && !Deployments::deleteBuildDirectory($deviceForBuilds, $deploymentId)) {
            throw new \RuntimeException("Failed to delete the build directory of deleted deployment {$deploymentId}");
        }
    }

    /**
     * Apply a log callback together with every other one this process holds for
     * the deployment.
     *
     * A build streams its output as many small callbacks, and appending each under
     * the deployment lock on its own rewrites the whole buildLogs once per callback.
     * A burst of them then queues on the lock faster than it drains, and those
     * left waiting past LOCK_TIMEOUT fail with Contention. Instead, each callback
     * leaves its lines here and queues on a per-process gate, so only one
     * coroutine per process contends for the lock. The one that holds it appends
     * everything pending in one write; the rest pass the gate and find their lines
     * already applied, without touching the lock.
     *
     * A callback that gives up waiting takes its lines back, since it is
     * requeued. If a holder had already taken them, the event's dedupe
     * marker keeps the redelivery from appending them twice.
     */
    private function log(
        JobsMessage $event,
        Document $project,
        Database $dbForProject,
        Database $dbForPlatform,
        Realtime $queueForRealtime,
        VcsFactory $vcsFactory,
        Cache $cache,
        callable $locks,
        array $platform,
        string $deploymentId,
    ): void {
        $key = Deployments::lock($project->getSequence(), $deploymentId);
        $fingerprint = $event->data['meta']['secrets'] ?? '';
        $fingerprint = \is_string($fingerprint) ? $fingerprint : '';
        $entry = ++$this->entries;
        $this->logs[$key][$entry] = [
            'id' => $event->id,
            'chunk' => \implode("\n", JobLog::fromArray($event->data)->lines),
        ];

        $gate = $this->gates[$key] ??= new Channel(1);

        try {
            // The coroutine ahead may wait LOCK_TIMEOUT for the lock and then hold
            // it for the write; its batch most likely carries these lines too.
            if ($gate->push(true, self::LOCK_TIMEOUT + self::LOCK_TTL) === false) {
                throw new Contention("Timed out waiting for earlier log callbacks: {$key}");
            }

            try {
                if (!$this->pending($key, $entry)) {
                    return; // appended along with another callback's lines
                }

                $locks($key, self::LOCK_TTL, function () use ($key, $project, $dbForProject, $dbForPlatform, $queueForRealtime, $vcsFactory, $cache, $platform, $deploymentId, $fingerprint): void {
                    $pending = $this->logs[$key] ?? [];

                    $chunks = [];
                    $events = [];
                    foreach ($pending as $log) {
                        if ($log['id'] !== '') {
                            if (isset($events[$log['id']]) || $cache->load('jobs-event-' . $project->getSequence() . '-' . $log['id'], self::DEDUPE_TTL) !== false) {
                                continue; // already processed
                            }
                            $events[$log['id']] = true;
                        }
                        if ($log['chunk'] !== '') {
                            $chunks[] = $log['chunk'];
                        }
                    }

                    if ($chunks !== [] || $events !== []) {
                        $deployment = $dbForProject->getDocument('deployments', $deploymentId);
                        if (!$deployment->isEmpty() && $deployment->getAttribute('status') !== 'canceled') {
                            // Mask secrets before anything is stored or broadcast
                            $chunk = $chunks === [] ? '' : $this->redact($key, \implode("\n", $chunks), $dbForProject, $dbForPlatform, $project, $deployment, $fingerprint);
                            $deployment = $this->onLog($dbForProject, $dbForPlatform, $project, $deployment, $chunk, \array_keys($events), $vcsFactory, $platform, $cache);
                            $this->broadcast($queueForRealtime, $project, $deployment, $deploymentId);
                        }
                    }

                    foreach (\array_keys($pending) as $applied) {
                        unset($this->logs[$key][$applied]);
                    }
                }, self::LOCK_TIMEOUT);
            } finally {
                $gate->pop();
            }
        } finally {
            unset($this->logs[$key][$entry]);
            if (empty($this->logs[$key])) {
                unset($this->logs[$key]);
            }
            if ($gate->isEmpty() && $gate->stats()['producer_num'] === 0 && ($this->gates[$key] ?? null) === $gate) {
                unset($this->gates[$key]);
            }
        }
    }

    /**
     * Whether the callback ran under the deployment lock. False when it must be
     * requeued because the lock could not be taken or its lease could not be
     * kept, so no outcome was committed. The lock's Redis client throws rather
     * than reporting contention, and a release that fails afterwards (masking
     * the contention, or after the outcome committed) leaves a lease that
     * lapses on its own.
     */
    private function guard(callable $locks, string $name, callable $apply): bool
    {
        $held = false;
        $applied = null;

        try {
            $locks($name, self::LOCK_TTL, function (?Distributed $lease = null) use ($name, $apply, &$held, &$applied): void {
                $held = true;
                $applied = $this->hold($name, $lease, $apply);
            }, self::LOCK_TIMEOUT);
        } catch (\Throwable $error) {
            if ($held && $applied === null) {
                throw $error;
            }

            Span::add('lock.failure', $error->getMessage());
        }

        return $held && $applied === true;
    }

    /**
     * Run a callback under the deployment lock with its lease reachable from
     * finalize(), which renews it around the executor calls of activation.
     * Returns false when the lease could not be kept, so nothing committed.
     */
    private function hold(string $name, ?Distributed $lease, callable $apply): bool
    {
        if ($lease !== null) {
            $this->leases[$name] = $lease;
        }

        try {
            $apply();
        } catch (Contention $error) {
            Span::add('lock.contended', $error->getMessage());

            return false;
        } finally {
            if ($lease !== null) {
                $this->forget($name, $lease);
            }
        }

        return true;
    }

    /**
     * A lapsed lease can be taken over by another coroutine of this process,
     * whose entry must survive this one finishing.
     */
    private function forget(string $name, Distributed $lease): void
    {
        if (($this->leases[$name] ?? null) === $lease) {
            unset($this->leases[$name]);
        }
    }

    /**
     * The chunk with every secret of the build masked (see BuildRedactor). A
     * build streams many log batches, so its function or site is reread once
     * per SECRETS_REFRESH rather than per batch. The redactor is kept for the
     * build timeout plus SECRETS_TTL from first use, so it outlives any build,
     * however quiet.
     */
    private function redact(string $key, string $chunk, Database $dbForProject, Database $dbForPlatform, Document $project, Document $deployment, string $fingerprint): string
    {
        $now = \microtime(true);
        foreach ($this->secrets as $cached => $entry) {
            if ($entry['expires'] <= $now) {
                unset($this->secrets[$cached]);
            }
        }

        $entry = $this->secrets[$key] ?? ['refreshed' => 0.0, 'expires' => $now + $this->buildTimeout($dbForPlatform, $project) + self::SECRETS_TTL, 'redactor' => new BuildRedactor($fingerprint)];
        if ($entry['refreshed'] + self::SECRETS_REFRESH <= $now) {
            $entry['redactor']->observe($dbForProject->getDocument($deployment->getAttribute('resourceType', 'functions'), $deployment->getAttribute('resourceId', '')), $deployment);
            $entry['refreshed'] = $now;
        }
        $this->secrets[$key] = $entry;

        return $entry['redactor']->redact($chunk);
    }

    /**
     * Put a callback that lost the race for the deployment lock back on the
     * queue. Throwing would reject it, and a rejection on the Redis broker is
     * final: nothing retries it, and the jobs-service does not resend because
     * the ingest endpoint already answered. Contention is raised before the
     * callback runs, or when its lease lapses before the outcome is committed,
     * so no outcome has been applied; the dedupe marker covers the rest.
     */
    private function requeue(JobsPublisher $publisherForJobs, JobsMessage $event): void
    {
        if ($publisherForJobs->enqueue($event) === false) {
            throw new \RuntimeException('Failed to requeue contended build callback.');
        }
    }

    /**
     * Whether a log callback's lines still wait to be appended. Another coroutine
     * holding the lock removes them once it has, while this one waits at the gate.
     */
    private function pending(string $key, int $entry): bool
    {
        return isset($this->logs[$key][$entry]);
    }

    /**
     * Console realtime for the deployment: its log stream and status.
     */
    private function broadcast(Realtime $queueForRealtime, Document $project, Document $deployment, string $deploymentId): void
    {
        $queueForRealtime
            ->setSubscribers(['console'])
            ->setProject($project)
            ->setEvent(self::event($deployment))
            ->setParam(self::resourceParam($deployment), $deployment->getAttribute('resourceId'))
            ->setParam('deploymentId', $deploymentId)
            ->setPayload($deployment->getArrayCopy())
            ->trigger();
    }

    /**
     * Append the lines of one or more log callbacks, already joined, and mark
     * each of their events processed in the same transaction.
     *
     * @param list<string> $events ids of the callbacks the chunk holds
     */
    protected function onLog(Database $dbForProject, Database $dbForPlatform, Document $project, Document $deployment, string $chunk, array $events, VcsFactory $vcsFactory, array $platform, Cache $cache): Document
    {
        $update = [];
        if ($chunk !== '') {
            $update['buildLogs'] = $this->truncate($deployment->getAttribute('buildLogs', '') . $chunk . "\n");
            // The first output starts the build; template deployments can be processing.
            if (\in_array($deployment->getAttribute('status'), ['waiting', 'processing'], true)) {
                $update['status'] = 'building';
                // Deployments stamps the submit, which billing counts from.
                if (empty($deployment->getAttribute('buildStartedAt'))) {
                    $update['buildStartedAt'] = DateTime::now();
                }
            }
        }

        $marked = [];
        try {
            $deployment = $dbForProject->withTransaction(function () use ($dbForProject, $project, $deployment, $update, $cache, $events, &$marked): Document {
                $marked = [];
                if ($update !== []) {
                    $dbForProject->updateDocuments('deployments', new Document($update), [
                        Query::equal('$id', [$deployment->getId()]),
                        Query::notEqual('status', 'canceled'),
                    ]);
                    $deployment = $dbForProject->getDocument('deployments', $deployment->getId());
                }
                // A refused marker rolls back the append. Realtime runs after commit.
                foreach ($events as $id) {
                    $marker = 'jobs-event-' . $project->getSequence() . '-' . $id;
                    if ($cache->save($marker, true, ttl: self::DEDUPE_TTL) === false) {
                        throw new \RuntimeException('Failed to record build log callback.');
                    }
                    $marked[] = $marker;
                }
                return $deployment;
            });
        } catch (\Throwable $error) {
            // The markers are outside the transaction. Take back the ones this
            // batch wrote, or the rolled-back lines would be skipped on redelivery.
            foreach ($marked as $marker) {
                $cache->purge($marker);
            }
            throw $error;
        }

        if (($update['status'] ?? '') === 'building' && $deployment->getAttribute('status') === 'building') {
            GitAction::report('processing', $deployment, $project, $dbForProject, $dbForPlatform, $vcsFactory, $platform);
        }

        return $deployment;
    }

    /**
     * A callback this worker does not handle.
     *
     * Everything the jobs-service sends is matched above. A subclass that puts
     * its own events on this queue handles them here, with the deployment already
     * read and the lock already held, and returns the deployment as it left it —
     * which is why the outcome of one is published like any other callback's.
     *
     * Returns the deployment untouched here: an unrecognised callback is not an
     * error, it belongs to something this class does not know about.
     *
     * @param array<string, mixed> $data
     */
    protected function onCallback(
        string $event,
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        array $data,
        UsageContext $usage,
        UsagePublisher $publisherForUsage,
        ScreenshotPublisher $publisherForScreenshots,
        Device $deviceForBuilds,
        VcsFactory $vcsFactory,
        Cache $cache,
        array $platform,
        array $plan,
        Bus $bus,
    ): Document {
        return $deployment;
    }

    /**
     * The build has passed every check and the deployment could be called ready.
     *
     * A no-op here. A subclass with work that must finish before that happens
     * starts it here and defers the transition through deferred(). Called on
     * every attempt at the transition, not only the first, so an override must be
     * idempotent.
     */
    protected function onVerified(Database $dbForProject, Document $project, Document $deployment, Cache $cache): void
    {
    }

    /**
     * Whether the ready transition has to wait for something.
     *
     * Never here: a verified build has nothing left outstanding. A subclass
     * answers true while its own work is unfinished, so that 'ready' is not
     * published before the deployment can actually be served, and false once it
     * is done or has given up waiting.
     */
    protected function deferred(Document $deployment, Cache $cache): bool
    {
        return false;
    }

    /**
     * Record a reported artifact: 'sourceSize' (remote-source builds) becomes
     * the deployment's sourceSize, and a delivered 'sourceUpload' its
     * sourcePath; 'manifest' (site builds) is the output file
     * listing for adapter detection; and 'output' confirms remote delivery.
     * Manifest processing is persisted on the deployment.
     */
    protected function onArtifact(
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        JobArtifact $artifact,
        UsageContext $usage,
        UsagePublisher $publisherForUsage,
        ScreenshotPublisher $publisherForScreenshots,
        Device $deviceForBuilds,
        Device $deviceForFunctions,
        Device $deviceForSites,
        VcsFactory $vcsFactory,
        Cache $cache,
        array $platform,
        array $plan,
        Bus $bus,
    ): Document {
        $failed = $artifact->status === 'failed';
        $message = static::userMessage($deployment, $artifact) ?? self::INTERNAL_ERROR_MESSAGE;
        if ($artifact->artifactId === 'manifest') {
            // A failed manifest degrades to an empty listing (detection
            // skipped), never a failed build.
            $manifest = $artifact->status === 'success' ? $artifact->content : null;
            $files = \is_array($manifest) ? (array) ($manifest['files'] ?? []) : [];
            if (!\in_array($deployment->getAttribute('status'), ['ready', 'failed'], true)
                && empty($deployment->getAttribute('adapter'))) {
                [$deployment, $mismatch] = $this->detect($dbForProject, $deployment, \array_values($files));
                if ($mismatch !== null) {
                    return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, $mismatch, $publisherForScreenshots, $vcsFactory, $platform, $bus);
                }
            }

            return $this->ready($dbForProject, $dbForPlatform, $project, $deployment, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus);
        }

        // On a remote builds device the sidecar delivers the artifact. Its
        // callback retries readiness; storage itself proves delivery, even
        // when the queue delivers complete before this callback.
        if ($artifact->artifactId === 'output') {
            if (\in_array($deployment->getAttribute('status'), ['ready', 'failed'], true)) {
                return $deployment;
            }
            if ($failed) {
                // Fail immediately even if exit delivery is lost. Leave duration
                // unknown until exit arrives, rather than billing callback wait.
                return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, $message, $publisherForScreenshots, $vcsFactory, $platform, $bus);
            }

            if ($artifact->status !== 'success') {
                return $deployment;
            }

            return $this->ready($dbForProject, $dbForPlatform, $project, $deployment, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus);
        }

        // Any other artifact failing dooms the build — the orchestrator aborts
        // the job on a pre-job failure, and a lost output has nothing to serve
        // — so fail it now rather than waiting for the bare exit code. The build cache
        // upload is the one best-effort artifact: losing it costs the next
        // build time, not this one.
        if ($failed && $artifact->artifactId !== 'cache') {
            return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, $message, $publisherForScreenshots, $vcsFactory, $platform, $bus);
        }

        if ($artifact->artifactId === 'sourceUpload' && $artifact->status === 'success') {
            return $dbForProject->updateDocument('deployments', $deployment->getId(), new Document([
                'sourcePath' => Deployments::sourcePath($project->getId(), $deployment->getAttribute('resourceType', 'functions'), $deployment->getId()),
            ]));
        }

        if ($artifact->artifactId !== 'sourceSize' || $artifact->status !== 'success') {
            return $deployment;
        }

        // A stat artifact reports the file's byte size as its 'content'.
        $size = (int) $artifact->content;
        if ($size <= 0) {
            return $deployment;
        }

        $deployment = $dbForProject->updateDocument('deployments', $deployment->getId(), new Document([
            'sourceSize' => $size,
            'totalSize' => $size + (int) $deployment->getAttribute('buildSize', 0),
        ]));

        if (!empty($deployment->getAttribute('buildEndedAt'))) {
            $deployment = $this->keepStagedSource($dbForProject, $project, $deployment, $deviceForBuilds, $deviceForFunctions, $deviceForSites);
        }

        return $deployment;
    }

    /**
     * Failures short-circuit here — no output is needed to fail. A success
     * needs every terminal callback: exit carries the code, complete confirms
     * artifact processing, remote builds need successful output delivery, and
     * site builds also need manifest processing. Each persists its result and retries the join
     * via ready(), so whichever lands last finalizes.
     */
    protected function onExit(
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        JobExit $exit,
        string $time,
        UsageContext $usage,
        UsagePublisher $publisherForUsage,
        ScreenshotPublisher $publisherForScreenshots,
        Device $deviceForBuilds,
        VcsFactory $vcsFactory,
        Cache $cache,
        array $platform,
        array $plan,
        Bus $bus,
    ): Document {
        if ($deployment->getAttribute('status') === 'ready'
            || ($deployment->getAttribute('status') === 'failed' && $deployment->getAttribute('buildDuration') !== null)) {
            return $deployment;
        }

        // Timed by when the jobs-service emitted the exit, so a late delivery is not billed.
        try {
            $emittedAt = new \DateTime($time ?: 'now');
        } catch (\Exception) {
            $emittedAt = new \DateTime();
        }
        // A complete that arrived first ended the build while it still ran. A failed
        // artifact stamps an end too, but its build is failed with duration pending.
        $completed = !empty($deployment->getAttribute('buildEndedAt')) && $deployment->getAttribute('status') !== 'failed';
        $endedAt = $completed ? $deployment->getAttribute('buildEndedAt') : DateTime::format(\min($emittedAt, new \DateTime()));

        // Seal a failed outcome before recording duration: readiness uses duration
        // as evidence of exit, including when a failed callback is retried.
        if ($exit->error !== null) {
            // The build command's own exit stays an exit code; anything else
            // (out of memory, failed before it could start) is explained.
            $message = $exit->error->code === ErrorCode::JobExitNonzero
                ? "Build failed with exit code {$exit->exitCode}."
                : $exit->error->message;

            $deployment = $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, $message, $publisherForScreenshots, $vcsFactory, $platform, $bus);
        }

        // Artifact failures can seal the outcome first; their later exit fills
        // duration without repeating finalization. Billed from submit, so setup
        // and source download count; the measured container time is the floor.
        // A failed build is billed here, so a complete that never comes cannot
        // leave it unbilled; its complete adds the output upload.
        $measured = $exit->durationSeconds;
        $measured = $measured !== null && \is_finite($measured) && $measured >= 0 ? (int) \ceil($measured) : 0;
        // A job the cluster failed (never scheduled before its deadline, its
        // source never staged, its node lost) ran nothing to completion, and
        // the cause is ours or the source's, not the build's: bill only what its
        // container measured, which is nothing. Timing it from submit would bill
        // a pod left pending through a capacity shortage for the whole timeout.
        $billed = $exit->error?->code === ErrorCode::JobFailed
            ? $measured
            : \max($measured, $this->duration($deployment, $this->buildTimeout($dbForPlatform, $project), $endedAt));
        $dbForProject->updateDocuments('deployments', new Document([
            'buildDuration' => $billed,
        ]), [
            Query::equal('$id', [$deployment->getId()]),
            Query::isNull('buildDuration'),
            Query::notEqual('status', 'canceled'),
            Query::notEqual('status', 'ready'),
        ]);
        $deployment = $dbForProject->getDocument('deployments', $deployment->getId());
        if (\in_array($deployment->getAttribute('status'), ['canceled', 'ready', 'failed'], true)) {
            return $deployment;
        }

        return $this->ready($dbForProject, $dbForPlatform, $project, $deployment, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus);
    }

    /**
     * The artifact-processing half of the success join — see onExit. It is
     * emitted after post-job artifacts run, but can be dequeued before their
     * callbacks, so readiness also verifies the stored output.
     */
    protected function onComplete(
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        string $time,
        UsageContext $usage,
        UsagePublisher $publisherForUsage,
        ScreenshotPublisher $publisherForScreenshots,
        Device $deviceForBuilds,
        Device $deviceForFunctions,
        Device $deviceForSites,
        VcsFactory $vcsFactory,
        Cache $cache,
        array $platform,
        array $plan,
        Bus $bus,
    ): Document {
        // finalize() stamped a failed build's end when it failed; its upload ends here.
        $failed = $deployment->getAttribute('status') === 'failed';
        if (empty($deployment->getAttribute('buildEndedAt')) || $failed) {
            // Timed by when the jobs-service emitted the complete, so a late delivery is not billed.
            try {
                $emittedAt = new \DateTime($time ?: 'now');
            } catch (\Exception) {
                $emittedAt = new \DateTime();
            }
            $endedAt = DateTime::format(\min($emittedAt, new \DateTime()));
            $dbForProject->updateDocuments('deployments', new Document([
                'buildEndedAt' => $endedAt,
            ]), [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);

            if ($failed) {
                // An exit may already have billed it; action() bills the difference.
                $dbForProject->updateDocuments('deployments', new Document([
                    'buildDuration' => \max(
                        (int) $deployment->getAttribute('buildDuration', 0),
                        $this->duration($deployment, $this->buildTimeout($dbForPlatform, $project), $endedAt),
                    ),
                ]), [
                    Query::equal('$id', [$deployment->getId()]),
                    Query::equal('status', ['failed']),
                ]);
            } elseif ($deployment->getAttribute('buildDuration') !== null) {
                // Exit came first and billed up to itself; extend it over the output upload.
                $dbForProject->updateDocuments('deployments', new Document([
                    'buildDuration' => \max(
                        (int) $deployment->getAttribute('buildDuration'),
                        $this->duration($deployment, $this->buildTimeout($dbForPlatform, $project), $endedAt),
                    ),
                ]), [
                    Query::equal('$id', [$deployment->getId()]),
                    Query::notEqual('status', 'canceled'),
                    Query::notEqual('status', 'ready'),
                    Query::notEqual('status', 'failed'),
                ]);
            }

            $deployment = $dbForProject->getDocument('deployments', $deployment->getId());
        }

        $deployment = $this->keepStagedSource($dbForProject, $project, $deployment, $deviceForBuilds, $deviceForFunctions, $deviceForSites);

        return $this->ready($dbForProject, $dbForPlatform, $project, $deployment, $usage, $publisherForUsage, $publisherForScreenshots, $deviceForBuilds, $vcsFactory, $cache, $platform, $plan, $bus);
    }

    /**
     * On the local device a remote-source build leaves its source on the
     * builds volume (see Deployments::payload()). It moves beside manual
     * uploads' once the build has completed and the sidecar's sourceSize is
     * recorded, whichever callback lands second. The build's own code can
     * write that volume too, so only the file the sidecar measured is kept.
     * Losing it costs the download, never the build.
     */
    private function keepStagedSource(Database $dbForProject, Document $project, Document $deployment, Device $deviceForBuilds, Device $deviceForFunctions, Device $deviceForSites): Document
    {
        $staged = Deployments::stagedSourcePath($deviceForBuilds, $deployment->getId());
        $size = (int) $deployment->getAttribute('sourceSize', 0);
        if ($deviceForBuilds->getType() !== DeviceType::Local || $size <= 0 || !(\is_link($staged) || $deviceForBuilds->exists($staged))) {
            return $deployment;
        }

        $file = false;
        try {
            $stat = \lstat($staged);
            $opened = false;
            if ($deployment->getAttribute('sourcePath', '') === ''
                && $stat !== false
                && ($stat['mode'] & 0o170000) === 0o100000
                && $stat['size'] === $size
                && \realpath($staged) === $staged
                && ($file = \fopen($staged, 'rb')) !== false
            ) {
                $opened = \fstat($file);
            }

            if ($file !== false && $opened !== false && $opened['ino'] === $stat['ino'] && $opened['dev'] === $stat['dev']) {
                $resourceType = $deployment->getAttribute('resourceType', 'functions');
                $sourcePath = Deployments::sourcePath($project->getId(), $resourceType, $deployment->getId());
                ($resourceType === 'sites' ? $deviceForSites : $deviceForFunctions)->write($sourcePath, Stream::fromResource($file), 'application/gzip');
                $deployment = $dbForProject->updateDocument('deployments', $deployment->getId(), new Document([
                    'sourcePath' => $sourcePath,
                ]));
            } else {
                Span::add('source.error', 'Staged source refused');
            }
        } catch (\Throwable $error) {
            Span::add('source.error', $error->getMessage());
        } finally {
            if ($file !== false) {
                \fclose($file);
            }
            // Unlinking follows symlinked parent directories, which the build
            // could plant, so clean up only inside the builds tree.
            if (\realpath(\dirname($staged)) === \dirname($staged)) {
                $deviceForBuilds->delete($staged);
            }
        }

        return $deployment;
    }

    /**
     * Attempt the success join against persisted callback state and stored output.
     * Once joined: size limit, then ready.
     */
    protected function ready(
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        UsageContext $usage,
        UsagePublisher $publisherForUsage,
        ScreenshotPublisher $publisherForScreenshots,
        Device $deviceForBuilds,
        VcsFactory $vcsFactory,
        Cache $cache,
        array $platform,
        array $plan,
        Bus $bus,
    ): Document {
        if (\in_array($deployment->getAttribute('status'), ['ready', 'failed', 'canceled'], true)) {
            return $deployment; // already finalized
        }

        $isSite = $deployment->getAttribute('resourceType') === 'sites';
        if ($deployment->getAttribute('buildDuration') === null
            || empty($deployment->getAttribute('buildEndedAt'))
            || ($isSite && empty($deployment->getAttribute('adapter')))) {
            return $deployment;
        }

        $path = (string) $deployment->getAttribute('buildPath', '');
        if (! Deployments::isArtifact($deviceForBuilds, $path)) {
            return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, 'Build produced no output artifact.', $publisherForScreenshots, $vcsFactory, $platform, $bus);
        }

        $size = $deviceForBuilds->getFileSize($path);

        $limit = isset($plan['buildSize'])
            ? (int) $plan['buildSize'] * 1000 * 1000
            : (int) System::getEnv('_APP_COMPUTE_BUILD_SIZE_LIMIT', '2000000000');
        if ($limit !== 0 && $size > $limit) {
            $deviceForBuilds->delete($path);

            return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, false, 'Build size should be less than ' . \number_format($limit / (1000 * 1000), 2) . ' MBs.', $publisherForScreenshots, $vcsFactory, $platform, $bus);
        }

        // Every check this worker makes has passed, so the deployment is publishable
        // as far as it is concerned. Idempotent: each retry of the join arrives here.
        $this->onVerified($dbForProject, $project, $deployment, $cache);

        // Something else is not finished. Whatever it is reports back as its own
        // callback, which re-enters through onCallback() and retries this.
        if ($this->deferred($deployment, $cache)) {
            return $deployment;
        }

        return $this->finalize($dbForProject, $dbForPlatform, $project, $deployment, true, '', $publisherForScreenshots, $vcsFactory, $platform, $bus, $size);
    }

    /**
     * Adapter detection over the site's build-manifest file listing: a first
     * manifest persists adapter + fallbackFile on the deployment; success pins the site;
     * a site pinned to 'ssr' that built static returns the failure message.
     *
     * @return array{Document, ?string}
     */
    protected function detect(Database $dbForProject, Document $deployment, array $files): array
    {
        $site = $dbForProject->getDocument('sites', $deployment->getAttribute('resourceId'));
        // Empty/failed manifests retain the configured rendering mode, or the static default.
        $update = ['adapter' => $site->getAttribute('adapter') ?: 'static'];
        if (!empty($files) && !$site->isEmpty()) {
            $detection = Detection::rendering($site->getAttribute('framework', ''), $files);
            $adapter = $site->getAttribute('adapter', '');
            $update['adapter'] = $detection->getName();
            if (empty($adapter)) {
                $fallbackFile = (string) $site->getAttribute('fallbackFile', '');
                $update['fallbackFile'] = $fallbackFile !== '' ? $fallbackFile : ($detection->getFallbackFile() ?? '');
            }
            if ($adapter === 'ssr' && $detection->getName() === 'static') {
                return [$deployment, 'Adapter mismatch. Detected: ' . $detection->getName() . ' does not match with the set adapter: ' . $adapter];
            }
        }

        $dbForProject->updateDocuments('deployments', new Document($update), [
            Query::equal('$id', [$deployment->getId()]),
            Query::notEqual('status', 'canceled'),
        ]);

        return [$dbForProject->getDocument('deployments', $deployment->getId()), null];
    }

    /**
     * Apply a terminal outcome (ready or failed) to the deployment. Owns
     * activation and the latestDeployment pointer, mirroring the executor
     * Builds worker.
     */
    protected function finalize(
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Document $deployment,
        bool $success,
        string $message,
        ScreenshotPublisher $publisherForScreenshots,
        VcsFactory $vcsFactory,
        array $platform,
        Bus $bus,
        int $buildSize = 0,
    ): Document {
        // A build finalizes once. A failed artifact fails it with the
        // artifact's own message, and the exit that follows must not overwrite
        // that with a bare exit code. Late logs and metadata still land: only
        // the outcome is sealed. Sound under the per-deployment lock, which
        // serializes callbacks and re-reads the document for each.
        if (\in_array($deployment->getAttribute('status'), ['ready', 'failed'], true)) {
            return $deployment;
        }

        $collection = $deployment->getAttribute('resourceType', 'functions');
        $resource = $dbForProject->getDocument($collection, $deployment->getAttribute('resourceId'));
        $activate = $success && $deployment->getAttribute('activate') === true && ! $resource->isEmpty();
        $skipped = $activate ? $this->promote($dbForProject, $project, $deployment) : null;
        $activate = $activate && $skipped === null;

        $applied = 0;
        $deployment = $dbForProject->withTransaction(function () use ($dbForProject, $dbForPlatform, $project, $resource, $deployment, $bus, $success, $message, $collection, $buildSize, $activate, $skipped, &$applied): Document {
            $applied = 0;
            $deployment = $dbForProject->getDocument('deployments', $deployment->getId(), forUpdate: true);
            if ($deployment->isEmpty() || \in_array($deployment->getAttribute('status'), ['ready', 'failed', 'canceled'], true)) {
                return $deployment;
            }

            if ($success && $collection === 'sites' && !empty($deployment->getAttribute('adapter')) && !$resource->isEmpty()) {
                // Deployments have separate callback locks; serialize adapter pinning on the site.
                $resource = $dbForProject->getDocument('sites', $resource->getId(), forUpdate: true);
                if ($deployment->getAttribute('adapter') === 'static' && $resource->getAttribute('adapter') === 'ssr') {
                    $success = false;
                    $message = 'Adapter mismatch. Detected: static does not match with the set adapter: ssr';
                }
            }

            $trailer = $success
                ? "\033[90m[" . \date('H:i:s') . "] \033[90m[\033[0mappwrite\033[90m]\033[32m Deployment finished. \033[0m\n"
                : "\n" . ($message !== '' ? $message : 'Build failed.') . "\n";
            if ($success && $skipped !== null) {
                $trailer .= "\033[90m[" . \date('H:i:s') . "] \033[90m[\033[0mappwrite\033[90m]\033[33m " . $skipped . " \033[0m\n";
            }
            $update = [
                'status' => $success ? 'ready' : 'failed',
                'buildEndedAt' => $deployment->getAttribute('buildEndedAt') ?: DateTime::now(),
                'buildLogs' => $this->truncate($deployment->getAttribute('buildLogs', '') . $trailer),
            ];
            if ($success) {
                $update['buildSize'] = $buildSize;
                $update['totalSize'] = $buildSize + (int) $deployment->getAttribute('sourceSize', 0);
            }
            $applied = $dbForProject->updateDocuments('deployments', new Document($update), [
                Query::equal('$id', [$deployment->getId()]),
                Query::notEqual('status', 'canceled'),
            ]);
            $deployment = $dbForProject->getDocument('deployments', $deployment->getId());

            if ($applied > 0 && !$resource->isEmpty()) {
                if ($success && $collection === 'sites' && !empty($deployment->getAttribute('adapter')) && empty($resource->getAttribute('adapter'))) {
                    $dbForProject->updateDocument('sites', $resource->getId(), new Document([
                        'adapter' => $deployment->getAttribute('adapter'),
                        'fallbackFile' => $deployment->getAttribute('fallbackFile', ''),
                    ]));
                }
                // Publish the final latest-deployment state before activation exposes this build.
                $this->updateLatestDeployment($dbForProject, $resource);
                if ($success && $activate) {
                    $this->activate($dbForProject, $dbForPlatform, $project, $resource, $deployment, $bus);
                }
            }

            return $deployment;
        });
        $success = $deployment->getAttribute('status') === 'ready';

        if ($applied > 0 && $success && $collection === 'sites' && ! $resource->isEmpty()) {
            // Every successful site build, activated or not, repoints the
            // branch preview rule and refreshes the console screenshots.
            Base::activateBranchPreviewRule($project, $resource, $deployment, $dbForPlatform, $bus, $platform['sitesDomain']);
            $publisherForScreenshots->enqueue(new \Appwrite\Event\Message\Screenshot(
                project: $project,
                deploymentId: $deployment->getId(),
            ));
        }

        // A build that is not activated never reaches activate() above, and a
        // push to a non-production branch never produces an activated one.
        // Sites get this from activateBranchPreviewRule; functions have none.
        if ($applied > 0 && $success && $collection !== 'sites' && $deployment->getAttribute('activate') !== true && ! $resource->isEmpty()) {
            $this->activateBranchRule($dbForPlatform, $project, $resource, $deployment, $bus);
        }

        // (Re)activate its schedule so the scheduler enqueues cron executions
        // (sites have no scheduleId, so schedule() no-ops for them).
        if (! $resource->isEmpty()) {
            $this->schedule($dbForProject, $dbForPlatform, $resource);
        }

        $status = $deployment->getAttribute('status');
        if (\in_array($status, ['ready', 'failed'], true) && ! $resource->isEmpty()) {
            GitAction::report($status, $deployment, $project, $dbForProject, $dbForPlatform, $vcsFactory, $platform);
        }

        return $deployment;
    }

    /**
     * Seconds billed for a build: from its submit to $endedAt, which includes
     * setup, source download and output upload around the container's own run.
     * Callbacks arrive out of order, so buildStartedAt (stamped on submit, or by
     * the first log callback) can be missing when a terminal callback finalizes
     * first — fall back to the deployment's creation time rather than reporting 0.
     *
     * Elapsed time is wall clock, not build time: an exit reported weeks late
     * would be billed in full, so it is bounded by the build timeout plus the 300s
     * headroom Deployments grants the build's credentials.
     */
    private function duration(Document $deployment, int $timeout, string $endedAt): int
    {
        $startedAt = $deployment->getAttribute('buildStartedAt', '') ?: $deployment->getCreatedAt();
        if (empty($startedAt)) {
            return 0;
        }

        try {
            $started = (float) (new \DateTimeImmutable($startedAt))->format('U.u');
            $ended = (float) (new \DateTimeImmutable($endedAt))->format('U.u');
        } catch (\Exception) {
            return 0;
        }

        $elapsed = (int) \ceil(\max(0.0, $ended - $started));

        return $timeout > 0 ? \min($elapsed, $timeout + 300) : $elapsed;
    }

    /**
     * The timeout this project's builds are submitted with. Override when it
     * varies per project, so a late exit is bounded by the timeout that build
     * really had.
     */
    protected function buildTimeout(Database $dbForPlatform, Document $project): int
    {
        return (int) System::getEnv('_APP_COMPUTE_BUILD_TIMEOUT', 900);
    }

    /**
     * Drop the runtime of a deployment that carries preview state, and its
     * preview overrides when it still stores them, outside the activation
     * transaction. The lease is renewed first so the executor calls get a
     * full TTL, and again after so neither activation nor the outcome commits
     * under a lapsed one. A deployment without preview state skips all of it.
     *
     * Returns why activation is skipped, or null once the runtime is dropped.
     * The build still finalizes without going live: a rejected callback is
     * never redelivered on the Redis broker, so throwing would lose its
     * outcome. The deployment stays marked until its runtime is dropped after
     * the clear, so a requeued callback or a manual activation never promotes
     * a runtime started with the preview variables.
     */
    private function promote(Database $dbForProject, Document $project, Document $deployment): ?string
    {
        if (! Overrides::isStale($deployment)) {
            return null;
        }

        $lease = $this->leases[Deployments::lock($project->getSequence(), $deployment->getId())] ?? null;

        $this->renew($lease);

        $skipped = null;

        try {
            Overrides::promote($dbForProject, $this->executor, $project->getId(), $deployment);
        } catch (\Throwable $error) {
            $skipped = $error instanceof Exception && $error->getType() === Exception::DEPLOYMENT_OVERRIDES_REMOVED
                ? self::OVERRIDES_REMOVED_MESSAGE
                : self::ACTIVATION_SKIPPED_MESSAGE;
            $this->skip($deployment, $error);
        }

        $this->renew($lease);

        return $skipped;
    }

    private function skip(Document $deployment, \Throwable $error): void
    {
        Span::add('deployment.id', $deployment->getId());
        Span::add('activation.skipped', $error->getMessage());

        if ($error->getPrevious() !== null) {
            Span::add('activation.skipped.cause', $error->getPrevious()->getMessage());
        }
    }

    /**
     * Any failure to renew is contention: the lease may have lapsed, so
     * nothing may commit under it, and the requeued callback repeats the
     * runtime drop, which is idempotent.
     */
    private function renew(?Distributed $lease): void
    {
        if ($lease === null) {
            return;
        }

        try {
            $renewed = $lease->refresh();
        } catch (\Throwable $error) {
            throw new Contention('Deployment lease could not be renewed while stopping its runtime: ' . $lease->token(), previous: $error);
        }

        if (! $renewed) {
            throw new Contention('Deployment lease lost while stopping its runtime: ' . $lease->token());
        }
    }

    /**
     * Point the resource at this deployment (auto-activate). Mirrors the
     * essential activation from the Builds worker.
     */
    protected function activate(Database $dbForProject, Database $dbForPlatform, Document $project, Document $resource, Document $deployment, Bus $bus): void
    {
        if (Overrides::isStale($deployment)) {
            throw new \RuntimeException("Deployment {$deployment->getId()} cannot go live before its overrides are cleared and its runtime dropped.");
        }

        // Template deployments reuse providerBranch for their resolved ref (tags
        // included), which must not repoint a rule pinned to a real branch.
        $branch = $deployment->getAttribute('providerBranch', '');
        $isBranchBuild = $branch !== '' && ! empty($deployment->getAttribute('installationId'));
        $branches = $isBranchBuild ? ['', $branch] : [''];

        foreach ($dbForPlatform->cursor('rules', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('type', ['deployment']),
            Query::equal('deploymentResourceInternalId', [$resource->getSequence()]),
            Query::equal('deploymentResourceType', [$resource->getCollection() === 'sites' ? 'site' : 'function']),
            Query::equal('trigger', ['manual']),
            Query::equal('deploymentVcsProviderBranch', $branches),
        ], batchSize: 25) as $rule) {
            $rule = $dbForPlatform->updateDocument('rules', $rule->getId(), new Document([
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
            ]));
            $bus->dispatch(new RuleUpdated($rule->getArrayCopy()));
        }

        $update = [
            'live' => true,
            'deploymentId' => $deployment->getId(),
            'deploymentInternalId' => $deployment->getSequence(),
            'deploymentCreatedAt' => $deployment->getCreatedAt(),
        ];

        // The previous deployment's screenshots are deleted with it, so the site must not keep
        // them when this one's capture fails. The screenshots worker fills these in.
        if ($resource->getCollection() === 'sites') {
            $update['deploymentScreenshotDark'] = $deployment->getAttribute('screenshotDark', '');
            $update['deploymentScreenshotLight'] = $deployment->getAttribute('screenshotLight', '');
        }

        $dbForProject->updateDocument($resource->getCollection(), $resource->getId(), new Document($update));
    }

    /**
     * Repoint the function's branch-pinned rules at this deployment.
     */
    protected function activateBranchRule(Database $dbForPlatform, Document $project, Document $resource, Document $deployment, Bus $bus): void
    {
        // Template deployments reuse providerBranch for their resolved ref
        // (tags included), which must not repoint a branch rule.
        $branch = $deployment->getAttribute('providerBranch', '');
        if ($branch === '' || empty($deployment->getAttribute('installationId'))) {
            return;
        }

        foreach ($dbForPlatform->cursor('rules', [
            Query::equal('projectInternalId', [$project->getSequence()]),
            Query::equal('type', ['deployment']),
            Query::equal('deploymentResourceInternalId', [$resource->getSequence()]),
            Query::equal('deploymentResourceType', ['function']),
            Query::equal('trigger', ['manual']),
            Query::equal('deploymentVcsProviderBranch', [$branch]),
        ], batchSize: 25) as $rule) {
            $rule = $dbForPlatform->updateDocument('rules', $rule->getId(), new Document([
                'deploymentId' => $deployment->getId(),
                'deploymentInternalId' => $deployment->getSequence(),
            ]));
            $bus->dispatch(new RuleUpdated($rule->getArrayCopy()));
        }
    }

    /**
     * Refresh the resource's latestDeployment* fields from its newest
     * deployment. Mirrors the Builds worker so the console reflects the current
     * build status.
     */
    protected function updateLatestDeployment(Database $dbForProject, Document $resource): void
    {
        $latest = $dbForProject->findOne('deployments', [
            Query::equal('resourceType', [$resource->getCollection()]),
            Query::equal('resourceInternalId', [$resource->getSequence()]),
            Query::orderDesc('$createdAt'),
            Query::orderDesc('$sequence'),
        ]);

        if ($latest->isEmpty()) {
            return;
        }

        $dbForProject->updateDocument($resource->getCollection(), $resource->getId(), new Document([
            'latestDeploymentId' => $latest->getId(),
            'latestDeploymentInternalId' => $latest->getSequence(),
            'latestDeploymentCreatedAt' => $latest->getCreatedAt(),
            'latestDeploymentStatus' => $latest->getAttribute('status', ''),
        ]));
    }

    /**
     * (Re)activate the resource's schedule document so the scheduler enqueues
     * scheduled executions. Mirrors the executor Builds worker: a schedule is
     * active only when the resource has a cron expression or an interval and an
     * active deployment. Re-reads the resource so it sees a deploymentId just set by
     * activate().
     */
    protected function schedule(Database $dbForProject, Database $dbForPlatform, Document $resource): void
    {
        $scheduleId = $resource->getAttribute('scheduleId', '');
        if ($scheduleId === '') {
            return;
        }

        $resource = $dbForProject->getDocument($resource->getCollection(), $resource->getId());
        $schedule = $dbForPlatform->getDocument('schedules', $scheduleId);
        if ($schedule->isEmpty()) {
            return;
        }

        $dbForPlatform->updateDocument('schedules', $schedule->getId(), new Document([
            'resourceUpdatedAt' => DateTime::now(),
            'schedule' => $resource->getAttribute('schedule', ''),
            'interval' => $resource->getAttribute('interval', 0),
            'active' => (! empty($resource->getAttribute('schedule')) || ! empty($resource->getAttribute('interval'))) && ! empty($resource->getAttribute('deploymentId')),
        ]));
    }

    /**
     * Notify project webhooks and event-triggered functions of a deployment
     * update, mirroring the executor Builds worker's fan-out. queueForEvents
     * only builds the event; realtime is triggered separately in action().
     */
    protected function dispatchUpdate(
        Event $queueForEvents,
        Webhook $queueForWebhooks,
        FunctionPublisher $publisherForFunctions,
        Document $project,
        Document $deployment,
    ): void {
        $update = $queueForEvents
            ->setProject($project)
            ->setEvent(self::event($deployment))
            ->setParam(self::resourceParam($deployment), $deployment->getAttribute('resourceId'))
            ->setParam('deploymentId', $deployment->getId())
            ->setPayload((new Deployment())->payload($deployment));

        $queueForWebhooks->from($update)->trigger();

        $publisherForFunctions->enqueue(FunctionMessage::fromEvent(
            event: $update->getEvent(),
            params: $update->getParams(),
            project: $update->getProject(),
            user: $update->getUser(),
            userId: $update->getUserId(),
            payload: $update->getPayload(),
            platform: $update->getPlatform(),
        ));
    }

    private static function event(Document $deployment): string
    {
        $param = self::resourceParam($deployment);

        return "{$deployment->getAttribute('resourceType', 'functions')}.[{$param}].deployments.[deploymentId].update";
    }

    private static function resourceParam(Document $deployment): string
    {
        return $deployment->getAttribute('resourceType') === 'sites' ? 'siteId' : 'functionId';
    }

    protected function truncate(string $logs): string
    {
        $limit = APP_LOG_LENGTH_LIMIT;
        if (\strlen($logs) > $limit) {
            $logs = \substr($logs, -$limit);
        }

        // Build output can be binary, and the byte cut can split a multibyte character; MySQL rejects either.
        return \mb_scrub($logs, 'UTF-8');
    }
}
