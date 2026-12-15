<?php

/**
 * Writes preimage_mariadb.json: a user as utopia-php/database stores it in MariaDB, as the
 * library's Preimages hook gives it when PHP updates the user.
 *
 *   php preimage_mariadb.php <utopia-php/database checkout>/vendor/autoload.php <host> <port> <password>
 *
 * The collection has the attributes of Appwrite's `users` that the replay reads, with their
 * filters: `password` and `mfaRecoveryCodes` are encrypted as app/init/database/filters.php
 * encrypts them, under the key the test sets (`_APP_OPENSSL_KEY_V1`).
 */

use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\MariaDB;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Preimages;
use Utopia\Database\Permission;
use Utopia\Database\Preimage;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

[, $autoload, $host, $port, $password] = $argv;
require $autoload;

const KEY = 'preimage-fixture-key';

$database = new Database(
    new MariaDB(new PDO("mysql:host={$host};port={$port};charset=utf8mb4", 'root', $password, [
        PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION,
        PDO::ATTR_DEFAULT_FETCH_MODE => PDO::FETCH_ASSOC,
        PDO::ATTR_EMULATE_PREPARES => true,
        PDO::ATTR_STRINGIFY_FETCHES => true,
    ])),
    new Cache(new None()),
);
$database->setAuthorization(new Authorization())->setDatabase('preimage')->setNamespace('_1');
if ($database->exists('preimage')) {
    $database->delete('preimage');
}
$database->create();

$database->addFilter(
    'encrypt',
    function (mixed $value): string {
        $iv = \random_bytes(\openssl_cipher_iv_length('aes-128-gcm'));
        $tag = null;

        return \json_encode([
            'data' => \openssl_encrypt($value, 'aes-128-gcm', KEY, 0, $iv, $tag),
            'method' => 'aes-128-gcm',
            'iv' => \bin2hex($iv),
            'tag' => \bin2hex($tag ?? ''),
            'version' => '1',
        ], JSON_UNESCAPED_SLASHES);
    },
    function (mixed $value): mixed {
        if ($value === null) {
            return null;
        }
        $value = \json_decode($value, true);

        return \openssl_decrypt($value['data'], $value['method'], KEY, 0, \hex2bin($value['iv']), \hex2bin($value['tag']));
    },
);

$database->createCollection(Collection::create(
    id: 'users',
    attributes: [
        Attribute::string(key: 'name', size: 256),
        Attribute::string(key: 'email', size: 320),
        Attribute::string(key: 'phone', size: 16),
        Attribute::boolean(key: 'status'),
        Attribute::string(key: 'labels', size: 36, array: true),
        Attribute::string(key: 'passwordHistory', size: 16384, array: true),
        Attribute::string(key: 'password', size: 16384, filters: ['encrypt']),
        Attribute::string(key: 'hash', size: 256),
        Attribute::string(key: 'hashOptions', size: 65535, filters: ['json']),
        Attribute::datetime(key: 'passwordUpdate'),
        Attribute::string(key: 'prefs', size: 65535, filters: ['json']),
        Attribute::datetime(key: 'registration'),
        Attribute::boolean(key: 'emailVerification'),
        Attribute::boolean(key: 'phoneVerification'),
        Attribute::boolean(key: 'reset'),
        Attribute::boolean(key: 'mfa'),
        Attribute::string(key: 'mfaRecoveryCodes', size: 256, array: true, filters: ['encrypt']),
        Attribute::boolean(key: 'impersonator'),
        Attribute::datetime(key: 'accessedAt'),
        Attribute::string(key: 'search', size: 16384),
        Attribute::string(key: 'emailCanonical', size: 320),
        Attribute::boolean(key: 'emailIsFree'),
        Attribute::boolean(key: 'emailIsDisposable'),
        Attribute::boolean(key: 'emailIsCorporate'),
        Attribute::boolean(key: 'emailIsCanonical'),
        Attribute::boolean(key: 'passwordPwned'),
    ],
    permissions: [Permission::create(Role::any()), Permission::read(Role::any()), Permission::update(Role::any())],
));

$database->createDocument('users', new Document([
    '$id' => 'php1',
    '$permissions' => [Permission::read(Role::any()), Permission::update(Role::user('php1')), Permission::delete(Role::user('php1'))],
    'name' => 'Zoë "Zed" O\'Neil',
    'email' => 'zoe@example.com',
    'phone' => '+14155550123',
    'status' => true,
    'labels' => ['vip', 'beta'],
    'passwordHistory' => [],
    'password' => '$argon2id$v=19$m=65536,t=4,p=3$c29tZXNhbHQ$fixturehash',
    'hash' => 'argon2',
    'hashOptions' => ['type' => 'argon2', 'memoryCost' => 65536, 'timeCost' => 4, 'threads' => 3],
    'passwordUpdate' => '2026-11-30T08:15:30.123+00:00',
    'prefs' => ['theme' => 'dark', 'ratio' => 1.5, 'count' => 3, 'nested' => ['a' => [1, 2]]],
    'registration' => '2026-01-02T03:04:05.678+00:00',
    'emailVerification' => true,
    'phoneVerification' => false,
    'reset' => false,
    'mfa' => true,
    'mfaRecoveryCodes' => ['code-one', 'code-two'],
    'impersonator' => false,
    'accessedAt' => '2026-12-01T00:00:00.000+00:00',
    'search' => 'php1 zoe@example.com +14155550123 Zoë',
    'emailCanonical' => 'zoe@example.com',
    'emailIsFree' => false,
    'emailIsDisposable' => false,
    'emailIsCorporate' => true,
    'emailIsCanonical' => true,
    'passwordPwned' => false,
]));

$recorder = new class () implements Preimages {
    public ?Preimage $preimage = null;

    public function capture(Preimage $preimage): void
    {
        $this->preimage ??= $preimage;
    }
};
$database->addHook($recorder);
$database->updateDocument('users', 'php1', new Document(['name' => 'Renamed by PHP']));

$before = $recorder->preimage?->before ?? throw new RuntimeException('No pre-image was given');
\file_put_contents(
    __DIR__.'/preimage_mariadb.json',
    \json_encode(['users' => ['php1' => $before->getArrayCopy()]], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR)."\n",
);
