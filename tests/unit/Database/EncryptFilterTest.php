<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Encryption\Plaintext;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * Values written with the server key record its version and read by it, so values written under an older server key
 * stay readable until they are re-encrypted with a project key. New values are written with project keys
 * (tests/unit/Encryption/EncryptWriteTest.php).
 */
final class EncryptFilterTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_OLDEST'];

    /**
     * @var array<string, string|false>
     */
    private array $environment = [];

    private Database $database;

    protected function setUp(): void
    {
        require __DIR__ . '/../../../app/init/database/filters.php';

        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
            \putenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_V1=first-key');
        \putenv('_APP_OPENSSL_KEY_V2=second-key');

        $authorization = new Authorization();
        $authorization->disable();

        $this->database = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('encrypt')
            ->setAuthorization($authorization);
        $this->database->create();
        $this->database->createCollection(Collection::create(
            id: 'secrets',
            attributes: [Attribute::string(key: 'value', size: 4096, filters: ['encrypt'])],
        ));
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testServerKeyValuesReadByTheirRecordedVersion(): void
    {
        $this->store('first', $this->legacy('first-key', '1', 'plain one'));
        $this->store('second', $this->legacy('second-key', '2', 'plain two'));

        $this->assertSame('plain one', $this->read('first'));
        $this->assertSame('plain two', $this->read('second'));
    }

    public function testAValueThatIsNotEncryptedReadsOnlyWhereItIsAllowed(): void
    {
        $this->store('plain', 'plain text');
        $this->store('sealed', $this->legacy('first-key', '1', 'sealed text'));
        $this->assertFalse(Plaintext::accepts('secrets', 'value', 'plain text'));

        Plaintext::allow('secrets', 'value');

        $this->assertSame('plain text', $this->read('plain'));
        $this->assertSame('sealed text', $this->read('sealed'));
        $this->assertTrue(Plaintext::accepts('webhooks', 'signatureKey', '{"a":1}'));
        $this->assertTrue(Plaintext::accepts('webhooks', 'signatureKey', '{"key":"7:1"}'));
        $this->assertTrue(Plaintext::accepts('webhooks', 'signatureKey', '{"method":"call","data":"a"}'));
        $this->assertFalse(Plaintext::accepts('webhooks', 'signatureKey', '{"data":"a","iv":"b","tag":"c","key":"7:1"}'));
        $this->assertFalse(Plaintext::accepts('webhooks', 'httpPass', 'plain text'));
    }

    /**
     * A value as the server key wrote it before project keys: AES-128-GCM under `_APP_OPENSSL_KEY_V{version}`.
     */
    private function legacy(string $key, string $version, string $plain): string
    {
        $iv = \random_bytes(12);
        $tag = '';
        $data = \openssl_encrypt($plain, 'aes-128-gcm', $key, 0, $iv, $tag);

        return \json_encode(['data' => $data, 'method' => 'aes-128-gcm', 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag), 'version' => $version], JSON_UNESCAPED_SLASHES);
    }

    private function store(string $id, string $stored): void
    {
        // Through the adapter: the filter's encode runs even when filters are skipped, and would encrypt the stored value again
        $now = DateTime::now();
        $this->database->getAdapter()->createDocument($this->database->getCollection('secrets'), new Document([
            '$id' => $id,
            '$permissions' => [],
            '$createdAt' => $now,
            '$updatedAt' => $now,
            'value' => $stored,
        ]));
    }

    private function read(string $id): mixed
    {
        $this->database->purgeCachedDocument('secrets', $id);

        return $this->database->getDocument('secrets', $id)->getAttribute('value');
    }
}
