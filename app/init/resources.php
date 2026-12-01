<?php

use Appwrite\Autogravity\Client as AutogravityClient;
use Appwrite\Autogravity\Detector as AutogravityDetector;
use Appwrite\Certificates\Certificates;
use Appwrite\Database\Factory as DatabaseFactory;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Alert as AlertPublisher;
use Appwrite\Event\Publisher\Audit as AuditPublisher;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Event\Publisher\Certificate as CertificatePublisher;
use Appwrite\Event\Publisher\Database as DatabasePublisher;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\DistributionBuild as DistributionBuildPublisher;
use Appwrite\Event\Publisher\DistributionSubmission as DistributionSubmissionPublisher;
use Appwrite\Event\Publisher\Execution as ExecutionPublisher;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Jobs as JobsPublisher;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Maintenance as MaintenancePublisher;
use Appwrite\Event\Publisher\Messaging as MessagingPublisher;
use Appwrite\Event\Publisher\Migration as MigrationPublisher;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Publisher\Review as ReviewPublisher;
use Appwrite\Event\Publisher\Screenshot as ScreenshotPublisher;
use Appwrite\Event\Publisher\StatsResources as StatsResourcesPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Publisher\Video as VideoPublisher;
use Appwrite\Execution\Store as ExecutionStore;
use Appwrite\Exiftool\Client as ExiftoolClient;
use Appwrite\Geo\Client as GeoClient;
use Appwrite\Locking\Locks;
use Appwrite\Logs\Adapter\ClickHouse as LogsClickHouse;
use Appwrite\Logs\Logs;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Messaging\Provider as MessagingProvider;
use Appwrite\Messaging\PushService;
use Appwrite\Network\Validator\DeploymentHostname;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Storage\Config\StorageCacheControl;
use Appwrite\Platform\Modules\Videos\SegmentCache;
use Appwrite\PubSub\Adapter\Pool as PubSubPool;
use Appwrite\Screenshots\Client as ScreenshotsClient;
use Appwrite\Storage\Uploads;
use Appwrite\Usage\Connection as UsageConnection;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Vcs\Factory as VcsFactory;
use Appwrite\Vcs\InstallationRepositories;
use Appwrite\Vcs\InstallationTokens;
use Appwrite\Vcs\RepositoryWebhooks;
use Executor\Executor;
use OpenRuntimes\Orchestrator\Jobs;
use Psr\Http\Client\ClientInterface;
use Utopia\Abuse\Adapter\TimeLimit\Redis as TimeLimitRedis;
use Utopia\Cache\Cache;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Adapter\SwooleCoroutine\Client as SwooleClientAdapter;
use Utopia\Client\Client;
use Utopia\Client\Decorator\Retry;
use Utopia\Client\Destinations\IPRange;
use Utopia\Client\Destinations\PublicInternet;
use Utopia\Client\Pool as HttpClientPool;
use Utopia\Client\Psr18\StreamingClientInterface;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\DNS\Lookup\Recursive;
use Utopia\DSN\DSN;
use Utopia\Messaging\Adapter\SMS as SMSAdapter;
use Utopia\Pools\Adapter\Swoole as SwoolePoolAdapter;
use Utopia\Pools\Group;
use Utopia\Pools\Pool as Connections;
use Utopia\Queue\Broker\Pool as BrokerPool;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Queue\Queue;
use Utopia\Registry\Registry;
use Utopia\Storage\Device;
use Utopia\Storage\Device\AWS;
use Utopia\Storage\Device\Backblaze;
use Utopia\Storage\Device\DOSpaces;
use Utopia\Storage\Device\Linode;
use Utopia\Storage\Device\Local;
use Utopia\Storage\Device\S3;
use Utopia\Storage\Device\S3\RetryStrategy;
use Utopia\Storage\Device\Wasabi;
use Utopia\Storage\DeviceType;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;
use Utopia\Telemetry\Adapter\None as NoTelemetry;

global $register;
global $container;

$container = new Container();

$container->set('register', fn () => $register);

$container->set('hooks', fn ($register) => $register->get('hooks'), ['register']);

$container->set('console', fn () => new Project(Config::getParam('console')), []);

$container->set('platform', fn () => Config::getParam('platform', []), []);

$container->set('localeCodes', fn () => array_map(fn ($locale) => $locale['code'], Config::getParam('locale-codes', [])));

$container->set('executor', fn () => new Executor(), []);

// Clients for destinations a user chose. Each connection, redirects included, is checked on the
// address it actually reaches: public addresses only, plus the private or reserved ranges this
// container's _APP_ALLOWED_INTERNAL_ADDRESSES lists (empty by default; the dev stack lists its
// own network). A malformed range throws rather than being skipped. Shared per process: without
// connection reuse every request opens its own handle, and each with*() returns a copy.
// The size cap applies to the decoded body too: the adapter aborts the transfer once the decoded
// bytes pass it, so a small compressed response cannot expand past it in memory.
$container->set('clientForOAuth2', fn () => new Client(new CurlAdapter(options: [
    \CURLOPT_MAXFILESIZE_LARGE => APP_STORAGE_READ_BUFFER,
]), new PublicInternet(
    ...\array_map(
        fn (string $range) => new IPRange($range),
        \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_ALLOWED_INTERNAL_ADDRESSES', '')))),
    )
)), []);
$container->set('clientForWebhooks', fn () => new Client(new CurlAdapter(options: [
    \CURLOPT_MAXFILESIZE_LARGE => APP_STORAGE_READ_BUFFER,
]), new PublicInternet(
    ...\array_map(
        fn (string $range) => new IPRange($range),
        \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_ALLOWED_INTERNAL_ADDRESSES', '')))),
    )
)), []);
$container->set('clientForAvatars', fn () => (new Client(new CurlAdapter(options: [
    \CURLOPT_MAXFILESIZE_LARGE => APP_STORAGE_READ_BUFFER,
]), new PublicInternet(
    ...\array_map(
        fn (string $range) => new IPRange($range),
        \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_ALLOWED_INTERNAL_ADDRESSES', '')))),
    )
)))->withConnectTimeout(5)->withTimeout(15), []);

// Checked before connecting, for hosts a request accepts. Resolves through _APP_DNS_EXTERNAL,
// falling back to _APP_DNS, never the container's own resolver.
$container->set('publicHostname', function () {
    $servers = \array_values(\array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_DNS_EXTERNAL', System::getEnv('_APP_DNS', '8.8.8.8'))))));

    $publicInternet = new PublicInternet(...\array_map(
        fn (string $range) => new IPRange($range),
        \array_filter(\array_map('trim', \explode(',', System::getEnv('_APP_ALLOWED_INTERNAL_ADDRESSES', '')))),
    ));

    return new PublicHostname($publicInternet, new Recursive($servers));
}, []);

$container->set('publicURL', fn (PublicHostname $publicHostname) => new PublicURL($publicHostname), ['publicHostname']);

$container->set('deploymentHostname', fn () => new DeploymentHostname(
    System::getEnv('_APP_DOMAIN', ''),
    System::getEnv('_APP_MIGRATION_HOST', ''),
), []);

$container->set('jobs', function () {
    $client = (new Client(new CurlAdapter()))
        ->withBearerAuth(System::getEnv('_APP_JOBS_SECRET', ''))
        ->withTimeout(30);

    // Keep the injection resolvable without _APP_JOBS_HOST and fail at call
    // time instead, so installs that never build stay bootable.
    $host = System::getEnv('_APP_JOBS_HOST', '');
    if ($host !== '') {
        $client = $client->withBaseUri($host);
    }

    return new Jobs($client);
}, []);

$container->set('jobsForDistribution', function () {
    $client = (new Client(new CurlAdapter()))
        ->withBearerAuth(System::getEnv('_APP_DISTRIBUTION_JOBS_SECRET', '') ?: System::getEnv('_APP_JOBS_SECRET', ''))
        ->withTimeout(30);

    $host = System::getEnv('_APP_DISTRIBUTION_JOBS_HOST', '') ?: System::getEnv('_APP_JOBS_HOST', '');
    if ($host !== '') {
        $client = $client->withBaseUri($host);
    }

    return new Jobs($client);
}, []);

$container->set('jobsForDistributionSigning', function () {
    $client = (new Client(new CurlAdapter()))
        ->withBearerAuth(System::getEnv('_APP_DISTRIBUTION_SIGNING_JOBS_SECRET', '') ?: System::getEnv('_APP_DISTRIBUTION_JOBS_SECRET', '') ?: System::getEnv('_APP_JOBS_SECRET', ''))
        ->withTimeout(30);

    $host = System::getEnv('_APP_DISTRIBUTION_SIGNING_JOBS_HOST', '') ?: System::getEnv('_APP_DISTRIBUTION_JOBS_HOST', '') ?: System::getEnv('_APP_JOBS_HOST', '');
    if ($host !== '') {
        $client = $client->withBaseUri($host);
    }

    return new Jobs($client);
}, []);

$container->set('screenshots', function () {
    $client = (new Client(new CurlAdapter()))
        ->withBaseUri(System::getEnv('_APP_BROWSER_HOST', 'http://appwrite-browser:3000/v1'))
        ->withTimeout((int) System::getEnv('_APP_SITES_TIMEOUT', 60));

    return new ScreenshotsClient($client);
}, []);

$container->set('autogravity', function (Cache $cache) {
    $host = System::getEnv('_APP_AUTOGRAVITY_HOST', '');
    $client = $host === ''
        ? null
        : (new Client(new SwooleClientAdapter()))
            ->withBaseUri($host)
            ->withTimeout(30);

    return new AutogravityDetector($client === null ? null : new AutogravityClient($client), $cache);
}, ['cache']);

$container->set('exiftool', function () {
    $host = System::getEnv('_APP_EXIFTOOL_HOST', '');
    $client = $host === ''
        ? null
        : (new Client(new SwooleClientAdapter()))
            ->withBaseUri($host)
            ->withTimeout(30);

    return new ExiftoolClient($client);
}, []);

$container->set('telemetry', fn () => new NoTelemetry(), []);

/**
 * A malformed DSN is reported and read as unset rather than thrown: this resolves for every
 * messaging job, so one bad platform variable must not stop a project's push and email.
 */
$container->set('adapterForSMS', function (Telemetry $telemetry, PublicHostname $publicHostname): ?SMSAdapter {
    try {
        return (new MessagingProvider($telemetry, $publicHostname))->internalSMS();
    } catch (\Throwable $error) {
        Console::error('Ignoring _APP_SMS_PROVIDER: ' . $error->getMessage());
        return null;
    }
}, ['telemetry', 'publicHostname']);

$container->set('adaptersForPush', function (Telemetry $telemetry, PublicHostname $publicHostname): array {
    $adapters = [];
    foreach (PushService::cases() as $service) {
        try {
            $adapter = (new MessagingProvider($telemetry, $publicHostname))->internalPush($service);
        } catch (\Throwable $error) {
            Console::error('Ignoring ' . $service->variable() . ': ' . $error->getMessage());
            continue;
        }
        if ($adapter !== null) {
            $adapters[$service->value] = $adapter;
        }
    }

    return $adapters;
}, ['telemetry', 'publicHostname']);

$container->set('authorization', fn () => new Authorization(), []);

$container->set('publisher', fn (Group $pools) => new BrokerPool(publisher: $pools->get('publisher')), ['pools']);

$container->set('mqtt', fn (Group $pools, Telemetry $telemetry): Mqtt => new Mqtt($telemetry, new PubSubPool($pools->get('pubsub'))), ['pools', 'telemetry']);

$container->set('publisherForAudits', fn (Publisher $publisher) => new AuditPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_AUDITS_QUEUE_NAME', Event::AUDITS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForCertificates', fn (Publisher $publisher) => new CertificatePublisher(
    $publisher,
    new Queue(System::getEnv('_APP_CERTIFICATES_QUEUE_NAME', Event::CERTIFICATES_QUEUE_NAME))
), ['publisher']);

$container->set('certificateIssuer', fn () => new Certificates(
    System::getEnv('_APP_EDITION', 'self-hosted'),
    System::getEnv('_APP_ROUTER_AUTO_CERTIFICATES', 'enabled'),
), []);

$container->set('publisherForScreenshots', fn (Publisher $publisher) => new ScreenshotPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_SCREENSHOTS_QUEUE_NAME', Event::SCREENSHOTS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForVideos', fn (Publisher $publisher) => new VideoPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_VIDEOS_QUEUE_NAME', Event::VIDEOS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForDistributionBuilds', fn (Publisher $publisher) => new DistributionBuildPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_DISTRIBUTION_BUILDS_QUEUE_NAME', Event::DISTRIBUTION_BUILDS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForDistributionSubmissions', fn (Publisher $publisher) => new DistributionSubmissionPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_DISTRIBUTION_SUBMISSIONS_QUEUE_NAME', Event::DISTRIBUTION_SUBMISSIONS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForUsage', fn (Publisher $publisher) => new UsagePublisher(
    $publisher,
    new Queue(System::getEnv('_APP_STATS_USAGE_QUEUE_NAME', Event::STATS_USAGE_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForExecutions', fn (Publisher $publisher) => new ExecutionPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_EXECUTIONS_QUEUE_NAME', Event::EXECUTIONS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForFunctions', fn (Publisher $publisher) => new FunctionPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_FUNCTIONS_QUEUE_NAME', Event::FUNCTIONS_QUEUE_NAME), 'utopia-queue', Event::FUNCTIONS_QUEUE_TTL)
), ['publisher']);

$container->set('publisherForMigrations', fn (Publisher $publisher) => new MigrationPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_MIGRATIONS_QUEUE_NAME', Event::MIGRATIONS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForStatsResources', fn (Publisher $publisher) => new StatsResourcesPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_STATS_RESOURCES_QUEUE_NAME', Event::STATS_RESOURCES_QUEUE_NAME))
), ['publisher']);

$container->set('usageConnection', function () {
    $client = new HttpClientPool(new Connections(
        new SwoolePoolAdapter(),
        'usage',
        max(1, (int) System::getEnv('_APP_POOL_SIZE_USAGE', 2)),
        fn () => new Client((new SwooleClientAdapter())->withConnectionReuse()),
        timeout: 3.0,
    ));

    $password = System::getEnv('_APP_USAGE_PASS', '');
    $defaultConnection = $password === ''
        ? ''
        : 'http://appwrite:' . rawurlencode($password) . '@clickhouse:8123/appwrite';

    $connection = System::getEnv('_APP_CONNECTIONS_DB_USAGE', $defaultConnection);
    if ($connection === '') {
        $connection = $defaultConnection;
    }

    return new UsageConnection(
        enabled: System::getEnv('_APP_USAGE_STATS', 'enabled') !== 'disabled',
        dsn: $connection,
        client: $client,
        retention: (int) System::getEnv('_APP_MAINTENANCE_RETENTION_USAGE_TTL', 180),
    );
}, []);

$container->set('executionStore', function (): ExecutionStore {
    $client = new HttpClientPool(new Connections(
        new SwoolePoolAdapter(),
        'executions',
        max(1, (int) System::getEnv('_APP_POOL_SIZE_EXECUTIONS', 2)),
        fn () => new Client((new SwooleClientAdapter())->withConnectionReuse()),
        timeout: 3.0,
    ));

    $password = System::getEnv('_APP_USAGE_PASS', '');
    $defaultConnection = $password === ''
        ? ''
        : 'http://appwrite:' . rawurlencode($password) . '@clickhouse:8123/appwrite';
    $connection = System::getEnv(
        '_APP_CONNECTIONS_DB_EXECUTIONS',
        System::getEnv('_APP_CONNECTIONS_DB_USAGE', $defaultConnection)
    );
    if ($connection === '') {
        $connection = $defaultConnection;
    }

    return new ExecutionStore(
        dsn: $connection,
        client: $client,
        retention: (int) System::getEnv('_APP_MAINTENANCE_RETENTION_EXECUTION', 1209600),
    );
}, []);

$container->set('logs', function () {
    $client = new HttpClientPool(new Connections(
        new SwoolePoolAdapter(),
        'logs',
        max(1, (int) System::getEnv('_APP_POOL_SIZE_EXECUTIONS', 2)),
        fn () => new Client((new SwooleClientAdapter())->withConnectionReuse()),
        timeout: 3.0,
    ));

    $password = System::getEnv('_APP_USAGE_PASS', '');
    $defaultConnection = $password === ''
        ? ''
        : 'http://appwrite:' . rawurlencode($password) . '@clickhouse:8123/appwrite';
    $connection = System::getEnv(
        '_APP_CONNECTIONS_DB_EXECUTIONS',
        System::getEnv('_APP_CONNECTIONS_DB_USAGE', $defaultConnection)
    );
    if ($connection === '') {
        $connection = $defaultConnection;
    }

    return new Logs(new LogsClickHouse(
        dsn: $connection,
        client: $client,
        // Function and site runtime logs are what Alloy collects today.
        table: 'runtime_logs',
        retention: (int) System::getEnv('_APP_MAINTENANCE_RETENTION_EXECUTION', 1209600),
    ));
}, []);

$container->set('publisherForBuilds', fn (Publisher $publisher) => new BuildPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_BUILDS_QUEUE_NAME', Event::BUILDS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForJobs', fn (Publisher $publisher) => new JobsPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_JOBS_QUEUE_NAME', Event::JOBS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForReviews', fn (Publisher $publisher) => new ReviewPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_REVIEWS_QUEUE_NAME', Event::REVIEWS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForDatabase', fn (Publisher $publisher) => new DatabasePublisher(
    $publisher,
    new Queue(System::getEnv('_APP_DATABASE_QUEUE_NAME', Event::DATABASE_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForDeletes', fn (Publisher $publisher) => new DeletePublisher(
    $publisher,
    new Queue(System::getEnv('_APP_DELETE_QUEUE_NAME', Event::DELETE_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForMaintenance', fn (Publisher $publisher) => new MaintenancePublisher(
    $publisher,
    new Queue(System::getEnv('_APP_MAINTENANCE_QUEUE_NAME', Event::MAINTENANCE_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForMails', fn (Publisher $publisher) => new MailPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_MAILS_QUEUE_NAME', Event::MAILS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForMessaging', fn (Publisher $publisher) => new MessagingPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_MESSAGING_QUEUE_NAME', Event::MESSAGING_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForAlerts', fn (Publisher $publisher) => new AlertPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_ALERTS_QUEUE_NAME', Event::ALERTS_QUEUE_NAME))
), ['publisher']);

$container->set('publisherForNotifications', fn (Publisher $publisher) => new NotificationPublisher(
    $publisher,
    new Queue(System::getEnv('_APP_NOTIFICATIONS_QUEUE_NAME', Event::NOTIFICATIONS_QUEUE_NAME))
), ['publisher']);

$container->set('databaseFactory', fn (Registry $register, Group $pools, Cache $cache, Authorization $authorization) => $register->get('databaseFactory')(
    $pools,
    $cache,
    $authorization
), ['register', 'pools', 'cache', 'authorization']);

$container->set('dbForPlatform', fn (DatabaseFactory $databaseFactory) => $databaseFactory->platform(
    APP_DATABASE_TIMEOUT_MILLISECONDS_API,
    APP_DATABASE_QUERY_MAX_VALUES,
    ['host' => \gethostname(), 'project' => 'console']
), ['databaseFactory']);

$container->set('cache', function (Registry $register, Telemetry $telemetry) {
    $cache = $register->get('cache', fresh: true);
    $cache->setTelemetry($telemetry);

    return $cache;
}, ['register', 'telemetry']);

$container->set('cacheControlForStorage', fn () => fn (StorageCacheControl $config): string => \sprintf('private, max-age=%d', $config->maxAge));

// Cloud replaces this with a Fastly purge of the video Surrogate-Key.
// Self-hosted has no CDN in front of playback, so the default does nothing.
$container->set('purgeVideoSegmentCache', fn () => new SegmentCache());


$container->set('locks', fn (Group $pools) => Locks::using($pools), ['pools']);

$container->set('uploads', fn (Group $pools) => new Uploads(fn (callable $callback): mixed => $pools->get('lock')->use($callback)), ['pools']);

// The lease spans the callback; throwing from it makes the pool reconnect the socket.
$container->set('timelimit', fn (Group $pools) => fn (string $key, int $limit, int $seconds, callable $callback): mixed => $pools->get('abuse')->use(
    fn (\Redis $redis): mixed => $callback(new TimeLimitRedis($key, $limit, $seconds, $redis))
), ['pools']);

$container->set('deviceForLocal', fn (Telemetry $telemetry) => new Device\Telemetry($telemetry, new Local()), ['telemetry']);

function getDevice(string $root, string $connection = '', (ClientInterface&StreamingClientInterface)|null $client = null): Device
{
    $configuredDevice = DeviceType::tryFrom(strtolower(System::getEnv('_APP_STORAGE_DEVICE', DeviceType::Local->value))) ?? DeviceType::Local;
    $s3AccessKey = System::getEnv('_APP_STORAGE_S3_ACCESS_KEY', '');
    $s3AccessSecret = System::getEnv('_APP_STORAGE_S3_SECRET', '');
    $s3Region = System::getEnv('_APP_STORAGE_S3_REGION', '');
    $s3Bucket = System::getEnv('_APP_STORAGE_S3_BUCKET', '');
    $hasS3Configuration = $s3AccessKey !== '' && $s3AccessSecret !== '' && $s3Bucket !== '';

    // An explicit connection remains authoritative. Otherwise the generic S3
    // configuration takes precedence and the legacy internal DSN is a fallback.
    if ($connection === '' && (! \in_array($configuredDevice, [DeviceType::S3, DeviceType::AwsS3], true) || ! $hasS3Configuration)) {
        $connection = System::getEnv('_APP_CONNECTIONS_STORAGE', '');
    }

    $device = DeviceType::Local;
    $accessKey = '';
    $accessSecret = '';
    $bucket = '';
    $region = '';

    if (! empty($connection)) {
        try {
            $dsn = new DSN($connection);
            $device = DeviceType::tryFrom($dsn->getScheme()) ?? DeviceType::Local;
            $accessKey = $dsn->getUser() ?? '';
            $accessSecret = $dsn->getPassword() ?? '';
            $bucket = $dsn->getPath() ?? '';
            $region = $dsn->getParam('region');
        } catch (\Throwable $e) {
            Console::warning($e->getMessage() . 'Invalid DSN. Defaulting to Local device.');
        }
    } else {
        $device = $configuredDevice;
        $prefix = match ($device) {
            DeviceType::S3, DeviceType::AwsS3 => null,
            DeviceType::DoSpaces => 'DO_SPACES',
            DeviceType::Backblaze => 'BACKBLAZE',
            DeviceType::Linode => 'LINODE',
            DeviceType::Wasabi => 'WASABI',
            DeviceType::Local => null,
        };
        if ($device !== DeviceType::Local) {
            if ($prefix === null || $hasS3Configuration) {
                $accessKey = $s3AccessKey;
                $accessSecret = $s3AccessSecret;
                $region = $s3Region;
                $bucket = $s3Bucket;
            } else {
                $accessKey = System::getEnv("_APP_STORAGE_{$prefix}_ACCESS_KEY", '');
                $accessSecret = System::getEnv("_APP_STORAGE_{$prefix}_SECRET", '');
                $region = System::getEnv("_APP_STORAGE_{$prefix}_REGION", '');
                $bucket = System::getEnv("_APP_STORAGE_{$prefix}_BUCKET", '');
            }
        }
    }

    switch ($device) {
        case DeviceType::S3:
        case DeviceType::AwsS3:
            $endpoint = System::getEnv('_APP_STORAGE_S3_ENDPOINT', '');
            if (! empty($endpoint)) {
                $bucketRoot = (! empty($bucket) ? "{$bucket}/" : '') . \ltrim($root, '/');
                // A configured bucket may carry a key prefix (`bucket/prefix`); the bucket is its first segment.
                $bucketName = \explode('/', \trim($bucket, '/'))[0];

                return new S3(
                    $bucketRoot,
                    $accessKey,
                    $accessSecret,
                    $endpoint,
                    $region,
                    client: $client,
                    bucket: $bucketName !== '' ? $bucketName : null,
                    // Unset lets the device infer it from the endpoint and bucket.
                    pathStyle: match (System::getEnv('_APP_STORAGE_S3_PATH_STYLE', '')) {
                        'enabled' => true,
                        'disabled' => false,
                        default => null,
                    },
                );
            }

            return new AWS($root, $accessKey, $accessSecret, $bucket, $region, client: $client);
        case DeviceType::DoSpaces:
            return new DOSpaces($root, $accessKey, $accessSecret, $bucket, $region, client: $client);
        case DeviceType::Backblaze:
            return new Backblaze($root, $accessKey, $accessSecret, $bucket, $region, client: $client);
        case DeviceType::Linode:
            return new Linode($root, $accessKey, $accessSecret, $bucket, $region, client: $client);
        case DeviceType::Wasabi:
            return new Wasabi($root, $accessKey, $accessSecret, $bucket, $region, client: $client);
        case DeviceType::Local:
            return new Local($root);
    }
}

// Read by the response cache only. Reused connections keep a read near the cost of a
// local file, and the short timeouts turn an outage into a quick miss. A small pool, since
// reconnecting many at once is slow. A provider closes idle connections, so one retry
// keeps a dropped connection from reading as a miss.
$container->set('cacheClient', fn () => new HttpClientPool(new Connections(
    new SwoolePoolAdapter(),
    'cache.storage',
    4,
    fn () => new Retry(
        new Client((new SwooleClientAdapter())->withConnectionReuse()->withTimeout(1)->withConnectTimeout(1)),
        new RetryStrategy(retries: 1, delay: 0.05, maxDelay: 0.05),
    ),
    timeout: 1.0,
)), []);

$container->set('geoClient', function () {
    $endpoint = System::getEnv('_APP_GEO_ENDPOINT', '');
    $secret = System::getEnv('_APP_GEO_SECRET', '');

    return empty($endpoint) || empty($secret) ? null : GeoClient::pooled($endpoint, $secret);
}, []);

$container->set('passwordsDictionary', fn ($register) => $register->get('passwordsDictionary'), ['register']);

$container->set('servers', function () {
    $platforms = Config::getParam('sdks');
    $server = $platforms[APP_SDK_PLATFORM_SERVER];

    $languages = array_map(fn ($language) => strtolower($language['name']), $server['sdks']);

    return [...$languages, ...APP_SDK_INTEGRATIONS];
});

$container->set('promiseAdapter', fn ($register) => $register->get('promiseAdapter'), ['register']);

// The VCS endpoints are the operator's own (_APP_VCS_*), which may be on a private network
$container->set('vcsFactory', fn (Cache $cache) => new VcsFactory($cache, new Client(new CurlAdapter())), ['cache']);
$container->set('installationTokens', fn () => new InstallationTokens(), []);
$container->set('installationRepositories', fn () => new InstallationRepositories(), []);
$container->set('repositoryWebhooks', fn (VcsFactory $vcsFactory) => new RepositoryWebhooks($vcsFactory), ['vcsFactory']);

$container->set('vcsProviders', fn (VcsFactory $vcsFactory) => fn () => $vcsFactory->getProviders(), ['vcsFactory']);

$container->set('vcsConfigured', fn (VcsFactory $vcsFactory) => fn (string $provider) => $vcsFactory->isConfigured($provider), ['vcsFactory']);

$container->set('vcsWebhookSecret', fn (VcsFactory $vcsFactory) => fn (string $provider) => $vcsFactory->getWebhookSecret($provider), ['vcsFactory']);

$container->set('plan', fn () => []);

$container->set('smsRates', fn () => []);

$container->set(
    'getIsResourceBlocked',
    fn () => fn (Document $project, string $resourceType, ?string $resourceId) => false
);
