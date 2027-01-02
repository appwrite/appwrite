<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Provisioner;
use Appwrite\Encryption\CachePurge;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Platform\Tasks\Encryption;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Encryption\Fakes\CursorRecordingDatabase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Storage\Device\Local;

final class EncryptionTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3'];

    /** @var array<string, string|false> */
    private array $environment = [];

    private string $root;

    private Local $device;

    private Database $dbForKeys;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_OPENSSL_KEY_V1=first-key');
        \putenv('_APP_OPENSSL_KEY_V2=second-key');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));
        $this->root = \sys_get_temp_dir() . '/encryption-test-' . \bin2hex(\random_bytes(4));
        $this->device = new Local($this->root);

        $this->dbForKeys = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('keys')
            ->setAuthorization(new Authorization());
        $this->dbForKeys->create();
        // CE's own collections: an image that extends this config adds collections these tests never create
        $collections = (include __DIR__ . '/../../../../app/config/collections.php')['console'];
        $this->dbForKeys->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $collections['projectKeys']['attributes'],
            indexes: $collections['projectKeys']['indexes'],
        ));
        $this->dbForKeys->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_values(\array_filter($collections['projects']['attributes'], fn ($attribute) => $attribute->key === 'encryptionKeyVersion')),
        ));
        $this->projectKeys = new Keys($this->dbForKeys, new Env());
    }

    protected function tearDown(): void
    {
        $this->device->delete($this->root, true);
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testOnlyDatabasesWithTableMetadataAreWalked(): void
    {
        $database = new CursorRecordingDatabase(
            rows: [
                'projects' => [new Document(['$id' => 'project', '$sequence' => '1'])],
                'databases' => [
                    new Document(['$id' => 'tables', '$sequence' => '7', 'type' => 'tablesdb']),
                    new Document(['$id' => 'postgres', '$sequence' => '8', 'type' => 'postgresql']),
                    new Document(['$id' => 'orphan', '$sequence' => '9', 'type' => 'legacy']),
                ],
            ],
            collections: ['projects', 'databases', 'database_7'],
        );
        $provisioner = $this->createStub(Provisioner::class);
        $provisioner->method('tenant')->willReturn($database);

        // database_8 is a dedicated engine's, kept outside Appwrite's metadata, and database_9's collection is gone:
        // walking either throws `Collection not found` and ends the run before the project is done
        new Encryption()->action('true', '', '', 100, 'documents', 'current-version', 0, false, '', $database, new CachePurge([], []), fn () => $database, $provisioner, $this->projectKeys);

        $this->assertSame(['projects', 'databases', 'database_7'], $database->cursors);
    }
}
