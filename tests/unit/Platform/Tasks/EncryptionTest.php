<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Platform\Tasks\Encryption;
use Appwrite\Storage\Encryption as FileEncryption;
use Generator;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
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
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_V5'];

    /** @var array<string, string|false> */
    private array $environment = [];

    private string $root;

    private Local $device;

    private Keys $projectKeys;

    private DeletingDatabase $dbForKeys;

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

        $dbForKeys = (new DeletingDatabase(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('keys')
            ->setAuthorization(new Authorization());
        $dbForKeys->create();
        // CE's own collections: an image that extends this config adds collections these tests never create
        $collections = (include __DIR__ . '/../../../../app/config/collections.php')['console'];
        $dbForKeys->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $collections['projectKeys']['attributes'],
            indexes: $collections['projectKeys']['indexes'],
        ));
        $dbForKeys->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_values(\array_filter($collections['projects']['attributes'], fn ($attribute) => $attribute->key === 'encryptionKeyVersion')),
        ));
        $dbForKeys->getAuthorization()->skip(fn () => $dbForKeys->createDocument('projects', new Document(['$id' => 'project', 'encryptionKeyVersion' => 0])));
        $this->dbForKeys = $dbForKeys;
        $this->projectKeys = new Keys($dbForKeys, new Env());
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
        new Encryption()->action('true', '', 100, 'documents', 'current-version', 0, $database, fn () => $database, $provisioner, $this->projectKeys);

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
        $cipher = Cipher::generate();
        $envelope = ['key' => \base64_encode($cipher->wrap('first-key')), 'version' => '1'];
        $this->device->write($this->root . '/bucket/photo.png', new Stream($cipher->encrypt('pixels', 0, true)), 'image/png');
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

    public function testFilesWrappedByAProjectKeyAreLeftAsTheyAre(): void
    {
        // A file key wrapped by version 1 of the project's key, as the stored format holds it
        $this->projectKeys->create($this->project(), 1);
        $key = \random_bytes(32);
        $iv = \random_bytes(12);
        $tag = '';
        $wrapped = \openssl_encrypt($key, 'aes-256-gcm', $this->projectKeys->get($this->project(), 1), OPENSSL_RAW_DATA, $iv, $tag, 'appwrite/file-key/1|1|3|photo', 16);
        $envelope = ['key' => \base64_encode($iv . $wrapped . $tag), 'projectKey' => '1:1'];
        $this->device->write($this->root . '/bucket/photo.png', new Stream((new Cipher($key))->encrypt('pixels', 0, true)), 'image/png');
        $database = $this->bucket([
            'path' => $this->root . '/bucket/photo.png',
            'openSSLVersion' => null,
            'openSSLCipher' => Cipher::NAME,
            'metadata' => ['content_type' => 'image/png', 'encryption' => $envelope],
        ]);

        $this->reencrypt($database);

        $this->assertSame([], $database->stored, 'Rotating the server key leaves a key wrapped by a project key as it is');
        $this->assertSame('pixels', $this->download($database));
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

    public function testKeysOnlyRewrapRunsWithoutTheDataKey(): void
    {
        \putenv('_APP_OPENSSL_KEY_V5=' . \base64_encode(\random_bytes(32)));
        $project = new Document(['$id' => 'project7', '$sequence' => '7']);
        $key = $this->dbForKeys->getAuthorization()->skip(fn () => new Keys($this->dbForKeys, new Env('5'))->create($project, 1));
        $plain = new Keys($this->dbForKeys, new Env('5'))->get($project, 1);
        // The data key in use is not configured on this host; the master keys are
        \putenv('_APP_OPENSSL_KEY_V2');

        $this->backfill(true);

        \putenv('_APP_OPENSSL_KEY_V5');
        $this->assertSame('3', $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->getDocument('projectKeys', $key->getId()))->getAttribute('wrapperVersion'));
        $this->assertSame($plain, $this->projectKeys->get($project, 1));
    }

    public function testAFailedKeyBackfillRewrapsNothing(): void
    {
        \putenv('_APP_OPENSSL_KEY_V5=' . \base64_encode(\random_bytes(32)));
        $old = $this->dbForKeys->getAuthorization()->skip(fn () => new Keys($this->dbForKeys, new Env('5'))->create(new Document(['$id' => 'project7', '$sequence' => '7']), 1));
        $this->projectKeys->create($this->stored('project'), 1);
        $master = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        try {
            $this->backfill(true);
            $this->fail('A key that does not open must fail the run');
        } catch (\RuntimeException) {
        }

        \putenv('_APP_OPENSSL_KEY_V3=' . $master);
        $this->assertSame('5', $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->getDocument('projectKeys', $old->getId()))->getAttribute('wrapperVersion'));
    }

    public function testAKeyBackfillDryRunWritesNothing(): void
    {
        $this->backfill(false);

        $this->assertSame(0, $this->keyRows());
        $this->assertSame(0, $this->version('project'));
    }

    public function testAKeyBackfillCreatesKeyVersionOneForTheConsoleAndProjectsWithoutOne(): void
    {
        $this->addProject('keyed', 1);

        $this->backfill(true);

        $this->assertSame(32, \strlen($this->projectKeys->get(new Document(['$id' => 'console', '$sequence' => 'console']), 1)));
        $this->assertSame(32, \strlen($this->projectKeys->get($this->stored('project'), 1)));
        $this->assertSame(1, $this->version('project'));
        // A project that already had version 1 is left as it is
        $this->assertSame(2, $this->keyRows());
    }

    public function testAKeyBackfillFinishesAnInterruptedRun(): void
    {
        // A run stopped after the key and before the version
        $this->projectKeys->create($this->stored('project'), 1);
        $key = $this->projectKeys->get($this->stored('project'), 1);

        $this->backfill(true);
        $this->backfill(true);

        $this->assertSame(1, $this->version('project'));
        $this->assertSame($key, $this->projectKeys->get($this->stored('project'), 1));
        $this->assertSame(2, $this->keyRows());
    }

    public function testAKeyBackfillResumesAfterAProject(): void
    {
        $this->addProject('later', 0);

        $this->backfill(true, after: 'project');

        $this->assertSame(0, $this->version('project'));
        $this->assertSame(1, $this->version('later'));
        $this->assertSame(1, $this->keyRows());
    }

    public function testAKeyBackfillSkipsAProjectDeletedDuringTheRun(): void
    {
        // Deleted after the page was read, as an organization delete removes its keys before the project
        $this->dbForKeys->deleting = 'project';

        $this->backfill(true);

        $this->assertTrue($this->stored('project')->isEmpty());
        // Only the console's key
        $this->assertSame(1, $this->keyRows());
    }

    public function testAKeyBackfillWritesAProjectsKeyAndVersionTogether(): void
    {
        $this->dbForKeys->failVersion = true;

        try {
            $this->backfill(true);
            $this->fail('The version write must fail the run');
        } catch (\RuntimeException) {
        }

        $this->assertSame(0, $this->version('project'));
        // Only the console's key: the project's rolled back with its version
        $this->assertSame(1, $this->keyRows());
    }

    public function testAKeyBackfillFailsAProjectWhoseKeyDoesNotOpen(): void
    {
        $this->projectKeys->create($this->stored('project'), 1);
        $key = $this->projectKeys->get($this->stored('project'), 1);
        $master = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        try {
            $this->backfill(true);
            $this->fail('A key that does not open must fail the run');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('does not open for: project', $error->getMessage());
        }

        // Neither backfilled nor replaced
        $this->assertSame(0, $this->version('project'));
        \putenv('_APP_OPENSSL_KEY_V3=' . $master);
        $this->assertSame($key, $this->projectKeys->get($this->stored('project'), 1));
    }

    /**
     * Run `bin/encryption --only=keys` (backfill, then re-wrap) as the CLI does, with authorization off.
     */
    private function backfill(bool $commit, string $after = ''): void
    {
        $this->dbForKeys->getAuthorization()->disable();
        try {
            new Encryption()->action($commit ? 'true' : 'false', $after, 100, 'keys', 'current-version', 0, $this->dbForKeys, fn () => $this->dbForKeys, $this->createStub(Provisioner::class), $this->projectKeys);
        } finally {
            $this->dbForKeys->getAuthorization()->reset();
        }
    }

    private function addProject(string $id, int $version): void
    {
        $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->createDocument('projects', new Document(['$id' => $id, 'encryptionKeyVersion' => $version])));
    }

    private function stored(string $id): Document
    {
        $this->dbForKeys->purgeCachedDocument('projects', $id);

        return $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->getDocument('projects', $id));
    }

    private function version(string $id): int
    {
        return (int) $this->stored($id)->getAttribute('encryptionKeyVersion');
    }

    private function keyRows(): int
    {
        return $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->count('projectKeys'));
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
        new Encryption()->action('true', '', 100, 'files', 'current-version', 0, $database, fn () => $database, $this->createStub(Provisioner::class), $this->projectKeys, fn () => $this->device);
        \putenv('_APP_OPENSSL_KEY_V1');
    }

    /**
     * What a download does with the stored document, once the old key is gone.
     */
    private function download(CursorRecordingDatabase $database): string
    {
        $file = new Document($database->stored['bucket_3']['photo'] ?? $database->rows['bucket_3'][0]->getArrayCopy());

        return new FileEncryption($file, $this->bucketDocument(), $this->project(), $this->projectKeys)->decrypt((string) $this->device->read($file->getAttribute('path')));
    }

    /**
     * The project the doubles hold, as the task reads it.
     */
    private function project(): Document
    {
        return new Document(['$id' => 'project', '$sequence' => '1', 'encryptionKeyVersion' => 0]);
    }

    /**
     * The bucket the doubles hold the file in.
     */
    private function bucketDocument(): Document
    {
        return new Document(['$id' => 'bucket', '$sequence' => '3']);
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
    public function __construct(public readonly array $rows, private readonly array $collections, private readonly ?array $tables = null)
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

/**
 * Deletes a project after the cursor reads it and before the task sees it, or fails its version write.
 */
final class DeletingDatabase extends Database
{
    public ?string $deleting = null;

    public bool $failVersion = false;

    public function updateDocument(string $collection, string $id, Document $document): Document
    {
        if ($this->failVersion && $collection === 'projects') {
            throw new \RuntimeException('Version write failed');
        }

        return parent::updateDocument($collection, $id, $document);
    }

    public function cursor(string $collection, array $queries = [], int $batchSize = self::CURSOR_BATCH_SIZE, PermissionType $forPermission = PermissionType::Read): Generator
    {
        foreach (parent::cursor($collection, $queries, $batchSize, $forPermission) as $document) {
            if ($collection === 'projects' && $document->getId() === $this->deleting) {
                $this->deleteDocument('projects', $document->getId());
            }
            yield $document;
        }
    }
}
