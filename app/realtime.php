<?php

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Factory as DatabaseFactory;
use Appwrite\Event\Event as QueueEvent;
use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime as QueueRealtime;
use Appwrite\Extend\Exception;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Messaging\Adapter\Realtime;
use Appwrite\Presences\State as PresenceState;
use Appwrite\PubSub\Adapter\Pool as PubSubPool;
use Appwrite\Realtime\Event\Handler as EventHandler;
use Appwrite\Realtime\EventTailRegistry;
use Appwrite\Realtime\Message\Dispatcher as MessageDispatcher;
use Appwrite\Realtime\Message\Handlers\Authentication as AuthenticationHandler;
use Appwrite\Realtime\Message\Handlers\Ping as PingHandler;
use Appwrite\Realtime\Message\Handlers\Presence as PresenceHandler;
use Appwrite\Realtime\Message\Handlers\Subscribe as SubscribeHandler;
use Appwrite\Realtime\Message\Handlers\Unsubscribe as UnsubscribeHandler;
use Appwrite\Realtime\Usage;
use Appwrite\Usage\Context as UsageContext;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Database\WorkerPurges;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\WebSocket\Adapter\Swoole as SwooleAdapter;
use Swoole\Atomic;
use Swoole\Coroutine;
use Swoole\Http\Request as SwooleRequest;
use Swoole\Http\Response as SwooleResponse;
use Swoole\Runtime;
use Swoole\Table;
use Swoole\Timer;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Cache\Adapter\Pool as CachePool;
use Utopia\Cache\Adapter\Sharding;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Authorization as AuthorizationException;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Exception\Timeout as TimeoutException;
use Utopia\Database\Id;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Authorization\Input;
use Utopia\DI\Container;
use Utopia\Pools\Group;
use Utopia\Queue\Broker\Pool as BrokerPool;
use Utopia\Queue\Queue;
use Utopia\Registry\Registry;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Telemetry\Adapter\None as NoTelemetry;
use Utopia\WebSocket\Server;

require_once __DIR__ . '/init.php';

try {
    EncryptionKey::assertProduction(
        System::getEnv('_APP_ENV', 'production'),
        EncryptionKey::current()
    );
} catch (\RuntimeException $exception) {
    Console::error($exception->getMessage());
    exit(1);
}

if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted') {
    require_once __DIR__ . '/init/span.php';
}

/** @var Registry $register */
$register = $GLOBALS['register'] ?? throw new \RuntimeException('Registry not initialized');

$registerConnectionResources ??= require __DIR__ . '/init/realtime/connection.php';

Runtime::enableCoroutine(SWOOLE_HOOK_ALL);

// Log uncaught exceptions in one line instead of relying on Swoole's full backtrace dump
set_exception_handler(function (\Throwable $e) {
    Console::error(sprintf(
        'Realtime uncaught exception: %s in %s:%d',
        $e->getMessage(),
        $e->getFile(),
        $e->getLine()
    ));
});

global $container;

if (!$container->has('pools')) {
    $container->set('pools', function ($register) {
        return $register->get('pools');
    }, ['register']);
}

if (!$container->has('publisherForUsage')) {
    $container->set('publisherForUsage', function (Group $pools): UsagePublisher {
        $statsUsageConnection = System::getEnv('_APP_CONNECTIONS_QUEUE_STATS_USAGE', '');
        $publisherPoolName = 'publisher';

        if (!empty($statsUsageConnection)) {
            try {
                $pools->get('publisher_' . $statsUsageConnection);
                $publisherPoolName = 'publisher_' . $statsUsageConnection;
            } catch (Throwable) {
                // Fallback to default publisher pool when custom one is unavailable.
            }
        }

        return new UsagePublisher(
            new BrokerPool(publisher: $pools->get($publisherPoolName)),
            new Queue(System::getEnv(
                '_APP_STATS_USAGE_QUEUE_NAME',
                QueueEvent::STATS_USAGE_QUEUE_NAME
            ))
        );
    }, ['pools']);
}

// Allows overriding
if (!function_exists('getConsoleDB')) {
    function getConsoleDB(): Database
    {
        $ctx = Coroutine::getContext();

        if (isset($ctx['dbForPlatform'])) {
            return $ctx['dbForPlatform'];
        }

        global $register;

        /** @var Group $pools */
        $pools = $register->get('pools');

        return $ctx['dbForPlatform'] = (new DatabaseFactory($pools, getCache(), new Authorization()))->platform(APP_DATABASE_TIMEOUT_MILLISECONDS_API, metadata: [
            'host' => \gethostname(),
            'project' => '_console',
            'scope' => 'realtime',
        ]);
    }
}

// Allows overriding
if (!function_exists('getProjectDB')) {
    function getProjectDB(Document $project): Database
    {
        $ctx = Coroutine::getContext();

        if (!isset($ctx['dbForProject'])) {
            $ctx['dbForProject'] = [];
        }

        if (isset($ctx['dbForProject'][$project->getSequence()])) {
            return $ctx['dbForProject'][$project->getSequence()];
        }

        global $register;

        /** @var Group $pools */
        $pools = $register->get('pools');

        if ($project->isEmpty() || $project->getId() === 'console') {
            return getConsoleDB();
        }

        return $ctx['dbForProject'][$project->getSequence()] = (new DatabaseFactory($pools, getCache(), new Authorization()))->project($project, APP_DATABASE_TIMEOUT_MILLISECONDS_API, metadata: [
            'host' => \gethostname(),
            'project' => $project->getId(),
            'scope' => 'realtime',
        ]);
    }
}

// Allows overriding
if (!function_exists('getCache')) {
    function getCache(): Cache
    {
        $ctx = Coroutine::getContext();

        if (isset($ctx['cache'])) {
            return $ctx['cache'];
        }

        global $register;

        $pools = $register->get('pools'); /** @var Group $pools */

        $list = Config::getParam('pools-cache', []);
        $adapters = [];

        foreach ($list as $value) {
            $adapters[] = new CachePool($pools->get($value));
        }

        return $ctx['cache'] = new Cache(new Sharding($adapters));
    }
}

if (!function_exists('getRealtime')) {
    function getRealtime(): Realtime
    {
        $ctx = Coroutine::getContext();

        if (isset($ctx['realtime'])) {
            return $ctx['realtime'];
        }

        return $ctx['realtime'] = new Realtime();
    }
}


if (!function_exists('getTelemetry')) {
    function getTelemetry(int $workerId): Utopia\Telemetry\Adapter
    {
        $ctx = Coroutine::getContext();

        if (isset($ctx['telemetry'])) {
            return $ctx['telemetry'];
        }

        return $ctx['telemetry'] = new NoTelemetry();
    }
}

if (!function_exists('getQueueForEvents')) {
    function getQueueForEvents(): QueueEvent
    {
        $ctx = Coroutine::getContext();

        if (!isset($ctx['queueForEvents'])) {
            global $register;
            /** @var Group $pools */
            $pools = $register->get('pools');
            $ctx['queueForEvents'] = new QueueEvent(new BrokerPool(
                publisher: $pools->get('publisher')
            ));
        }

        return $ctx['queueForEvents'];
    }
}

if (!function_exists('getQueueForRealtime')) {
    function getQueueForRealtime(): QueueRealtime
    {
        $ctx = Coroutine::getContext();

        if (!isset($ctx['queueForRealtime'])) {
            $ctx['queueForRealtime'] = new QueueRealtime();
        }

        return $ctx['queueForRealtime'];
    }
}

if (!function_exists('triggerStats')) {
    function triggerStats(array $event, string $projectId): void
    {
        if ($projectId === '') {
            return;
        }

        try {
            global $container;

            /** @var UsagePublisher $publisherForUsage */
            $publisherForUsage = $container->get('publisherForUsage');
            $dbForPlatform = getConsoleDB();
            $project = $dbForPlatform->getAuthorization()->skip(
                fn () => $dbForPlatform->getDocument('projects', $projectId)
            );
            if ($project->isEmpty()) {
                return;
            }

            $usage = new UsageContext();
            foreach ($event as $metric => $value) {
                $usage->addMetric((string) $metric, (int) $value);
            }

            $publisherForUsage->enqueue(new UsageMessage(
                project: $project,
                metrics: $usage->getMetrics(),
            ));
        } catch (\Throwable $th) {
            Console::warning('Failed to publish realtime usage: ' . $th->getMessage());
        }
    }
}

if (!function_exists('realtimeWorkerExit')) {
    /**
     * Runs once as a worker exits, after it starts closing its connections. Their
     * onClose callbacks can still run afterwards, so an override must keep working
     * for them; a buffered publisher, for one, should publish directly once stopped.
     */
    function realtimeWorkerExit(int $workerId): void
    {
    }
}

if (!function_exists('checkForProjectUsage')) {
    function checkForProjectUsage(Document $project): void
    {
    }
}

// Allows overriding
if (!function_exists('checkForFirewall')) {
    /**
     * Runs as a connection opens, with its resources. Throw to refuse the connection.
     */
    function checkForFirewall(Container $connectionContainer): void
    {
    }
}

$realtime = getRealtime();
$presenceState = new PresenceState();
$usage = new Usage(triggerStats(...));
$eventTailRegistry = new EventTailRegistry(
    rate: (int) System::getEnv('_APP_REALTIME_TAIL_RATE', 50)
);

$messageDispatcher = (new MessageDispatcher())
    ->addHandler(new PingHandler())
    ->addHandler(new AuthenticationHandler())
    ->addHandler(new SubscribeHandler())
    ->addHandler(new UnsubscribeHandler())
    ->addHandler(new PresenceHandler());

/**
 * Table for statistics across all workers.
 */
$stats = new Table(4096, 1);
$stats->column('projectId', Table::TYPE_STRING, 64);
$stats->column('teamId', Table::TYPE_STRING, 64);
$stats->column('connections', Table::TYPE_INT);
$stats->column('connectionsTotal', Table::TYPE_INT);
$stats->column('messages', Table::TYPE_INT);
$stats->create();

$containerId = uniqid();
$statsDocument = null;

// Realtime is I/O bound: a single worker holding ~1200 websocket connections
// measured 0.06-0.35 cores, so extra workers add forked interpreter copies (~84%
// of a worker's footprint is fixed overhead, not connection state), duplicate the
// firehose subscription so every worker json_decodes every event, and split the
// accept distribution into a second, invisible balancing layer. Concurrency is the
// deployment's job. `_APP_WORKERS_NUM` still overrides.
$workerNumber = intval(System::getEnv('_APP_WORKERS_NUM', 0)) ?: 1;

$adapter = new SwooleAdapter(port: System::getEnv('PORT', 80));
$adapter
    ->setPackageMaxLength(64000) // Default maximum Package Size (64kb)
    ->setWorkerNumber($workerNumber);

$server = new Server($adapter);

$server->error(function (Throwable $error): void {
    $span = Span::current() ?? Span::init('realtime.error');
    $span->finish(error: $error);
});

/**
 * Boot gate for presence writes. On self-hosted it opens once the presences left online by realtime
 * processes that are gone (this host's earlier runs, and hosts with no recent heartbeat) are deleted;
 * everything else is served from boot. Worker 0 runs the cleanup in the background. The flag is only
 * read with get(): Atomic::wait() would consume the 1 and close it again.
 */
$bootCleanupFinished = new Atomic(0);
// No presence is written before this, so newer rows belong to live sockets, even past the timeout.
$bootedAt = DateTime::now();
// One deadline for the cleanup, the presence gate and the heartbeat, so none outlasts the others.
// Read with getenv(): System::getEnv() treats "0" as unset, and 0 means never wait.
$bootTimeout = \getenv('_APP_REALTIME_BOOT_TIMEOUT');
$bootDeadline = \microtime(true) + ($bootTimeout === false || $bootTimeout === '' ? REALTIME_BOOT_TIMEOUT_SECONDS : \max(0, (int) $bootTimeout));

if (System::getEnv('_APP_EDITION', 'self-hosted') !== 'self-hosted') {
    $bootCleanupFinished->set(1);
}

$server->onStart(function () use ($stats, $containerId, $bootCleanupFinished, $bootDeadline, &$statsDocument) {
    sleep(5); // wait for the initial database schema to be ready
    Console::success('Server started successfully');

    /**
     * Create document for this worker to share stats across Containers.
     */
    go(function () use ($containerId, $bootCleanupFinished, $bootDeadline, &$statsDocument) {
        // The document is also this host's heartbeat, so not before the boot cleanup is done,
        // unless presence writes are already allowed past the boot timeout.
        while ($bootCleanupFinished->get() === 0 && \microtime(true) < $bootDeadline) {
            Coroutine::sleep(0.1);
        }

        $attempts = 0;
        $database = getConsoleDB();

        do {
            try {
                $attempts++;
                $document = new Document([
                    '$id' => Id::unique(),
                    '$collection' => Id::custom('realtime'),
                    '$permissions' => [],
                    // Names the host, so a booting peer can tell whose presences are orphaned.
                    'container' => $containerId . '@' . \gethostname(),
                    'timestamp' => DateTime::now(),
                    'value' => '{}'
                ]);

                $statsDocument = $database->getAuthorization()->skip(fn () => $database->createDocument('realtime', $document));
                break;
            } catch (Throwable) {
                Console::warning("Collection not ready. Retrying connection ({$attempts})...");
                sleep(DATABASE_RECONNECT_SLEEP);
            }
        } while (true);
    });

    /**
     * Save current connections to the Database every 5 seconds.
     */
    // TODO: Remove this if check once it doesn't cause issues for cloud
    if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted') {
        Timer::tick(5000, function () use ($stats, &$statsDocument) {
            $payload = [];
            foreach ($stats as $projectId => $value) {
                $payload[$projectId] = $stats->get($projectId, 'connectionsTotal');
            }
            // Written even when idle: it is also this host's liveness heartbeat.
            if (empty($statsDocument)) {
                return;
            }

            $span = Span::init('realtime.stats.persist');
            try {
                $database = getConsoleDB();

                $statsDocument
                    ->setAttribute('timestamp', DateTime::now())
                    ->setAttribute('value', json_encode($payload));

                $database->getAuthorization()->skip(fn () => $database->updateDocument('realtime', $statsDocument->getId(), new Document([
                    'timestamp' => $statsDocument->getAttribute('timestamp'),
                    'value' => $statsDocument->getAttribute('value')
                ])));
            } catch (Throwable $th) {
                $span->setError($th);
            } finally {
                $span->finish();
            }
        });
    }
});

// Sent to a connection whose access has ended, right before it is closed: the same
// answer the HTTP API gives that session's next request.
$unauthorized = new AppwriteException(AppwriteException::USER_UNAUTHORIZED);
$unauthorizedPayloadJson = json_encode([
    'type' => 'error',
    'data' => [
        'code' => $unauthorized->getCode(),
        'message' => $unauthorized->getMessage(),
    ],
]);

$server->onWorkerStart(function (int $workerId) use ($server, $register, $stats, $realtime, $eventTailRegistry, $usage, $unauthorized, $unauthorizedPayloadJson, $bootCleanupFinished, $bootedAt, $bootDeadline, $container, $containerId, $presenceState) {
    Console::success('Worker ' . $workerId . ' started successfully');

    // Runs once, in the background: other traffic is served meanwhile and presence writes wait for it.
    // A restarted worker 0 skips it once it has finished.
    if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted' && $workerId === 0 && $bootCleanupFinished->get() === 0) {
        go(function () use ($bootCleanupFinished, $bootedAt, $bootDeadline, $container, $containerId, $presenceState): void {
            $span = Span::init('realtime.presences.cleanup');
            $started = \microtime(true);
            $hostname = \gethostname();
            $result = null;
            Span::add('hostname', $hostname ?: null);

            try {
                if ($hostname !== false) {
                    $result = $presenceState->deleteOrphanedInProjects(
                        getConsoleDB(),
                        getProjectDB(...),
                        $hostname,
                        $bootedAt,
                        $bootDeadline,
                        $container->get('publisherForUsage'),
                        getQueueForRealtime(),
                    );
                    Span::add('presences.deleted', $result['deleted']);
                    Span::add('projects.scanned', $result['projects']);
                    Span::add('projects.failed', $result['failed']);
                    Span::add('outcome', $result['outcome']);
                }
            } catch (Throwable $th) {
                Span::add('outcome', 'failed');
                $span->setError($th);
            } finally {
                // Heartbeat only now, right before serving: a peer booting during the cleanup
                // must see this host as gone, as its rows are its previous run's.
                if ($hostname !== false) {
                    try {
                        $dbForPlatform = getConsoleDB();
                        $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->createDocument('realtime', new Document([
                            '$id' => Id::unique(),
                            '$permissions' => [],
                            'container' => $containerId . '@' . $hostname,
                            'timestamp' => DateTime::now(),
                            'value' => '{}',
                        ])));
                    } catch (Throwable $th) {
                        $span->setError($th);
                    }
                }

                Span::add('duration_ms', (int) ((\microtime(true) - $started) * 1000));
                $span->finish();
                $bootCleanupFinished->set(1);
            }

            // Finish what the boot sweep left while serving: rows written since boot are never deleted.
            if ($hostname !== false && ($result === null || $result['outcome'] !== 'done' || $result['failed'] > 0)) {
                $span = Span::init('realtime.presences.cleanup.resume');
                $started = \microtime(true);
                Span::add('hostname', $hostname);

                try {
                    $resumed = $presenceState->resumeOrphanedInProjects(
                        getConsoleDB(),
                        getProjectDB(...),
                        $hostname,
                        $bootedAt,
                        $container->get('publisherForUsage'),
                        getQueueForRealtime(),
                    );
                    Span::add('presences.deleted', $resumed['deleted']);
                    Span::add('projects.scanned', $resumed['projects']);
                    Span::add('projects.failed', $resumed['failed']);
                    Span::add('attempts', $resumed['attempts']);
                    Span::add('outcome', $resumed['outcome']);
                } catch (Throwable $th) {
                    Span::add('outcome', 'failed');
                    $span->setError($th);
                } finally {
                    Span::add('duration_ms', (int) ((\microtime(true) - $started) * 1000));
                    $span->finish();
                }
            }
        });
    }

    $telemetry = getTelemetry($workerId);
    $realtimeDelayBuckets = [100, 250, 500, 750, 1000, 1500, 2000, 3000, 5000, 7500, 10000, 15000, 30000];
    $workerTelemetryAttributes = ['workerId' => (string) $workerId];
    $register->set('telemetry', fn () => $telemetry);
    $register->set('telemetry.workerAttributes', fn () => $workerTelemetryAttributes);
    $register->set('telemetry.workerCounter', fn () => $telemetry->createUpDownCounter('realtime.server.active_workers'));
    $register->set('telemetry.workerClientCounter', fn () => $telemetry->createUpDownCounter('realtime.server.worker_clients'));
    $register->set('telemetry.workerSubscriptionCounter', fn () => $telemetry->createUpDownCounter('realtime.server.worker_subscriptions'));
    $register->set('telemetry.connectionCounter', fn () => $telemetry->createUpDownCounter('realtime.server.open_connections'));
    $register->set('telemetry.connectionCreatedCounter', fn () => $telemetry->createCounter('realtime.server.connection.created'));
    $register->set('telemetry.messageSentCounter', fn () => $telemetry->createCounter('realtime.server.message.sent'));
    $register->set('telemetry.pubsubReconnectionCounter', fn () => $telemetry->createCounter('realtime.server.pubsub.reconnection'));
    // Fan-out cost is driven by bytes, not message count: one large document to many
    // subscribers allocates far more than many small ones. Without this, a burst that
    // moves hundreds of MB is invisible next to a flat message rate.
    $register->set('telemetry.outboundBytesCounter', fn () => $telemetry->createCounter('realtime.server.outbound_bytes', 'By'));
    $register->set('telemetry.deliveryDelayHistogram', fn () => $telemetry->createHistogram(
        name: 'realtime.server.delivery_delay',
        unit: 'ms',
        advisory: ['ExplicitBucketBoundaries' => $realtimeDelayBuckets],
    ));
    $register->set('telemetry.arrivalDelayHistogram', fn () => $telemetry->createHistogram(
        name: 'realtime.server.arrival_delay',
        unit: 'ms',
        advisory: ['ExplicitBucketBoundaries' => $realtimeDelayBuckets],
    ));
    $register->set('telemetry.eventsReceivedCounter', fn () => $telemetry->createCounter('realtime.server.events.received'));
    $register->set('telemetry.eventsDroppedCounter', fn () => $telemetry->createCounter('realtime.server.events.dropped'));
    $register->set('telemetry.eventsFailedCounter', fn () => $telemetry->createCounter('realtime.server.events.failed'));
    $register->set('telemetry.stageDurationHistogram', fn () => $telemetry->createHistogram(
        name: 'realtime.server.event.stage_duration',
        unit: 'ms',
        description: 'Time an event spent in each step, by stage.',
        advisory: ['ExplicitBucketBoundaries' => [0.1, 0.25, 0.5, 1, 2.5, 5, 10, 25, 50, 100, 250, 500, 1000, 2500, 5000]],
    ));
    $register->set('telemetry.eventStageGauge', fn () => $telemetry->createObservableGauge('realtime.server.event.stage', 's', 'Seconds the event being handled has spent in its current step, 0 when idle.'));
    $register->get('telemetry.workerCounter')->add(1);

    // Reported on every collect, so an idle or stalled worker still shows up.
    // No collect timer here: the getTelemetry() that returns a real adapter already runs one.
    if (!$telemetry instanceof NoTelemetry) {
        $workerStartedAt = \microtime(true);
        $telemetry
            ->createObservableGauge('realtime.server.uptime', 's', 'Seconds since the realtime worker started.')
            ->observe(fn (callable $observe) => $observe(\microtime(true) - $workerStartedAt, $workerTelemetryAttributes));
    }

    $attempts = 0;
    $start = time();

    // Flush coalesced console live-tail buffers to their connections (~150ms).
    // Must run per-worker: the registry is mutated by this worker's subscribe handler
    // and pub/sub ingest, which are not visible to the master process.
    Timer::tick(150, function () use ($server, $realtime, $eventTailRegistry, $unauthorized, $unauthorizedPayloadJson) {
        // Expiry fires no event, so it is checked on every send.
        $now = \time();
        foreach ($eventTailRegistry->getConnections() as $connection) {
            if ($realtime->isExpired($connection, $now)) {
                $eventTailRegistry->removeConnection($connection);
                $realtime->markClosing($connection);
                $server->send([$connection], $unauthorizedPayloadJson);
                $server->close($connection, $unauthorized->getCode());
            }
        }

        $eventTailRegistry->flush($server);
    });

    // Usage is summed per project and published here, off the open, close and message paths.
    Timer::tick(1000, fn () => $usage->flush());

    Timer::tick(5000, function () use ($server, $realtime, $stats, $unauthorized, $unauthorizedPayloadJson) {
        /**
         * Sending current connections to project channels on the console project every 5 seconds.
         */
        // TODO: Remove this if check once it doesn't cause issues for cloud
        if (System::getEnv('_APP_EDITION', 'self-hosted') === 'self-hosted') {
            if ($realtime->hasSubscriber('console', Role::users()->toString(), 'project')) {
                $database = getConsoleDB();

                $payload = [];

                $list = $database->getAuthorization()->skip(fn () => $database->find('realtime', [
                    Query::greaterThan('timestamp', DateTime::addSeconds(new \DateTime(), -15)),
                ]));

                /**
                 * Aggregate stats across containers.
                 */
                foreach ($list as $document) {
                    foreach (json_decode($document->getAttribute('value')) as $projectId => $value) {
                        if (array_key_exists($projectId, $payload)) {
                            $payload[$projectId] += $value;
                        } else {
                            $payload[$projectId] = $value;
                        }
                    }
                }

                foreach ($stats as $projectId => $value) {
                    if (!array_key_exists($projectId, $payload)) {
                        continue;
                    }

                    $event = [
                        'project' => 'console',
                        'roles' => ['team:' . $stats->get($projectId, 'teamId')],
                        'data' => [
                            'events' => ['stats.connections'],
                            'channels' => ['project'],
                            'timestamp' => DateTime::formatTz(DateTime::now()),
                            'payload' => [
                                $projectId => $payload[$projectId]
                            ]
                        ]
                    ];

                    // Expiry fires no event, so it is checked on every send.
                    $now = \time();
                    $receivers = [];
                    foreach (\array_keys($realtime->getSubscribers($event)) as $id) {
                        if ($realtime->isExpired($id, $now)) {
                            $realtime->markClosing($id);
                            $server->send([$id], $unauthorizedPayloadJson);
                            $server->close($id, $unauthorized->getCode());
                            continue;
                        }
                        $receivers[] = $id;
                    }

                    $server->send($receivers, json_encode([
                        'type' => 'event',
                        'data' => $event['data']
                    ]));
                }
            }
        }
        /**
         * Sending test message for SDK E2E tests every 5 seconds.
         */
        if ($realtime->hasSubscriber('console', Role::guests()->toString(), 'tests')) {
            $payload = ['response' => 'WS:/v1/realtime:passed'];

            $event = [
                'project' => 'console',
                'roles' => [Role::guests()->toString()],
                'data' => [
                    'events' => ['test.event'],
                    'channels' => ['tests'],
                    'timestamp' => DateTime::formatTz(DateTime::now()),
                    'payload' => $payload
                ]
            ];

            $subscribers = $realtime->getSubscribers($event);

            foreach ($subscribers as $id => $matched) {
                $data = $event['data'];
                $data['subscriptions'] = array_keys($matched);

                $server->send([$id], json_encode([
                    'type' => 'event',
                    'data' => $data
                ]));
            }
        }
    });

    $eventHandler = new EventHandler(
        server: $server,
        realtime: $realtime,
        stats: $stats,
        eventTailRegistry: $eventTailRegistry,
        usage: $usage,
        arrivalDelay: $register->get('telemetry.arrivalDelayHistogram'),
        deliveryDelay: $register->get('telemetry.deliveryDelayHistogram'),
        messagesSent: $register->get('telemetry.messageSentCounter'),
        outboundBytes: $register->get('telemetry.outboundBytesCounter'),
        eventsReceived: $register->get('telemetry.eventsReceivedCounter'),
        eventsDropped: $register->get('telemetry.eventsDroppedCounter'),
        eventsFailed: $register->get('telemetry.eventsFailedCounter'),
        eventStage: $register->get('telemetry.eventStageGauge'),
        stageDuration: $register->get('telemetry.stageDurationHistogram'),
        subscriptions: $register->get('telemetry.workerSubscriptionCounter'),
        workerAttributes: $workerTelemetryAttributes,
        unauthorized: $unauthorized,
        unauthorizedPayload: $unauthorizedPayloadJson,
        // As long as an API request lets a query run, so verification gives up only after the query would.
        timeout: APP_DATABASE_TIMEOUT_MILLISECONDS_API / 1000,
        workerId: $workerId,
        traceProjectId: System::getEnv('_APP_TRACE_PROJECT_ID', ''),
    );

    while ($attempts < 300) {
        $span = Span::init('realtime.pubsub');
        try {
            if ($attempts > 0) {
                Console::error('Pub/sub connection lost (lasted ' . (time() - $start) . ' seconds, worker: ' . $workerId . ').
                    Attempting restart in 5 seconds (attempt #' . $attempts . ')');
                sleep(5); // 5 sec delay between connection attempts
            }
            $start = time();

            $pubsub = new PubSubPool($register->get('pools')->get('pubsub'));

            if ($pubsub->ping(true)) {
                $attempts = 0;
                Console::success('Pub/sub connection established (worker: ' . $workerId . ')');
            } else {
                Console::error('Pub/sub failed (worker: ' . $workerId . ')');
            }

            $pubsub->subscribe(['realtime'], function (mixed $redis, string $channel, string $payload) use ($eventHandler): void {
                // Nothing may escape: with an exception pending, phpredis keeps reading but never calls back again.
                try {
                    $arrivedAt = \microtime(true);
                    // Not made current: most events are never logged, so their span is just dropped.
                    $span = new Span('realtime.event');

                    $outcome = $eventHandler->handle($redis, $channel, $payload);
                    $resolvedAt = \microtime(true);

                    $span
                        ->set('project.id', $outcome['project'])
                        ->set('realtime.event.name', $outcome['event'])
                        ->set('realtime.result', $outcome['result'])
                        ->set('realtime.receivers', $outcome['receivers'])
                        ->set('realtime.arrived_at', $arrivedAt)
                        ->set('realtime.resolved_at', $resolvedAt);

                    // Logging every event would flood the logs.
                    if ($eventHandler->shouldLog($outcome, $resolvedAt - $arrivedAt)) {
                        $span->finish(error: $outcome['error']);
                    }
                } catch (\Throwable $th) {
                    Console::error('Realtime event error: ' . $th->getMessage());
                }
            });
        } catch (Throwable $th) {
            $span->setError($th);

            Console::error('Pub/sub error: ' . $th->getMessage());
            $attempts++;
            $register->get('telemetry.pubsubReconnectionCounter')->add(1, $register->get('telemetry.workerAttributes'));
            sleep(DATABASE_RECONNECT_SLEEP);
            continue;
        } finally {
            $span->finish();
        }
    }

    Console::error('Failed to restart pub/sub...');
});

$server->onWorkerStop(function (int $workerId) use ($register) {
    Console::warning('Worker ' . $workerId . ' stopping');
    WorkerPurges::stop();

    try {
        $register->get('telemetry.workerCounter')->add(-1);
    } catch (\Throwable $th) {
        Console::error('Realtime onWorkerStop telemetry error: ' . $th->getMessage());
    }
});

// Swoole re-runs this until the worker's loop is empty, so the sweep happens
// once and the later calls just let the closes it started drain.
$exitSwept = false;

$adapter->onWorkerExit(function (int $workerId) use ($server, $realtime, $usage, &$exitSwept) {
    WorkerPurges::drain();

    if ($exitSwept) {
        return;
    }

    $exitSwept = true;

    // Connections still open here outlive this worker, and no later worker knows
    // them, so their closes never reach onClose and the concurrency level only
    // ratchets up. Close them while the loop still runs; clients reconnect.
    $connections = \array_keys($realtime->connections);
    Console::warning('Worker ' . $workerId . ' exiting, closing ' . \count($connections) . ' open connections');

    foreach ($connections as $connection) {
        try {
            $server->close($connection, SWOOLE_WEBSOCKET_CLOSE_GOING_AWAY);
        } catch (\Throwable $th) {
            Console::error('Realtime onWorkerExit close error: ' . $th->getMessage());
        }
    }

    Coroutine::getCid() > 0 ? $usage->stop() : Coroutine::create($usage->stop(...));

    try {
        realtimeWorkerExit($workerId);
    } catch (\Throwable $th) {
        Console::error('Realtime worker exit hook error: ' . $th->getMessage());
    }
});

$server->onOpen(function (int $connection, SwooleRequest $request) use ($server, $adapter, $register, $stats, &$realtime, $usage, $registerConnectionResources) {
    global $container;
    $request = new Request($request);
    $response = new Response(new SwooleResponse());

    Console::info("Connection open (user: {$connection})");

    $connectionContainer = new Container($container);
    $connectionContainer->set('request', fn () => $request);

    $registerConnectionResources($connectionContainer);

    $project = null;
    $logUser = null;
    $authorization = null;
    $rawSize = $request->getSize();
    $channelCount = 0;
    $subscriptionCount = 0;
    $outboundBytes = 0;
    $responseCode = 200;
    $subscriptionMode = 'message';
    $success = false;

    Span::init('realtime.open');
    Span::add('realtime.connection.id', $connection);
    Span::add('realtime.inbound_bytes', $rawSize);
    if (!empty($request->getOrigin())) {
        Span::add('realtime.origin', $request->getOrigin());
    }

    $error = null;
    try {
        /** @var Document $project */
        $project = $connectionContainer->get('project');
        $authorization = $connectionContainer->get('authorization');

        /*
         *  Project Check
         */
        if (empty($project->getId())) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, 'Missing or unknown project ID');
        }

        $projectRegion = $project->getAttribute('region', '');
        $currentRegion = System::getEnv('_APP_REGION', 'default');
        if (!empty($projectRegion) && $projectRegion !== $currentRegion) {
            throw new AppwriteException(AppwriteException::GENERAL_ACCESS_FORBIDDEN, 'Project is not accessible in this region. Please make sure you are using the correct endpoint');
        }

        $timelimit = $connectionContainer->get('timelimit');
        $user = $connectionContainer->get('user'); /** @var User $user */
        $impersonatorUser = $connectionContainer->get('impersonatorUser'); /** @var Document $impersonatorUser */
        $targetUser = $connectionContainer->get('targetUser'); /** @var User $targetUser */
        $session = $connectionContainer->get('session'); /** @var ?Document $session */
        $jwtExpire = $connectionContainer->get('jwtExpire'); /** @var ?int $jwtExpire */
        if (!$impersonatorUser->isEmpty()) {
            // As over HTTP: impersonating needs a session to count factors on, and a blocked user cannot be impersonated.
            if ($session === null || !$user->sessionFactorsMet($session->getId())) {
                throw new Exception(Exception::USER_MORE_FACTORS_REQUIRED);
            }
            if ($targetUser->getAttribute('status') === false) {
                throw new Exception(Exception::USER_BLOCKED);
            }
            getConsoleDB()->setMetadata('user', $targetUser->getId());
            getProjectDB($project)->setMetadata('user', $targetUser->getId());
        }
        $logUser = $user;

        // As over HTTP, admin mode needs project access and grants admin roles, never console identity roles.
        $adminRoles = null;
        $admin = null;
        if ($connectionContainer->get('mode') === APP_MODE_ADMIN && $project->getId() !== 'console' && !$targetUser->isEmpty()) {
            $membershipRoles = $targetUser->getMembershipRoles($project->getAttribute('teamId', ''));

            if (empty($membershipRoles)) {
                throw new AppwriteException(AppwriteException::USER_UNAUTHORIZED);
            }

            $projectAuthorization = new Authorization();
            foreach ($targetUser->getRoles($projectAuthorization) as $role) {
                $projectAuthorization->addRole($role);
            }
            if (!$projectAuthorization->isValid(new Input(PermissionType::Read, $project->getPermissionsByType(PermissionType::Read)))) {
                throw new AppwriteException(AppwriteException::PROJECT_NOT_FOUND);
            }

            $adminRoles = User::getOrganizationRoles($membershipRoles, $project->getId(), Config::getParam('roles', []));
            // Console events about this user re-check the access, as they are not published to this project.
            $admin = [
                'userId' => $targetUser->getId(),
                'teamId' => $project->getAttribute('teamId', ''),
                'roles' => $membershipRoles,
            ];

            foreach ($adminRoles as $role) {
                $authorization->addRole($role);
            }
        }

        $apis = $project->getAttribute('apis', []);
        // Websocket is what to check, but realtime is checked too for backwards compatibility
        $websocketEnabled = $apis['websocket'] ?? $apis['realtime'] ?? true;
        $effectiveUser = $impersonatorUser->isEmpty() ? $user : $targetUser;
        if (
            !$websocketEnabled
            && !($effectiveUser->isPrivileged($authorization->getRoles()) || $effectiveUser->isKey($authorization->getRoles()))
        ) {
            throw new AppwriteException(AppwriteException::GENERAL_API_DISABLED);
        }

        /*
         * Abuse Check
         *
         * Abuse limits are connecting 128 times per minute and ip address.
         */
        $isRateLimited = $timelimit('url:{url},ip:{ip}', 128, 60, function (TimeLimit $timeLimit) use ($request): bool {
            return System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'enabled' && $timeLimit->withParams(['{ip}' => $request->getIP(), '{url}' => '/v1/realtime'])->check()->limited;
        });

        if ($isRateLimited) {
            throw new Exception(Exception::REALTIME_TOO_MANY_MESSAGES, 'Too many requests');
        }

        checkForFirewall($connectionContainer);

        $usage->add([
            METRIC_REALTIME_INBOUND => $rawSize,
        ], $project->getId());

        /*
         * Validate Client Domain - Check to avoid CSRF attack.
         * Adding Appwrite API domains to allow XDOMAIN communication.
         * Skip this check for non-web platforms which are not required to send an origin header.
         */
        $origin = $request->getOrigin();
        $originValidator = $connectionContainer->get('originValidator');

        if (!empty($origin) && !$originValidator->isValid($origin)) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, $originValidator->getDescription());
        }

        $roles = $adminRoles ?? $targetUser->getRoles($authorization);
        // A console user is no user of this project.
        $subscriberId = $adminRoles === null ? $targetUser->getId() : '';

        // The session this connection was opened with. An impersonated connection runs
        // on the impersonator's session, which is not one of the target user's, so it
        // is bound to the impersonator instead and ends with that user's session.
        $sessionId = $impersonatorUser->isEmpty() ? $session?->getId() : null;
        $impersonator = $impersonatorUser->isEmpty() ? null : [
            'projectId' => $impersonatorUser->getAttribute('projectId'),
            'userId' => $impersonatorUser->getId(),
            'sessionId' => $session->getId(),
        ];
        // Impersonated or not, the connection lasts only as long as the session it runs on.
        $expire = $session !== null ? $user->getSessionExpiry($session->getId()) : null;

        // The lookups above can yield, so a socket closed meanwhile is never counted.
        if (!$adapter->getNative()->isEstablished($connection)) {
            $success = true;
            return;
        }
        // Many people can share one IP, so guests get a higher limit than a single user.
        $isGuest = $targetUser->getId() === '';
        $owner = $isGuest ? Realtime::getGuestOwner($request->getIP()) : $targetUser->getId();
        $limit = $isGuest ? APP_LIMIT_REALTIME_GUEST_CONNECTIONS : APP_LIMIT_REALTIME_CONNECTIONS;
        if (!$realtime->addConnection($connection, $project->getId(), $owner, $limit)) {
            throw new Exception(Exception::REALTIME_TOO_MANY_CONNECTIONS, 'Too many open connections. Close an existing connection and try again.');
        }

        $plan = $connectionContainer->get('plan');
        $limits = [
            'subscriptions' => (int) ($plan['realtimeSubscriptions'] ?? APP_LIMIT_REALTIME_SUBSCRIPTIONS),
            'channels' => (int) ($plan['realtimeChannels'] ?? APP_LIMIT_REALTIME_CHANNELS),
            'queries' => (int) ($plan['realtimeQueries'] ?? APP_LIMIT_REALTIME_QUERIES),
        ];

        $requestedChannels = $request->getQuery('channels', []);
        if (!\is_array($requestedChannels)) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, 'channels is not a valid array.');
        }
        if (\count($requestedChannels) > $limits['channels']) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, 'channels must contain at most ' . $limits['channels'] . ' channels.');
        }
        foreach ($requestedChannels as $channel) {
            if (!\is_string($channel)) {
                throw new Exception(Exception::REALTIME_POLICY_VIOLATION, 'channels must contain only strings.');
            }
        }

        $channels = Realtime::convertChannels($requestedChannels, $subscriberId);
        $channelCount = \count($channels);

        $updateStats = static function (string $projectId, ?string $teamId) use ($register, $stats, $usage): void {
            $register->get('telemetry.connectionCounter')->add(1);
            $register->get('telemetry.workerClientCounter')->add(1, $register->get('telemetry.workerAttributes'));
            $register->get('telemetry.connectionCreatedCounter')->add(1);

            $stats->set($projectId, [
                'projectId' => $projectId,
                'teamId' => $teamId
            ]);
            $stats->incr($projectId, 'connections');
            $stats->incr($projectId, 'connectionsTotal');

            $usage->add([
                METRIC_REALTIME_CONNECTIONS => 1,
            ], $projectId);
        };

        /**
         * Channels Check
         */
        if (empty($channels)) {
            // in case of message based 'subscribe' channels will be empty at first and only projectId and roles will be available
            $sanitizedUser = empty($targetUser->getId()) ? null : $response->output($targetUser, Response::MODEL_ACCOUNT);
            $connectedPayloadJson = json_encode([
                'type' => 'connected',
                'data' => [
                    'channels' => [],
                    'subscriptions' => [],
                    'user' => $sanitizedUser
                ]
            ]);

            // Send `connected` before subscribe()/updateStats(). Those steps put the
            // connection in the in-memory delivery tree and then hit the platform DB
            // / usage queue (coroutine yields). A pub/sub event delivered in that
            // window would otherwise become the client's first websocket frame.
            $server->send([$connection], $connectedPayloadJson);
            $outboundBytes += \strlen($connectedPayloadJson);

            $realtime->subscribe($project->getId(), $connection, '', $roles, [], [], $subscriberId);
            $realtime->connections[$connection]['authorization'] = $authorization;
            $realtime->connections[$connection]['impersonatedUserId'] = $impersonatorUser->isEmpty() ? null : $targetUser->getId();
            $realtime->connections[$connection]['sessionId'] = $sessionId;
            $realtime->connections[$connection]['impersonator'] = $impersonator;
            $realtime->connections[$connection]['admin'] = $admin;
            $realtime->connections[$connection]['expire'] = $expire;
            $realtime->connections[$connection]['jwtExpire'] = $jwtExpire;
            $realtime->connections[$connection]['limits'] = $limits;
            $updateStats($project->getId(), $project->getAttribute('teamId'));
            $usage->add([
                METRIC_REALTIME_OUTBOUND => \strlen($connectedPayloadJson),
            ], $project->getId());
            $subscriptionMode = 'message';
            $success = true;
            return;
        }

        $names = array_keys($channels);
        $subscriptionMode = 'url';

        if ($isGuest && ($project->getAttribute('auths', [])['realtimeGuests'] ?? false)) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, 'This project does not allow guests to subscribe. Sign in first.');
        }

        try {
            $subscriptions = Realtime::constructSubscriptions(
                $names,
                fn ($channel) => $request->getQuery($channel, null),
                $limits['subscriptions'],
                $limits['channels'],
                $limits['queries'],
            );
        } catch (QueryException $e) {
            throw new Exception(Exception::REALTIME_POLICY_VIOLATION, $e->getMessage());
        }

        $sanitizedUser = empty($targetUser->getId()) ? null : $response->output($targetUser, Response::MODEL_ACCOUNT);

        $mapping = [];
        $prepared = [];
        foreach ($subscriptions as $index => $subscription) {
            $subscriptionId = Id::unique();
            $mapping[$index] = $subscriptionId;
            $prepared[] = [$subscriptionId, $subscription];
        }

        $connectedPayloadJson = json_encode([
            'type' => 'connected',
            'data' => [
                'channels' => $names,
                'subscriptions' => $mapping,
                'user' => $sanitizedUser
            ]
        ]);

        // Handshake first: URL channels subscribe the connection into the delivery
        // tree before `connected` is sent, and updateStats() yields on DB/queue I/O.
        // Concurrent events (especially on the shared console `presences` channel)
        // can then race ahead of the handshake frame.
        $server->send([$connection], $connectedPayloadJson);
        $outboundBytes += \strlen($connectedPayloadJson);

        foreach ($prepared as [$subscriptionId, $subscription]) {
            $realtime->subscribe(
                $project->getId(),
                $connection,
                $subscriptionId,
                $roles,
                $subscription['channels'],
                $subscription['queries'],
                $subscriberId
            );
        }

        $realtime->connections[$connection]['authorization'] = $authorization;
        $realtime->connections[$connection]['impersonatedUserId'] = $impersonatorUser->isEmpty() ? null : $targetUser->getId();
        $realtime->connections[$connection]['sessionId'] = $sessionId;
        $realtime->connections[$connection]['impersonator'] = $impersonator;
        $realtime->connections[$connection]['admin'] = $admin;
        $realtime->connections[$connection]['expire'] = $expire;
        $realtime->connections[$connection]['jwtExpire'] = $jwtExpire;
        $realtime->connections[$connection]['limits'] = $limits;
        $updateStats($project->getId(), $project->getAttribute('teamId'));

        $subscriptionCount = \count($subscriptions);
        if (!empty($subscriptions)) {
            $register->get('telemetry.workerSubscriptionCounter')->add(\count($subscriptions), $register->get('telemetry.workerAttributes'));
        }

        $usage->add([
            METRIC_REALTIME_OUTBOUND => \strlen($connectedPayloadJson),
        ], $project->getId());
        $success = true;

    } catch (Throwable $th) {
        $error = $th;

        // Convert known Utopia DB exceptions to AppwriteException so isPublishable()
        // suppresses expected client errors (permission denied, query timeout) from Sentry.
        if ($th instanceof AuthorizationException) {
            $th = new AppwriteException(AppwriteException::USER_UNAUTHORIZED, previous: $th);
        } elseif ($th instanceof TimeoutException) {
            $th = new AppwriteException(AppwriteException::DATABASE_TIMEOUT, previous: $th);
        }

        $error = $th;

        // Handle SQL error code is 'HY000'
        $code = $th->getCode();
        if (!\is_int($code)) {
            $code = 500;
        }
        $responseCode = $code;

        $message = $th->getMessage();

        // sanitize 0 && 5xx errors; realtime errors carry WebSocket close codes (1003, 1008, 1013) meant for the client
        $realtimeError = $th instanceof AppwriteException && \in_array($th->getType(), [
            AppwriteException::REALTIME_MESSAGE_FORMAT_INVALID,
            AppwriteException::REALTIME_POLICY_VIOLATION,
            AppwriteException::REALTIME_TOO_MANY_MESSAGES,
            AppwriteException::REALTIME_TOO_MANY_CONNECTIONS,
        ], true);
        if (($code === 0 || $code >= 500) && !$realtimeError && System::getEnv('_APP_ENV', 'production') !== 'development') {
            $message = 'Error: Server Error';
        }

        $response = [
            'type' => 'error',
            'data' => [
                'code' => $code,
                'message' => $message
            ]
        ];

        $responsePayloadJson = json_encode($response);
        $server->send([$connection], $responsePayloadJson);
        $outboundBytes += \strlen($responsePayloadJson);
        $realtime->markClosing($connection);
        $server->close($connection, $code);

        if (System::getEnv('_APP_ENV', 'production') === 'development') {
            Console::error('[Error] Connection Error');
            Console::error('[Error] Code: ' . $response['data']['code']);
            Console::error('[Error] Message: ' . $response['data']['message']);
        }
    } finally {
        Span::add('realtime.success', $success);
        Span::add('realtime.response_code', $responseCode);
        Span::add('realtime.subscription_mode', $subscriptionMode);
        Span::add('realtime.channel_count', $channelCount);
        Span::add('realtime.subscription_count', $subscriptionCount);
        Span::add('realtime.outbound_bytes', $outboundBytes);
        if (!empty($project?->getId())) {
            Span::add('project.id', $project->getId());
        }
        if (!empty($logUser?->getId())) {
            Span::add('user.id', $logUser->getId());
        }
        Span::current()?->finish(error: $error);
    }
});

$server->onMessage(function (int $connection, string $message) use ($container, $server, $realtime, $containerId, $register, $presenceState, $bootCleanupFinished, $bootDeadline, $messageDispatcher, $eventTailRegistry, $usage, $unauthorized, $unauthorizedPayloadJson) {
    $project = null;
    $authorization = null;
    $projectId = $realtime->connections[$connection]['projectId'] ?? null;
    $rawSize = \strlen($message);
    $messageType = 'invalid';
    $outboundBytes = 0;
    $responseCode = 200;
    $success = false;

    Span::init('realtime.message');
    Span::add('realtime.connection.id', $connection);
    Span::add('realtime.inbound_bytes', $rawSize);
    Span::add('realtime.container.id', $containerId);

    $error = null;
    try {
        if (System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'enabled') {
            $isRateLimited = $container->get('timelimit')(
                'project:{project},container:{container},connection:{connection}',
                APP_LIMIT_REALTIME_MESSAGES,
                60,
                fn (TimeLimit $timeLimit): bool => $timeLimit
                    ->withParams([
                        '{project}' => (string) $projectId,
                        '{container}' => (string) $containerId,
                        '{connection}' => (string) $connection,
                    ])
                    ->check()
                    ->limited,
            );

            if ($isRateLimited) {
                throw new Exception(Exception::REALTIME_TOO_MANY_MESSAGES);
            }
        }

        $response = new Response(new SwooleResponse());

        // Build a fresh Authorization per message. The connection-scoped instance is shared
        // across coroutines, and `Authorization::skip()` toggles instance state — concurrent
        // messages on the same connection (e.g. `authentication` + `presence` sent back-to-back)
        // would interleave skip/restore and leak permission checks into supposedly-skipped lookups.
        $authorization = new Authorization();
        $connectionAuthorization = $realtime->connections[$connection]['authorization'] ?? null;
        if ($connectionAuthorization !== null) {
            foreach ($connectionAuthorization->getRoles() as $role) {
                $authorization->addRole($role);
            }
        }
        $connectionRoles = $realtime->connections[$connection]['roles'] ?? [];
        foreach ($connectionRoles as $role) {
            if ($authorization->hasRole($role)) {
                continue;
            }
            $authorization->addRole($role);
        }

        $impersonatedUserId = $realtime->connections[$connection]['impersonatedUserId'] ?? null;

        $database = getConsoleDB();
        $database->setAuthorization($authorization);
        if ($impersonatedUserId !== null) {
            $database->setMetadata('user', $impersonatedUserId);
        }

        if (!empty($projectId) && $projectId !== 'console') {
            // Negative-cache race: if any prior code path queried projects:$projectId
            // before this project existed (e.g. a router probe during connection
            // setup), the Database's shared cache may hold an empty result. Try the
            // cached read first, and only purge/retry when the first lookup reports
            // not-found so the shared cache remains effective for normal traffic.
            try {
                $project = $authorization->skip(fn () => $database->getDocument('projects', $projectId));
            } catch (AppwriteException $e) {
                if ($e->getCode() !== 404) {
                    throw $e;
                }

                $database->purgeCachedDocument('projects', $projectId);
                $project = $authorization->skip(fn () => $database->getDocument('projects', $projectId));
            }

            $database = getProjectDB($project);
            $database->setAuthorization($authorization);
            if ($impersonatedUserId !== null) {
                $database->setMetadata('user', $impersonatedUserId);
            }
        } else {
            $project = null;
        }

        if ($project !== null) {
            checkForProjectUsage($project);
        }

        // Record realtime inbound bytes for this project
        // not making this a part of the dispatcher as we need to get the inbound bytes as well even if we dont enter the dispatcher
        if ($project !== null && !$project->isEmpty()) {
            $usage->add([
                METRIC_REALTIME_INBOUND => $rawSize,
            ], $project->getId());
        }

        $message = json_decode($message, true);

        if (is_null($message) || (!array_key_exists('type', $message) && !array_key_exists('data', $message))) {
            throw new Exception(Exception::REALTIME_MESSAGE_FORMAT_INVALID, 'Message format is not valid.');
        }

        $messageType = $message['type'] ?? 'invalid';

        if (!\is_scalar($messageType)) {
            throw new Exception(Exception::REALTIME_MESSAGE_FORMAT_INVALID, 'Message type is not valid.');
        }

        // Expiry fires no event, so it is checked on every message too, as the HTTP API
        // checks every request. Only `authentication` goes through: it replaces the
        // expired credentials with a session's.
        if ($messageType !== 'authentication' && $realtime->isExpired($connection, \time())) {
            $responseCode = $unauthorized->getCode();
            $realtime->markClosing($connection);
            $server->send([$connection], $unauthorizedPayloadJson);
            $server->close($connection, $unauthorized->getCode());
            $outboundBytes += \strlen($unauthorizedPayloadJson);
            return;
        }

        // Child of the global container: per-message values like $connection and $project
        // live on this scope so concurrent message coroutines don't clobber each other,
        // while globally-registered services (pools, ...) remain reachable via the parent.
        $messageContainer = new Container($container);
        $messageContainer->set('connectionId', fn () => $connection);
        $messageContainer->set('server', fn () => $server);
        $messageContainer->set('realtime', fn () => $realtime);
        $messageContainer->set('register', fn () => $register);
        $messageContainer->set('response', fn () => $response);
        $messageContainer->set('presenceState', fn () => $presenceState);
        $messageContainer->set('bootCleanupFinished', fn () => $bootCleanupFinished);
        $messageContainer->set('bootDeadline', fn () => $bootDeadline);
        $messageContainer->set('database', fn () => $database);
        $messageContainer->set('authorization', fn () => $authorization);
        $messageContainer->set('project', fn () => $project);
        $messageContainer->set('projectId', fn () => $projectId);
        $messageContainer->set('queueForEvents', fn () => getQueueForEvents());
        $messageContainer->set('queueForRealtime', fn () => getQueueForRealtime());
        $messageContainer->set('eventTailRegistry', fn () => $eventTailRegistry);
        $messageContainer->set('dbForConsole', fn () => getConsoleDB());

        $responsePayload = $messageDispatcher->dispatch($messageContainer, $message);

        if ($responsePayload !== null) {
            $responseJson = json_encode($responsePayload);
            if ($responseJson === false) {
                throw new \RuntimeException(
                    'Failed to encode realtime response payload: ' . json_last_error_msg()
                );
            }

            $server->send([$connection], $responseJson);
            $bytes = \strlen($responseJson);
            $outboundBytes += $bytes;

            if ($project !== null && !$project->isEmpty()) {
                $usage->add([
                    METRIC_REALTIME_OUTBOUND => $bytes,
                    METRIC_REALTIME_CONNECTIONS_MESSAGES_SENT => 1,
                ], $project->getId());
            }
        }

        $success = true;
    } catch (Throwable $th) {
        $error = $th;

        // Convert known Utopia DB exceptions to AppwriteException so isPublishable()
        // suppresses expected client errors (permission denied, query timeout) from Sentry.
        if ($th instanceof AuthorizationException) {
            $th = new AppwriteException(AppwriteException::USER_UNAUTHORIZED, previous: $th);
        } elseif ($th instanceof TimeoutException) {
            $th = new AppwriteException(AppwriteException::DATABASE_TIMEOUT, previous: $th);
        }

        $error = $th;
        $code = $th->getCode();
        if (!is_int($code)) {
            $code = 500;
        }
        $responseCode = $code;

        $message = $th->getMessage();

        // sanitize 0 && 5xx errors; realtime errors carry WebSocket close codes (1003, 1008, 1013) meant for the client
        $realtimeError = $th instanceof AppwriteException && \in_array($th->getType(), [
            AppwriteException::REALTIME_MESSAGE_FORMAT_INVALID,
            AppwriteException::REALTIME_POLICY_VIOLATION,
            AppwriteException::REALTIME_TOO_MANY_MESSAGES,
            AppwriteException::REALTIME_TOO_MANY_CONNECTIONS,
        ], true);
        if (($code === 0 || $code >= 500) && !$realtimeError && System::getEnv('_APP_ENV', 'production') !== 'development') {
            $message = 'Error: Server Error';
        }

        $response = [
            'type' => 'error',
            'data' => [
                'code' => $code,
                'message' => $message
            ]
        ];

        $responsePayloadJson = json_encode($response);
        $server->send([$connection], $responsePayloadJson);
        $outboundBytes += \strlen($responsePayloadJson);

        if (\in_array($th->getCode(), [1008, 1013], true)) {
            $realtime->markClosing($connection);
            $server->close($connection, $th->getCode());
        }
    } finally {
        Span::add('realtime.success', $success);
        Span::add('realtime.response_code', $responseCode);
        Span::add('realtime.outbound_bytes', $outboundBytes);
        Span::add('project.id', $project?->getId() ?? $projectId);
        Span::add('user.id', $realtime->connections[$connection]['userId'] ?? null);
        Span::add('realtime.message_type', $messageType);
        Span::current()?->finish(error: $error);
    }
});

$server->onClose(function (int $connection) use ($realtime, $stats, $register, $container, $presenceState, $eventTailRegistry, $usage) {
    $projectId = null;
    $userId = null;
    $subscriptionsBeforeClose = 0;
    $success = false;

    Span::init('realtime.close');
    Span::add('realtime.connection.id', $connection);

    if (array_key_exists($connection, $realtime->connections)) {
        $projectId = $realtime->connections[$connection]['projectId'] ?? null;
        $userId = $realtime->connections[$connection]['userId'] ?? null;
    }

    try {
        if (array_key_exists($connection, $realtime->connections)) {
            // These decrements are symmetric with the increments in updateStats (onOpen),
            // which run when the connection enters $realtime->connections — the same gate as the
            // array_key_exists check above. The connectionsTotal stat is keyed by project, so it's
            // additionally guarded: a connection can exist without a stored projectId (e.g. only an
            // authorization entry left after an orphaning re-subscribe).
            $register->get('telemetry.connectionCounter')->add(-1);
            $register->get('telemetry.workerClientCounter')->add(-1, $register->get('telemetry.workerAttributes'));
            if (!empty($projectId)) {
                $stats->decr($projectId, 'connectionsTotal');
            }
            $subscriptionsBeforeClose = \count($realtime->getSubscriptionMetadata($connection));
            if ($subscriptionsBeforeClose > 0) {
                $register->get('telemetry.workerSubscriptionCounter')->add(-$subscriptionsBeforeClose, $register->get('telemetry.workerAttributes'));
            }

            $hold = $realtime->connections[$connection]['presence'] ?? null;
            if ($hold !== null) {
                $holdProjectId = (string) ($hold['projectId'] ?? '');
                $holdUserId = (string) ($hold['userId'] ?? '');
                $holdSequence = (string) ($hold['sequence'] ?? '');
                $closedAt = DateTime::now();

                // This socket gives up its hold; the row is deleted and offline announced at zero.
                if ($holdProjectId !== '' && $holdProjectId !== 'console' && $holdUserId !== '') {
                    go(function () use ($holdProjectId, $holdUserId, $holdSequence, $closedAt, $container, $presenceState): void {
                        Span::init('realtime.close.presenceCleanup');
                        Span::add('project.id', $holdProjectId);
                        Span::add('user.id', $holdUserId);

                        try {
                            $dbForPlatform = getConsoleDB();
                            $project = $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->getDocument('projects', $holdProjectId));
                            if ($project->isEmpty()) {
                                return;
                            }

                            $dbForProject = getProjectDB($project);
                            $deleted = $presenceState->releaseConnectionForUser($dbForProject, $holdUserId, $holdSequence, $closedAt);
                            if ($deleted === null) {
                                return;
                            }

                            /** @var UsagePublisher $publisherForUsage */
                            $publisherForUsage = $container->get('publisherForUsage');
                            $presenceState->triggerPresenceDeleted($dbForProject, $project, $holdUserId, $deleted, $publisherForUsage, getQueueForEvents(), getQueueForRealtime());
                        } catch (Throwable $th) {
                            Span::current()?->setError($th);
                        } finally {
                            Span::current()?->finish();
                        }
                    });
                }
            }

            if (!empty($projectId)) {
                $usage->add([
                    METRIC_REALTIME_CONNECTIONS => -1,
                ], $projectId);
            }
        }
        $success = true;
    } catch (\Throwable $th) {
        // Log only; do not rethrow. If we let this bubble, Swoole dumps full coroutine
        // backtraces and unsubscribe() below would never run (connection cleanup would fail).
        Console::error('Realtime onClose error: ' . $th->getMessage());
        Span::current()?->setError($th);
    } finally {
        try {
            $realtime->unsubscribe($connection);
        } catch (\Throwable $th) {
            Console::error('Realtime onClose unsubscribe error: ' . $th->getMessage());
            Span::current()?->setError($th);
        }

        try {
            $eventTailRegistry->removeConnection($connection);
        } catch (\Throwable $th) {
            Console::error('Realtime onClose tail cleanup error: ' . $th->getMessage());
            Span::current()?->setError($th);
        }

        $realtime->removeConnection($connection);

        Span::add('realtime.success', $success);
        if (!empty($projectId)) {
            Span::add('project.id', $projectId);
        }
        if (!empty($userId)) {
            Span::add('user.id', $userId);
        }
        Span::add('realtime.subscriptions_before_close', $subscriptionsBeforeClose);
        Span::current()?->finish();
    }

    Console::info('Connection close: ' . $connection);
});

$server->start();
