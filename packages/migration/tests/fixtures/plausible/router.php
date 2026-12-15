<?php

// Serves Stats API v2 responses recorded from Plausible, chosen by site, dimension and date range.

$query = \json_decode($body, true) ?: [];
$site = $query['site_id'] ?? '';

$respond = function (int $status, array $payload, array $headers = []): void {
    \http_response_code($status);
    \header('Content-Type: application/json; charset=utf-8');
    foreach ($headers as $name => $value) {
        \header($name.': '.$value);
    }
    echo \json_encode($payload);
};

if (($_SERVER['HTTP_AUTHORIZATION'] ?? '') !== 'Bearer secret') {
    $respond(401, ['error' => "Invalid API key or site ID. Please make sure you're using a valid API key with access to the site you've requested."]);

    return;
}

if ($site === 'locked.example.com') {
    $respond(402, ['error' => "The account that owns this API key does not have access to Stats API. Please make sure you're using the API key of a subscriber account and that the subscription plan includes Stats API"]);

    return;
}

// Throttled answers its first request and then hits the hourly limit
$requests = \count(\file(\getenv('FIXTURE_LOG') ?: '') ?: []);

if ($site === 'limited.example.com' || ($site === 'throttled.example.com' && $requests > 1)) {
    $respond(429, ['error' => 'Too many API requests. The limit is 600 per hour. Please contact us to request more capacity.'], ['Retry-After' => '120']);

    return;
}

if ($site === 'busy.example.com') {
    if ($requests === 1) {
        $respond(429, ['error' => 'Too many API requests in a short period of time. The limit is 60 per 10 seconds. Please throttle your requests.'], ['Retry-After' => '0']);

        return;
    }
}

[$from, $to] = $query['date_range'];
$dimension = $query['dimensions'][1] ?? 'totals';
$offset = $query['pagination']['offset'] ?? 0;
$limit = $query['pagination']['limit'] ?? 10_000;

if ($site === 'large.example.com') {
    // 5,001 pages on each of two days: two pages of results, one value over the cut each day
    $results = [];
    foreach (['2024-01-30', '2024-01-31'] as $day) {
        for ($page = 1; $page <= 5_001; $page++) {
            $results[] = ['dimensions' => [$day, '/'.$page], 'metrics' => [10_000 - $page, 10_000 - $page, 0]];
        }
    }
    $respond(200, ['results' => \array_slice($results, $offset, $limit), 'meta' => [], 'query' => $query]);

    return;
}

$file = __DIR__.'/'.\str_replace(':', '-', $dimension).'_'.$from.'_'.$to.'.json';
$results = $offset === 0 && \is_file($file) ? \json_decode((string) \file_get_contents($file), true)['results'] : [];

$respond(200, ['results' => $results, 'meta' => [], 'query' => $query]);
