<?php

declare(strict_types=1);

// Router for `php -S`: answers with a repository, a commit and a file that hold the path it was asked for.
$path = \is_string($_SERVER['REQUEST_URI'] ?? null) ? $_SERVER['REQUEST_URI'] : '';
header('Content-Type: application/json');
echo json_encode(array_fill_keys(['name', 'path', 'slug'], $path) + [
    'sha' => $path,
    'encoding' => 'base64',
    'content' => base64_encode($path),
]);
