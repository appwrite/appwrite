<?php

$hydrate = require __DIR__ . '/collections/hydrate.php';

$common = $hydrate(__DIR__ . '/collections/common.json');
$projects = $hydrate(__DIR__ . '/collections/projects.json');
$databases = $hydrate(__DIR__ . '/collections/databases.json');
$vectorsdb = $hydrate(__DIR__ . '/collections/vectorsdb.json');
$platform = $hydrate(__DIR__ . '/collections/platform.json');

// see - http.php#245
// $collections['buckets']['files'];
$buckets = ['files' => $common['files']];

// no more required.
unset($common['files']);

/**
 * $collection => id of the parent collection where this will be inserted
 * $id => id of this collection
 * name => name of this collection
 * project => whether this collection should be created per project
 * attributes => list of attributes
 * indexes => list of indexes
 */

$collections = [
    'buckets' => $buckets,
    'databases' => $databases,
    'vectorsdb' => $vectorsdb,
    'projects' => \array_merge_recursive($projects, $common),
    'console' => \array_merge_recursive($platform, $common),
];

return $collections;
