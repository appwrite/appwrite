<?php

/**
 * Writes list_cache.json: the keys, fields and values PHP's list cache names and stores, as
 * `Modules/Databases/Http/Databases/Action.php` (`getListCacheKey()`, `getListCacheField()`) and
 * `Documents\XList` (what it saves) compute them. tests/list_cache.rs computes the same from the
 * same inputs and must match byte for byte.
 *
 * Run from the repository root in the dev image (its vendor/ and the utopia extension):
 *
 *   docker run --rm -v "$PWD:/usr/src/code" -w /usr/src/code --entrypoint php appwrite-dev \
 *     crates/appwrite/databases/tests/fixtures/list_cache.php > crates/appwrite/databases/tests/fixtures/list_cache.json
 *
 * Each input is JSON text that both runtimes decode with `json_decode($text, true)`, so they read
 * the same types: integers, floats, strings with `\/` and unicode, nested documents.
 */

require __DIR__ . '/../../../../../vendor/autoload.php';
require __DIR__ . '/../../../../../app/init/constants.php';
require __DIR__ . '/../../../../../src/Appwrite/Platform/Modules/Databases/Constants.php';

use Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Documents\XList;
use Appwrite\Platform\Modules\Databases\Http\DocumentsDB\Collections\Documents\XList as DocumentsDBList;
use Appwrite\Platform\Modules\Databases\Http\TablesDB\Tables\Rows\XList as TablesDBList;
use Appwrite\Platform\Modules\Databases\Http\VectorsDB\Collections\Documents\XList as VectorsDBList;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

$apis = [
    'databases' => new XList(),
    'tablesdb' => new TablesDBList(),
    'documentsdb' => new DocumentsDBList(),
    'vectorsdb' => new VectorsDBList(),
];
$call = fn (XList $action, string $method, mixed ...$args): mixed => (new ReflectionMethod($action, $method))->invoke($action, ...$args);

$attributes = [
    ['$id' => 'title', 'key' => 'title', 'type' => 'string', 'status' => 'available', 'error' => '', 'size' => 255, 'required' => true, 'default' => null, 'signed' => true, 'array' => false, 'format' => '', 'formatOptions' => [], 'filters' => [], 'options' => [], '$sequence' => '41', '$createdAt' => '2025-01-02T03:04:05.678+00:00'],
    ['$id' => 'path', 'key' => 'path', 'type' => 'string', 'size' => '2048', 'required' => false, 'default' => 'a/b\\c "q"', 'array' => false, 'format' => '', 'formatOptions' => [], 'filters' => []],
    ['$id' => 'nom', 'key' => 'nom', 'type' => 'string', 'size' => 64, 'required' => false, 'default' => 'héllo wörld 日本 😀', 'array' => true, 'filters' => []],
    ['$id' => 'count', 'key' => 'count', 'type' => 'integer', 'size' => 8, 'required' => false, 'default' => 0, 'signed' => true, 'format' => 'intRange', 'formatOptions' => ['min' => -9223372036854775807, 'max' => 9223372036854775807]],
    ['$id' => 'ratio', 'key' => 'ratio', 'type' => 'double', 'required' => false, 'default' => 1.5, 'format' => 'floatRange', 'formatOptions' => ['min' => -1.7976931348623157e308, 'max' => 0.1]],
    ['$id' => 'whole', 'key' => 'whole', 'type' => 'double', 'required' => false, 'default' => 2.0, 'formatOptions' => ['min' => 0.0, 'max' => 100.0]],
    ['$id' => 'done', 'key' => 'done', 'type' => 'boolean', 'required' => false, 'default' => false],
    ['$id' => 'when', 'key' => 'when', 'type' => 'datetime', 'required' => false, 'default' => null, 'format' => '', 'filters' => ['datetime']],
    ['$id' => 'kind', 'key' => 'kind', 'type' => 'string', 'size' => 16, 'format' => 'enum', 'formatOptions' => ['elements' => ['a/b', 'ü', '</script>', "tab\tnew\nline"]]],
    ['$id' => 'author', 'key' => 'author', 'type' => 'relationship', 'options' => ['relatedCollection' => 'people', 'relationType' => 'manyToOne', 'twoWay' => false, 'twoWayKey' => null, 'onDelete' => 'restrict', 'side' => 'parent']],
];
$indexes = [
    ['$id' => 'title_idx', 'key' => 'title_idx', 'type' => 'key', 'status' => 'available', 'attributes' => ['title'], 'lengths' => [], 'orders' => []],
    ['$id' => 'mixed', 'key' => 'mixed', 'type' => 'unique', 'attributes' => ['title', 'count'], 'lengths' => [128, null], 'orders' => ['ASC', 'DESC']],
    ['$id' => 'strs', 'key' => 'strs', 'type' => 'key', 'attributes' => ['path'], 'lengths' => ['700'], 'orders' => [null]],
    ['$id' => 'text', 'key' => 'text', 'type' => 'fulltext', 'attributes' => ['nom'], 'lengths' => [0], 'orders' => []],
];
$collection = fn (array $extra) => \array_merge([
    '$id' => 'books',
    '$sequence' => '7',
    '$createdAt' => '2025-01-02T03:04:05.678+00:00',
    '$updatedAt' => '2025-01-02T03:04:05.678+00:00',
    '$permissions' => ['read("any")', 'create("users")', 'update("user:u1/verified")', 'read("any")'],
    'databaseInternalId' => '3',
    'databaseId' => 'library',
    'name' => 'Böoks/1',
    'enabled' => true,
    'documentSecurity' => true,
    'attributes' => $attributes,
    'indexes' => $indexes,
    'search' => 'books Böoks/1',
], $extra);

$collections = [
    'document security' => $collection([]),
    'no document security' => $collection(['documentSecurity' => false]),
    'permissions in another order' => $collection(['$permissions' => ['update("user:u1/verified")', 'create("users")', 'read("any")']]),
    'documentSecurity as stored null' => $collection(['documentSecurity' => null]),
    'no attributes, indexes or documentSecurity' => \array_diff_key($collection([]), ['attributes' => 0, 'indexes' => 0, 'documentSecurity' => 0]),
    'empty attributes and indexes' => $collection(['attributes' => [], 'indexes' => []]),
];

$roles = [
    'any' => ['any'],
    'guests' => ['any', 'guests'],
    'user' => ['any', 'users', 'user:u1', 'user:u1/verified', 'team:t1', 'team:t1/owner', 'member:m1', 'label:vip'],
    'user, teams in another order' => ['any', 'users', 'user:u1', 'user:u1/verified', 'member:m2', 'team:t2', 'team:t2/owner', 'team:t1', 'team:t1/owner', 'label:vip'],
    'user, reversed' => ['label:vip', 'member:m1', 'team:t1/owner', 'team:t1', 'user:u1/verified', 'user:u1', 'users', 'any'],
    'numeric team id' => ['any', 'users', 'user:u1', 'team:123', '123', 'label:42'],
    'unicode and slash' => ['any', 'team:é/ü', 'label:日本'],
];

$queries = [
    'none' => [],
    'equal with slash and unicode' => ['{"method":"equal","attribute":"path","values":["a/b","héllo 😀","<\/script>"]}'],
    'filters, order, limit, offset' => [
        '{"method":"greaterThan","attribute":"count","values":[5]}',
        '{"method":"lessThanEqual","attribute":"ratio","values":[1.5]}',
        '{"method":"equal","attribute":"done","values":[true]}',
        '{"method":"between","attribute":"whole","values":[0,2.0]}',
        '{"method":"orderDesc","attribute":"count"}',
        '{"method":"limit","values":[25]}',
        '{"method":"offset","values":[50]}',
    ],
    'select' => ['{"method":"select","values":["title","author.*","$id"]}', '{"method":"limit","values":[1]}'],
    'nested and strings' => [
        '{"method":"or","values":[{"method":"startsWith","attribute":"title","values":["50%_off!"]},{"method":"and","values":[{"method":"endsWith","attribute":"title","values":["x"]},{"method":"isNull","attribute":"when"}]}]}',
        '{"method":"search","attribute":"nom","values":["wörld"]}',
        '{"method":"contains","attribute":"nom","values":["a","b"]}',
        '{"method":"greaterThan","attribute":"when","values":["2024-01-01T00:00:00.000+00:00"]}',
    ],
    'cursor after, as sent' => ['{"method":"cursorAfter","values":["d1"]}', '{"method":"limit","values":[2]}'],
    'cursor before, resolved to its document' => ['{"method":"orderAsc","attribute":"title"}', '{"method":"cursorBefore","values":["d1"]}'],
    'order random' => ['{"method":"orderRandom"}'],
];

// The document a cursor resolves to: XList sets it as the cursor's value.
$cursor = new Document(['$id' => 'd1', '$sequence' => '99', '$collection' => 'database_3_collection_7', 'title' => 'T', '$permissions' => []]);

$document = fn (array $extra) => \array_merge([
    '$id' => 'd1',
    '$sequence' => '99',
    '$createdAt' => '2025-01-02T03:04:05.678+00:00',
    '$updatedAt' => '2025-01-02T03:04:05.678+00:00',
    '$permissions' => ['read("any")', 'update("user:u1")'],
    'title' => 'Dune/1',
    'path' => 'a\\b/c',
    'nom' => ['héllo', '日本', '😀'],
    'count' => 9007199254740993,
    'ratio' => 0.1,
    'whole' => 2.0,
    'done' => false,
    'when' => null,
    'kind' => 'ü',
    'author' => ['$id' => 'p1', '$sequence' => '5', '$collectionId' => 'people', '$databaseId' => 'library', '$permissions' => [], 'name' => 'Ada', 'tags' => []],
    '$databaseId' => 'library',
    '$collectionId' => 'books',
], $extra);
$values = [
    'documents' => [
        $document([]),
        $document(['$id' => 'd2', '$sequence' => '100', 'author' => null, 'nom' => [], 'ratio' => -1.0E-7, 'count' => -1]),
    ],
    'operations' => [2, 1],
    'total' => 5000,
];

$memory = function (?int $tenant, ?string $cacheName): Database {
    $db = new Database(new Memory(), new Cache(new None()));
    $db->setNamespace('_12');
    if ($cacheName !== null) {
        $db->setCacheName($cacheName);
    }
    if ($tenant !== null) {
        $db->setSharedTables(true)->setTenant($tenant);
    }
    return $db;
};

$out = ['keys' => [], 'apis' => [], 'collections' => [], 'roles' => [], 'queries' => [], 'cursor' => [], 'fields' => [], 'values' => []];

foreach ([[null, null], [7, null], [null, 'fra1'], [7, 'fra1']] as [$tenant, $cacheName]) {
    $db = $memory($tenant, $cacheName);
    $database = new Document(['$id' => 'library', '$sequence' => '3']);
    $out['keys'][] = [
        'tenant' => $tenant,
        'cacheName' => $cacheName,
        'namespace' => '_12',
        'database' => ['$id' => 'library', '$sequence' => '3'],
        'collectionId' => 'books',
        'key' => $call($apis['databases'], 'getListCacheKey', $db, $database, 'books'),
    ];
}

$out['collections'] = [];
foreach ($collections as $collectionName => $collectionArray) {
    $out['collections'][$collectionName] = \json_encode($collectionArray, JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION);
}
$out['roles'] = $roles;
$out['queries'] = $queries;
$out['cursor'] = $cursor->getArrayCopy();

// The fields of each collection, roles and queries: the type of the API (kept in `apis`), `<schema>:<roles>:<queries>`,
// then `documents`, `total` or `operations`, joined by `:`.
foreach ($out['collections'] as $collectionName => $collectionJson) {
    $collectionDocument = new Document(\json_decode($collectionJson, true));
    foreach ($roles as $rolesName => $roleList) {
        $authorization = new Authorization();
        $authorization->cleanRoles();
        foreach ($roleList as $role) {
            $authorization->addRole($role);
        }
        foreach ($queries as $queriesName => $raw) {
            $parsed = Query::parseQueries($raw);
            if (\str_contains($queriesName, 'resolved')) {
                foreach (Query::getCursorQueries($parsed, false) as $query) {
                    $query->setValue($cursor);
                }
            }
            // The fields differ only in their first and last part: the shared part is kept once.
            $prefix = null;
            foreach ($apis as $api => $action) {
                foreach (['documents:2', 'total', 'operations:2'] as $type) {
                    $field = $call($action, 'getListCacheField', $collectionDocument, $authorization->getRoles(), $parsed, $type);
                    [$first, $shared] = \explode(':', \substr($field, 0, -\strlen(':' . $type)), 2);
                    $out['apis'][$api] ??= $first;
                    $prefix ??= $shared;
                    if (!\str_ends_with($field, ':' . $type) || $out['apis'][$api] !== $first || $prefix !== $shared) {
                        throw new \RuntimeException("Unexpected field {$field}");
                    }
                }
            }
            $out['fields'][] = [$collectionName, $rolesName, $queriesName, $prefix];
        }
    }
}

// What XList saves: each document's getArrayCopy(), Operations::counts(), and (string) $total,
// as the Redis cache's codec (igbinary) writes them.
$documentsJson = \json_encode($values['documents'], JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION);
$documents = \array_map(fn (array $row) => new Document($row), \json_decode($documentsJson, true));
$out['values'] = [
    'documentsJson' => $documentsJson,
    'documents' => \bin2hex(\igbinary_serialize(\array_map(fn (Document $d): array => $d->getArrayCopy(), $documents))),
    'operations' => \bin2hex(\igbinary_serialize($values['operations'])),
    'total' => \bin2hex(\igbinary_serialize((string) $values['total'])),
    'operationsList' => $values['operations'],
    'totalInt' => $values['total'],
];

echo \json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR | JSON_PRESERVE_ZERO_FRACTION), "\n";
