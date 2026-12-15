<?php

// Records what Utopia\Queue\Broker\Nats (packages/queue) stores for a publish, with the
// codec Cloud runs (Compat over Json), as fixtures for utopia-queue's Publisher.
// Re-record from the repository root, with a JetStream server and a PHP image that has Swoole:
//
//   docker network create fixtures
//   docker run -d --rm --name nats --network fixtures nats:2.12-alpine --jetstream
//   docker run --rm --network fixtures --entrypoint php -v "$PWD":/repo <php 8.5 + swoole image> \
//       /repo/crates/utopia/queue/tests/fixtures/record.php /repo/packages nats://nats:4222 \
//       /repo/crates/utopia/queue/tests/fixtures/broker_nats.json
[$_, $packages, $url, $out] = $argv;
spl_autoload_register(function (string $class) use ($packages): void {
    foreach (['Utopia\\Queue\\' => 'queue/src/', 'Utopia\\NATS\\' => 'nats/src/', 'Utopia\\Lock\\' => 'lock/src/'] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $packages . '/' . $dir . str_replace('\\', '/', substr($class, strlen($prefix))) . '.php';
            if (is_file($file)) {
                require $file;
            }
            return;
        }
    }
});

use Utopia\NATS\Connection;
use Utopia\NATS\ConnectionOptions;
use Utopia\Queue\Broker\Nats;
use Utopia\Queue\Codec\Compat;
use Utopia\Queue\Codec\Json;
use Utopia\Queue\Queue;

$options = new ConnectionOptions(servers: $url);
$broker = new Nats(static fn (): Connection => Connection::connect($options), codec: new Compat(new Json()));
$js = Connection::connect($options)->jetStream();

$usage = [
    'project' => ['$id' => 'p1', '$sequence' => '42', 'database' => 'db_fra1_01', 'teamId' => 't1', 'teamInternalId' => '7', 'parentInternalId' => null],
    'metrics' => [[
        'key' => 'network.requests', 'value' => 1, 'path' => '/v1/users/u1', 'method' => 'GET', 'status' => 200,
        'service' => 'users', 'resourceType' => 'project', 'resourceId' => 'p1', 'resourceInternalId' => '42',
        'resourcePath' => '', 'teamId' => 't1', 'teamInternalId' => '7', 'country' => 'de', 'region' => 'fra',
        'hostname' => 'https://app.example.com', 'userAgent' => "Mozilla/5.0 (X11; Linux) \"q\" <b>&'é😀", 'ip' => '203.0.113.9',
        'sdk' => 'web', 'sdkVersion' => '18.0.0', 'protocol' => 'https', 'accept' => 'application/json',
        'acceptLanguage' => 'de-DE,de;q=0.9', 'queryKeys' => 'queries,search',
    ]],
    'reduce' => [],
    'timestamp' => '2026-12-02T10:00:00+00:00',
];
$cases = [
    ['v1-stats-usage', 'Q_V1-STATS-USAGE', ['events' => [$usage, $usage]]],
    ['v1-stats-usage', 'Q_V1-STATS-USAGE', $usage],
    ['v1-audits', 'Q_V1-AUDITS', ['n' => [1, 1.0, 1.5, -0.0, 1e25, PHP_INT_MAX, true, false, null], 'empty' => [], 'list' => ['a', 'b'], 'sparse' => [1 => 'x'], 'ctl' => "\x01\t\n/\u{2028}"]],
    ['v1.mails', 'Q_V1_MAILS', []],
];

$fixtures = [];
foreach ($cases as [$name, $stream, $payload]) {
    $queue = new Queue($name);
    $broker->publish($queue, $payload);
    $last = $js->getStreamInfo($stream)->state->lastSeq;
    $stored = $js->getMessage($stream, $last);
    $fixtures[] = ['queue' => $name, 'subject' => $stored->subject, 'headers' => $stored->headers?->all() ?? [], 'data' => $stored->data];
}

file_put_contents($out, json_encode($fixtures, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE) . "\n");
echo "recorded " . count($fixtures) . " messages\n";
