<?php

use Utopia\Auth\Hashes\Argon2;
use Utopia\Database\Attribute;
use Utopia\Database\Id;
use Utopia\Database\Index;

$argon2 = null;
$hydrate = static function (string $file) use (&$argon2): array {
    $collections = \json_decode((string) \file_get_contents(__DIR__ . '/collections/' . $file), true, 512, JSON_THROW_ON_ERROR);

    foreach ($collections as &$collection) {
        if (isset($collection['$collection'])) {
            $collection['$collection'] = Id::custom($collection['$collection']);
        }
        if (isset($collection['$id'])) {
            $collection['$id'] = Id::custom($collection['$id']);
        }
        foreach (['attributes', 'defaultAttributes'] as $attrKey) {
            if (isset($collection[$attrKey])) {
                $collection[$attrKey] = \array_map(static function (array $attr) use (&$argon2): Attribute {
                    if (\is_array($attr['default'] ?? null)) {
                        if (($attr['default']['$type'] ?? null) === 'object') {
                            $attr['default'] = new \stdClass();
                        } elseif (isset($attr['default']['$argon2'])) {
                            $argon2 ??= new Argon2();
                            $attr['default'] = $attr['default']['$argon2'] === 'name'
                                ? $argon2->getName()
                                : $argon2->getOptions();
                        }
                    }

                    return Attribute::fromArray($attr);
                }, $collection[$attrKey]);
            }
        }
        foreach (['indexes', 'defaultIndexes'] as $idxKey) {
            if (isset($collection[$idxKey])) {
                $collection[$idxKey] = \array_map(
                    static fn (array $index): Index => Index::fromArray($index),
                    $collection[$idxKey],
                );
            }
        }
    }
    unset($collection);

    return $collections;
};

$common = $hydrate('common.json');
$projects = $hydrate('projects.json');
$databases = $hydrate('databases.json');
$vectorsdb = $hydrate('vectorsdb.json');
$platform = $hydrate('platform.json');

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
