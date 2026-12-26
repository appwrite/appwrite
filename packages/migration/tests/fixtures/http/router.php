<?php

$method = $_SERVER['REQUEST_METHOD'] ?? 'GET';
$uri = $_SERVER['REQUEST_URI'] ?? '/';
$host = $_SERVER['HTTP_HOST'] ?? '';
$path = \parse_url($uri, PHP_URL_PATH) ?: '/';
$body = (string) \file_get_contents('php://input');

$log = \getenv('FIXTURE_LOG');
if ($log !== false && $log !== '') {
    \file_put_contents($log, \rtrim($method.' '.$uri.' '.$host.' '.$body)."\n", FILE_APPEND | LOCK_EX);
}

if ($path === '/echo') {
    \header('Content-Type: application/json; charset=utf-8');
    echo \json_encode(['method' => $method, 'host' => $host, 'uri' => $uri]);

    return;
}

if ($path === '/binary') {
    \header('Content-Type: application/octet-stream');
    echo "\0\xff0\r\n";

    return;
}

$bytes = \str_repeat(' ', (int) \getenv('FIXTURE_PADDING')).'{"key":"value"}';

if ($path === '/token' && $method === 'POST') {
    \header('Content-Type: application/json');
    echo \json_encode(['access_token' => 'fixture', 'expires_in' => 3600]);

    return;
}

if (\str_starts_with($path, '/storage/v1/b/')) {
    if (($_SERVER['HTTP_AUTHORIZATION'] ?? '') !== 'Bearer fixture') {
        \http_response_code(401);

        return;
    }
}

if ($path === '/storage/v1/b' || $path === '/storage/v1/b/bucket/o') {
    \header('Content-Type: application/json');
    echo \json_encode(['items' => [$path === '/storage/v1/b'
        ? ['id' => 'bucket', 'name' => 'Bucket']
        : ['name' => 'data.json', 'size' => (string) \strlen($bytes)]]]);

    return;
}

if ($path === '/v1/files/file/presignedurl') {
    \header('Content-Type: application/json');
    echo \json_encode(['url' => 'http://'.$host.'/signed/data.json', 'expiration' => 600]);

    return;
}

if ($path === '/v1/functions/app/deployments' || $path === '/v1/sites/app/deployments') {
    // Older site deployments require a range probe for the size and the site's active ID for activation.
    $function = $path === '/v1/functions/app/deployments';
    \header('Content-Type: application/json');
    echo \json_encode(['total' => 1, 'deployments' => [[
        '$id' => 'build',
        'status' => 'ready',
        'sourceSize' => $function ? \strlen($bytes) : 0,
        'activate' => $function,
        'entrypoint' => 'index.js',
    ]]]);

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
        'sizeOriginal' => \strlen($bytes),
    ]]]);

    return;
}

if (\in_array($path, [
    '/storage/buckets/b/files/f/download',
    '/v1/functions/app/deployments/build/download',
    '/v1/sites/app/deployments/build/download',
    '/v1/storage/buckets/bucket/files/file/download',
    '/storage/v1/b/bucket/o/data.json',
    '/signed/data.json',
    '/storage/v1/object/bucket/data.json',
], true)) {
    // Storage serves a file with its own MIME type
    \header('Content-Type: application/json');
    if (isset($_SERVER['HTTP_RANGE'])) {
        [$start, $end] = \explode('-', \substr($_SERVER['HTTP_RANGE'], 6));
        if ((int) $start >= \strlen($bytes)) {
            \http_response_code(416);

            return;
        }
        $end = \min((int) $end, \strlen($bytes) - 1);
        \http_response_code(206);
        \header("Content-Range: bytes $start-$end/".\strlen($bytes));
        $bytes = \substr($bytes, (int) $start, $end - (int) $start + 1);
        if (\getenv('FIXTURE_TRUNCATE') === '1') {
            $bytes = \substr($bytes, 0, -1);
        }
    }
    echo $bytes;

    return;
}

if ($path === '/compressed') {
    // Decodes to one byte past Target::MAX_RESPONSE_SIZE
    \header('Content-Encoding: gzip');
    echo \gzencode(\str_repeat('x', 32 * 1024 * 1024 + 1), 9);

    return;
}

if ($path === '/api/v2/query') {
    require __DIR__.'/../plausible/router.php';

    return;
}

if ($path === '/redirect') {
    \header('Location: '.($_GET['to'] ?? '/echo'), true, 302);

    return;
}

\http_response_code(404);
