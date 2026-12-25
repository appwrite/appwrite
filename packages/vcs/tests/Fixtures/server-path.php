<?php

declare(strict_types=1);

// Router for `php -S`: answers with a repository and a file that hold the path it was asked for.
header('Content-Type: application/json');
echo json_encode(array_fill_keys(['name', 'path', 'slug'], $_SERVER['REQUEST_URI']) + [
    'encoding' => 'base64',
    'content' => base64_encode((string) $_SERVER['REQUEST_URI']),
]);
