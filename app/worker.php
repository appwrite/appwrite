<?php

require_once __DIR__ . '/init.php';
$registerWorkerMessageResources = require __DIR__ . '/init/worker/message.php';

use Appwrite\Auth\EncryptionKey;
use Appwrite\Certificates\External;
use Appwrite\Certificates\LetsEncrypt;
use Appwrite\Platform\Appwrite;
use Appwrite\SMTP\Secure;
use Appwrite\Workers\Jobs;
use Swoole\Runtime;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Cache\Repeater;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Service;
use Utopia\Queue\Adapter\Swoole;
use Utopia\Queue\Broker\Redis;
use Utopia\Queue\Connection\Locking;
use Utopia\Queue\Connection\Redis as Connection;
use Utopia\Queue\Server;
use Utopia\Span\Span;
use Utopia\System\System;

try {
    EncryptionKey::assertProduction(
        System::getEnv('_APP_ENV', 'production'),
        EncryptionKey::current()
    );
} catch (\RuntimeException $exception) {
    Console::error($exception->getMessage());
    exit(1);
}

Runtime::enableCoroutine();
require_once __DIR__ . '/init/span.php';

global $container;
$container->set('pools', function ($register) {
    return $register->get('pools');
}, ['register']);

$container->set('authorization', function () {
    $authorization = new Authorization();
    $authorization->disable();

    return $authorization;
}, []);

$container->set('project', fn () => new Document([]), []);

$container->set('certificates', fn () => match (System::getEnv('_APP_CERTIFICATES_PROVIDER', 'letsencrypt')) {
    'external' => new External(),
    default => new LetsEncrypt(System::getEnv('_APP_EMAIL_CERTIFICATES', System::getEnv('_APP_SYSTEM_SECURITY_EMAIL_ADDRESS', ''))),
}, []);

$platform = new Appwrite();
$args = $_SERVER['argv'] ?? [];

\array_shift($args);
$requested = [];
foreach ($args as $arg) {
    if (!\is_string($arg) || $arg === '' || \str_starts_with($arg, '-')) {
        continue;
    }
    foreach (\preg_split('/[,\s]+/', strtolower($arg), -1, PREG_SPLIT_NO_EMPTY) ?: [] as $name) {
        $requested[] = $name;
    }
}

/** @var array<string, array{queue: string, queueEnv?: string, coroutines?: int, prefetch?: int, maxInFlight?: int}> $workersConfig */
$workersConfig = Config::getParam('workers', []);
$known = \array_keys($workersConfig);

if ($requested === [] || \in_array('all', $requested, true)) {
    $workers = $known;
    $workerName = 'all';
} else {
    $unknown = \array_values(\array_diff($requested, $known));
    if ($unknown !== []) {
        Console::error('Unknown worker: ' . \implode(', ', $unknown) . '. Valid: ' . \implode(', ', $known));
        Console::exit(1);
    }
    $workers = $requested;
    $workerName = $workers[0];
}

// Same as a single worker: resolve queue + concurrency from config/env.
// For one worker, `_APP_WORKER_MAX_COROUTINES` still overrides (except databases).
// For many, each queue keeps its own cap.
$jobs = Jobs::resolve($workers, $workersConfig, System::getEnv(...));

// Keep commands available for heartbeats and recovery while receive blocks.
$createConsumer = static function (): Redis {
    $connection = [
        System::getEnv('_APP_REDIS_HOST', 'redis'),
        (int) System::getEnv('_APP_REDIS_PORT', '6379'),
        System::getEnv('_APP_REDIS_USER', ''),
        System::getEnv('_APP_REDIS_PASS', ''),
    ];

    return new Redis(
        receive: new Connection(...$connection),
        commands: new Locking(new Connection(...$connection)),
        // The Swoole adapter renews every running job's claim, so a claim older
        // than this without one belongs to a stopped or crashed worker.
        reapAfter: 300,
        failedMaxAge: APP_QUEUE_FAILED_RETENTION,
    );
};

// Adapter is transport only — queue names and concurrency come from job().
$adapter = new Swoole(
    $createConsumer,
    System::getEnv('_APP_WORKERS_NUM', 1),
    resources: $container,
);

$worker = new Server($adapter);

try {
    $worker->init()->action(function () use ($worker, $registerWorkerMessageResources) {
        $registerWorkerMessageResources($worker->context());
        $message = $worker->context()->get('message');
        $spanQueue = $message instanceof \Utopia\Queue\Message ? $message->getQueue() : 'worker';
        Span::init("worker.{$spanQueue}");
    });

    $worker->shutdown()->action(function () {
        $span = Span::current();
        if ($span === null) {
            return;
        }

        // One outcome per message. Workers mark a message with nothing to do under `skipped`
        // or `message.skipped`, which stay for one release.
        if ($span->get('outcome') === null) {
            $skipped = $span->get('skipped') ?? $span->get('message.skipped');
            $span->set('outcome', $skipped === null ? 'success' : 'skipped');
            if ($skipped !== null) {
                $span->set('reason', $skipped);
            }
        }

        $span->finish();
    });

    $container->set('bus', function ($register) use ($worker) {
        return $register->get('bus')->setResolver(
            fn (string $name) => $worker->context()->get($name)
        );
    }, ['register']);

    $platform->setWorker($worker);
    $platform->init(Service::TYPE_WORKER, [
        'workerName' => $workerName,
        'workers' => $workerName === 'all' ? ['all'] : $workers,
        'jobs' => $jobs,
    ]);
} catch (\Throwable $e) {
    Console::error($e->getMessage() . ', File: ' . $e->getFile() . ', Line: ' . $e->getLine());
    Console::exit(1);
}

$combined = $workerName === 'all';
Console::title($combined ? 'Worker V1 (combined)' : 'Worker V1 (' . $workerName . ')');
Console::success(APP_NAME . ' worker v1 has started');

$smtpWarning = Secure::warningFor(System::getEnv('_APP_SMTP_HOST', ''), System::getEnv('_APP_SMTP_SECURE', Secure::Legacy->value));
if ($smtpWarning !== null) {
    Console::warning($smtpWarning);
}

Console::info('Mode: ' . ($combined ? 'combined — all queues in one process' : 'dedicated — single queue'));
Console::info('Workers: ' . \count($jobs) . '  |  processes: ' . System::getEnv('_APP_WORKERS_NUM', 1));
Console::info(str_pad('queue', 16) . str_pad('redis key', 28) . str_pad('coroutines', 14) . str_pad('prefetch', 14) . 'max in flight');
Console::info(str_repeat('-', 86));
foreach ($jobs as $name => $job) {
    Console::info(
        str_pad($name, 16)
        . str_pad($job['queue'], 28)
        . str_pad((string) $job['coroutines'], 14)
        . str_pad((string) $worker->prefetch($job['queue']), 14)
        . (string) $worker->maxInFlight($job['queue'])
    );
}
Console::info(str_repeat('-', 86));
Console::success('Listening for jobs…');

$worker
    ->error()
    ->inject('error')
    ->action(function (Throwable $error) use ($workerName) {
        // Initialization can fail before the message span or project is available.
        $span = Span::current() ?? Span::init("worker.{$workerName}");
        // A failed job moves to the failed list; only `queue-retry` delivers it again.
        $span->set('outcome', 'failed');
        $span->set('reason', 'exception');
        $span->finish(error: $error);
    });

$worker->workerStop()->action(Repeater::finish(...));

$worker->start();
