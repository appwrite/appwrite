<?php

// The backend cannot finish until the real downstream sink acknowledges bytes.
if (!is_string($_SERVER['REQUEST_URI'] ?? null)) {
    throw new RuntimeException('Missing request URI.');
}
$path = parse_url($_SERVER['REQUEST_URI'], PHP_URL_PATH);
$marker = getenv('S3_STREAM_MARKER');
if ($marker === false) {
    throw new RuntimeException('Missing acknowledgement path.');
}
$requests = $marker . '.requests';
$count = file_exists($requests) ? (int) file_get_contents($requests) : 0;
file_put_contents($requests, (string) ($count + 1));
if ($path === '/unavailable-once') {
    if ($count === 0) {
        http_response_code(503);
        header('Content-Type: text/plain');
        echo 'upstream connect error or disconnect/reset before headers. reset reason: connection termination';
        return;
    }
    header('Content-Type: application/octet-stream');
    echo 'abcdefgh';
    return;
}
if ($path === '/truncated') {
    header('Content-Length: 65536');
    echo str_repeat('x', 12345);
    return;
}
header('Content-Type: application/octet-stream');
if ($path === '/missing') {
    http_response_code(404);
    echo '<Error><Code>NoSuchKey</Code></Error>';
    return;
}
if ($path === '/headers') {
    file_put_contents($marker . '.headers', json_encode([
        'accept-encoding' => $_SERVER['HTTP_ACCEPT_ENCODING'] ?? null,
        'authorization' => $_SERVER['HTTP_AUTHORIZATION'] ?? null,
    ]));
    echo 'abcdefgh';
    return;
}
if ($path === '/ignores-range') {
    echo 'abcdefgh';
    return;
}
header('Content-Length: 8388608');
echo str_repeat('x', 65536);
flush();
$deadline = microtime(true) + 2;
while (!file_exists($marker) && microtime(true) < $deadline) {
    clearstatcache(true, $marker);
    usleep(1000);
}
if (!file_exists($marker)) {
    exit; // A buffered read never lets the downstream sink run in time.
}
for ($i = 1; $i < 128; ++$i) {
    echo str_repeat('x', 65536);
    flush();
}
