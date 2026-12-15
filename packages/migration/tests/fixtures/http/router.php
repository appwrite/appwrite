<?php

$method = $_SERVER['REQUEST_METHOD'] ?? 'GET';
$uri = $_SERVER['REQUEST_URI'] ?? '/';
$host = $_SERVER['HTTP_HOST'] ?? '';
$path = \parse_url($uri, PHP_URL_PATH) ?: '/';

$log = \getenv('FIXTURE_LOG');
if ($log !== false && $log !== '') {
    \file_put_contents($log, $method.' '.$uri.' '.$host."\n", FILE_APPEND | LOCK_EX);
}

// FIXTURE_RESPONSES maps a path to the JSON body it answers with, for tests that
// drive a whole source against the server and read back what it asked for
$responses = \json_decode(\getenv('FIXTURE_RESPONSES') ?: '[]', true);
if (\is_array($responses) && \array_key_exists($path, $responses)) {
    \header('Content-Type: application/json; charset=utf-8');
    echo \json_encode($responses[$path]);

    return;
}

if ($path === '/echo') {
    \header('Content-Type: application/json; charset=utf-8');
    echo \json_encode(['method' => $method, 'host' => $host, 'uri' => $uri]);

    return;
}

if ($path === '/v1/storage/buckets') {
    \header('Content-Type: application/json');
    echo \json_encode(['total' => 1, 'buckets' => [['$id' => 'bucket', 'name' => 'Bucket']]]);

    return;
}

if ($path === '/v1/storage/buckets/bucket/files') {
    \header('Content-Type: application/json');
    echo \json_encode(['total' => 1, 'files' => [[
        '$id' => 'file',
        'bucketId' => 'bucket',
        'name' => 'data.json',
        'mimeType' => 'application/json',
        'sizeOriginal' => \strlen('{"key":"value"}'),
    ]]]);

    return;
}

if (\str_contains($path, '/files/') && \str_ends_with($path, '/download')) {
    // Storage serves a file with its own MIME type
    \header('Content-Type: application/json');
    echo '{"key":"value"}';

    return;
}

if ($path === '/compressed') {
    // Decodes to one byte past Target::MAX_RESPONSE_SIZE
    \header('Content-Encoding: gzip');
    echo \gzencode(\str_repeat('x', 32 * 1024 * 1024 + 1), 9);

    return;
}

if ($path === '/redirect') {
    \header('Location: '.($_GET['to'] ?? '/echo'), true, 302);

    return;
}

\http_response_code(404);
