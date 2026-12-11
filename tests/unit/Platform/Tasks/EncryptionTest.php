<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Provisioner;
use Appwrite\Encryption\EnvWrapper;
use Appwrite\Encryption\ProjectKeys;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Platform\Tasks\Encryption;
use Appwrite\Storage\Encryption as FileEncryption;
use Generator;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound as NotFoundException;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Authorization;
use Utopia\Psr7\Stream;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device\Local;

final class EncryptionTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_V4', '_APP_OPENSSL_KEY_V5'];

    /** @var array<string, string|false> */
    private array $environment = [];

    private string $root;

    private Local $device;

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_OPENSSL_KEY_V1=first-key');
        \putenv('_APP_OPENSSL_KEY_V2=second-key');
        // Master keys that wrap project keys; version 4 is the one new wraps use in these tests
        foreach (['3', '4', '5'] as $version) {
            \putenv('_APP_OPENSSL_KEY_V' . $version . '=' . \base64_encode(\random_bytes(32)));
        }
        $this->root = \sys_get_temp_dir() . '/encryption-test-' . \bin2hex(\random_bytes(4));
        $this->device = new Local($this->root);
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
        new Encryption()->action('true', '', 100, 'documents', $database, fn () => $database, $provisioner);

        $this->assertSame(['projects', 'databases', 'database_7'], $database->cursors);
    }

    public function testWholeFileEnvelopesAreReadableWithOnlyTheCurrentKey(): void
    {
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $this->device->write($this->root . '/bucket/photo.png', new Stream(OpenSSL::encrypt('pixels', OpenSSL::CIPHER_AES_128_GCM, 'first-key', 0, $iv, $tag)), 'image/png');
        $database = $this->bucket([
            'path' => $this->root . '/bucket/photo.png',
            'openSSLVersion' => '1',
            'openSSLCipher' => OpenSSL::CIPHER_AES_128_GCM,
            'openSSLTag' => \bin2hex($tag ?? ''),
            'openSSLIV' => \bin2hex($iv),
        ]);

        $this->reencrypt($database);

        $this->assertSame('pixels', $this->download($database));
        $this->assertSame('png', \pathinfo($database->stored['bucket_3']['photo']['path'], PATHINFO_EXTENSION));
        $this->assertSame([$database->stored['bucket_3']['photo']['path']], $this->objects());
    }

    public function testSegmentedFilesKeepTheirBytesAndAreReadableWithOnlyTheCurrentKey(): void
    {
        \putenv('_APP_OPENSSL_KEY_CURRENT=1');
        $envelope = FileEncryption::create();
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        $this->device->write($this->root . '/bucket/photo.png', new Stream(FileEncryption::cipher($envelope)->encrypt('pixels', 0, true)), 'image/png');
        $database = $this->bucket([
            'path' => $this->root . '/bucket/photo.png',
            'openSSLVersion' => '1',
            'openSSLCipher' => Cipher::NAME,
            'metadata' => ['content_type' => 'image/png', 'encryption' => $envelope],
        ]);

        $this->reencrypt($database);

        $this->assertSame('pixels', $this->download($database));
        $this->assertSame([$this->root . '/bucket/photo.png'], $this->objects());
    }

    public function testAFileDeletedMidRewriteLeavesNoNewObject(): void
    {
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $this->device->write($this->root . '/bucket/photo.png', new Stream(OpenSSL::encrypt('pixels', OpenSSL::CIPHER_AES_128_GCM, 'first-key', 0, $iv, $tag)), 'image/png');
        $database = $this->bucket([
            'path' => $this->root . '/bucket/photo.png',
            'openSSLVersion' => '1',
            'openSSLCipher' => OpenSSL::CIPHER_AES_128_GCM,
            'openSSLTag' => \bin2hex($tag ?? ''),
            'openSSLIV' => \bin2hex($iv),
        ]);
        $database->deleted = ['photo'];

        $this->reencrypt($database);

        // The delete endpoint removes the object its document pointed at; nothing the task wrote is left behind
        $this->assertSame([$this->root . '/bucket/photo.png'], $this->objects());
    }

    public function testABucketWhoseTableIsGoneDoesNotStopTheProject(): void
    {
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $this->device->write($this->root . '/bucket/photo.png', new Stream(OpenSSL::encrypt('pixels', OpenSSL::CIPHER_AES_128_GCM, 'first-key', 0, $iv, $tag)), 'image/png');
        $database = new CursorRecordingDatabase(
            rows: [
                'projects' => [new Document(['$id' => 'project', '$sequence' => '1'])],
                'buckets' => [
                    new Document(['$id' => 'dropped', '$sequence' => '2']),
                    new Document(['$id' => 'bucket', '$sequence' => '3']),
                ],
                'bucket_3' => [new Document([
                    '$id' => 'photo',
                    '$sequence' => '1',
                    'mimeType' => 'image/png',
                    'sizeOriginal' => 6,
                    'path' => $this->root . '/bucket/photo.png',
                    'openSSLVersion' => '1',
                    'openSSLCipher' => OpenSSL::CIPHER_AES_128_GCM,
                    'openSSLTag' => \bin2hex($tag ?? ''),
                    'openSSLIV' => \bin2hex($iv),
                ])],
            ],
            // bucket_2 keeps its metadata row but its table was dropped: querying it throws `Collection not found`
            collections: ['projects', 'buckets', 'bucket_2', 'bucket_3'],
            tables: ['projects', 'buckets', 'bucket_3'],
        );

        $this->reencrypt($database);

        $this->assertSame('pixels', $this->download($database));
    }

    public function testProjectKeysOnAnOlderMasterKeyVersionAreRewrapped(): void
    {
        $dbForPlatform = $this->keyStore();
        $old = new ProjectKeys($dbForPlatform, new EnvWrapper('3'));
        $current = new ProjectKeys($dbForPlatform, new EnvWrapper('4'));
        $old->create($this->project('7'), 1);
        $old->create($this->project('8'), 1);
        $current->create($this->project('7'), 2);
        $keys = [$old->get($this->project('7'), 1), $old->get($this->project('8'), 1), $current->get($this->project('7'), 2)];
        $before = $this->keyRows($dbForPlatform);
        $project = $dbForPlatform->getDocument('projects', 'project7')->getArrayCopy();

        $this->rewrapKeys($dbForPlatform, 'true');
        \putenv('_APP_OPENSSL_KEY_V3');

        $after = $this->keyRows($dbForPlatform);
        // Read through the cache that held the rows before the run, with the old master key removed
        $this->assertSame($keys, [$current->get($this->project('7'), 1), $current->get($this->project('8'), 1), $current->get($this->project('7'), 2)]);
        $this->assertSame(['7-1' => '4', '7-2' => '4', '8-1' => '4'], \array_map(fn (array $row) => $row['wrapperVersion'], $after));
        $this->assertSame($before['7-2'], $after['7-2']);
        foreach (['7-1', '8-1'] as $id) {
            $this->assertNotSame($before[$id]['wrappedKey'], $after[$id]['wrappedKey']);
            $this->assertSame(
                \array_diff_key($before[$id], ['wrappedKey' => true, 'wrapperVersion' => true]),
                \array_diff_key($after[$id], ['wrappedKey' => true, 'wrapperVersion' => true]),
            );
        }
        $this->assertSame($project, $dbForPlatform->getDocument('projects', 'project7')->getArrayCopy());
    }

    public function testASecondRewrapChangesNoProjectKey(): void
    {
        $dbForPlatform = $this->keyStore();
        new ProjectKeys($dbForPlatform, new EnvWrapper('3'))->create($this->project('7'), 1);
        $this->rewrapKeys($dbForPlatform, 'true');
        $first = $this->keyRows($dbForPlatform);

        $this->rewrapKeys($dbForPlatform, 'true');

        // Each wrap draws a new IV, so a key wrapped again would show a different wrappedKey
        $this->assertSame($first, $this->keyRows($dbForPlatform));
    }

    public function testDryRunCountsProjectKeysPerOlderMasterKeyVersionAndChangesNothing(): void
    {
        $dbForPlatform = $this->keyStore();
        new ProjectKeys($dbForPlatform, new EnvWrapper('3'))->create($this->project('7'), 1);
        new ProjectKeys($dbForPlatform, new EnvWrapper('3'))->create($this->project('8'), 1);
        new ProjectKeys($dbForPlatform, new EnvWrapper('5'))->create($this->project('9'), 1);
        new ProjectKeys($dbForPlatform, new EnvWrapper('4'))->create($this->project('9'), 2);
        $before = $this->keyRows($dbForPlatform);

        $this->rewrapKeys($dbForPlatform, 'false');

        $this->assertSame($before, $this->keyRows($dbForPlatform));
        // What the dry run reports: versions 3 and 5 must stay configured, version 4 is current
        $this->assertSame(['3' => 2, '5' => 1], new ProjectKeys($dbForPlatform, new EnvWrapper('4'))->pendingRewraps());
    }

    public function testAProjectKeyWhoseMasterKeyIsGoneIsLeftAsItIs(): void
    {
        $dbForPlatform = $this->keyStore();
        $old = new ProjectKeys($dbForPlatform, new EnvWrapper('3'));
        $old->create($this->project('7'), 1);
        new ProjectKeys($dbForPlatform, new EnvWrapper('5'))->create($this->project('8'), 1);
        $key = $old->get($this->project('7'), 1);
        $master = (string) \getenv('_APP_OPENSSL_KEY_V3');
        $before = $this->keyRows($dbForPlatform);
        \putenv('_APP_OPENSSL_KEY_V3');

        $this->rewrapKeys($dbForPlatform, 'true');

        $after = $this->keyRows($dbForPlatform);
        $this->assertSame($before['7-1'], $after['7-1']);
        // The run goes on past it
        $this->assertSame('4', $after['8-1']['wrapperVersion']);
        $this->assertSame(['3' => 1], new ProjectKeys($dbForPlatform, new EnvWrapper('4'))->pendingRewraps());
        \putenv('_APP_OPENSSL_KEY_V3=' . $master);
        $this->assertSame($key, $old->get($this->project('7'), 1));
    }

    /**
     * A platform database holding the key rows and one project, with authorization off as the CLI runs it.
     */
    private function keyStore(): Database
    {
        $authorization = new Authorization();
        $authorization->disable();

        $dbForPlatform = new Database(new Memory(), new Cache(new MemoryCache()))
            ->setDatabase('appwrite')
            ->setNamespace('keys')
            ->setAuthorization($authorization);
        $dbForPlatform->create();

        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        $dbForPlatform->createCollection(Collection::create(id: 'projects', attributes: [
            Attribute::string(key: 'region', size: 64),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
        ]));
        $dbForPlatform->createDocument('projects', new Document(['$id' => 'project7', 'region' => 'default', 'encryptionKeyVersion' => 1]));

        return $dbForPlatform;
    }

    private function project(string $sequence): Document
    {
        return new Document(['$id' => 'project' . $sequence, '$sequence' => $sequence]);
    }

    /**
     * @return array<string, array<string, mixed>> Each stored key row by id
     */
    private function keyRows(Database $dbForPlatform): array
    {
        $rows = [];
        foreach ($dbForPlatform->find('projectKeys') as $row) {
            $rows[$row->getId()] = $row->getArrayCopy();
        }
        \ksort($rows);

        return $rows;
    }

    private function rewrapKeys(Database $dbForPlatform, string $commit): void
    {
        new Encryption()->action($commit, '', 100, 'keys', $dbForPlatform, fn () => $dbForPlatform, $this->createStub(Provisioner::class), null, new EnvWrapper('4'));
    }

    /**
     * @param array<string, mixed> $file
     */
    private function bucket(array $file): CursorRecordingDatabase
    {
        return new CursorRecordingDatabase(
            rows: [
                'projects' => [new Document(['$id' => 'project', '$sequence' => '1'])],
                'buckets' => [new Document(['$id' => 'bucket', '$sequence' => '3'])],
                'bucket_3' => [new Document(['$id' => 'photo', '$sequence' => '1', 'mimeType' => 'image/png', 'sizeOriginal' => 6, ...$file])],
            ],
            collections: ['projects', 'buckets', 'bucket_3'],
        );
    }

    private function reencrypt(CursorRecordingDatabase $database): void
    {
        // The console and the project share this double, so the file is met twice: the second visit must change nothing
        new Encryption()->action('true', '', 100, 'files', $database, fn () => $database, $this->createStub(Provisioner::class), fn () => $this->device);
        \putenv('_APP_OPENSSL_KEY_V1');
    }

    /**
     * What a download does with the stored document, once the old key is gone.
     */
    private function download(CursorRecordingDatabase $database): string
    {
        $file = new Document($database->stored['bucket_3']['photo']);

        return new FileEncryption($file)->decrypt((string) $this->device->read($file->getAttribute('path')));
    }

    /**
     * @return list<string>
     */
    private function objects(): array
    {
        return \glob($this->root . '/bucket/*') ?: [];
    }
}

final class CursorRecordingDatabase extends Database
{
    /** @var list<string> */
    public array $cursors = [];

    /**
     * @param array<string, list<Document>> $rows
     * @param list<string> $collections Collections with a metadata row
     * @param list<string>|null $tables Collections with a table, when not every metadata row has one
     */
    public function __construct(private readonly array $rows, private readonly array $collections, private readonly ?array $tables = null)
    {
    }

    #[\Override]
    public function findCollection(string $collection): ?Collection
    {
        return \in_array($collection, $this->collections, true) ? Collection::fromArray(['$id' => $collection]) : null;
    }

    #[\Override]
    public function collectionExists(string $collection, ?string $database = null): bool
    {
        return \in_array($collection, $this->tables ?? $this->collections, true);
    }

    /** @var array<string, array<string, array<string, mixed>>> */
    public array $stored = [];

    /** @var list<string> Ids deleted by another request once the task has read them */
    public array $deleted = [];

    #[\Override]
    public function updateDocument(string $collection, string $id, Document $document): Document
    {
        foreach ($this->rows[$collection] ?? [] as $row) {
            if ($row->getId() === $id && !\in_array($id, $this->deleted, true)) {
                $this->stored[$collection][$id] = \array_merge($this->stored[$collection][$id] ?? $row->getArrayCopy(), $document->getArrayCopy());

                return new Document($this->stored[$collection][$id]);
            }
        }

        return new Document();
    }

    #[\Override]
    public function cursor(string $collection, array $queries = [], int $batchSize = self::CURSOR_BATCH_SIZE, PermissionType $forPermission = PermissionType::Read): Generator
    {
        if (!\in_array($collection, $this->tables ?? $this->collections, true)) {
            throw new NotFoundException('Collection not found');
        }

        $this->cursors[] = $collection;

        yield from $this->rows[$collection] ?? [];
    }
}
