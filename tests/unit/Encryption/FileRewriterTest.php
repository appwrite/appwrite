<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\FileRewriter;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Storage\Encryption as FileEncryption;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Encryption\Fakes\CursorRecordingDatabase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Psr7\Stream;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device\Local;

final class FileRewriterTest extends TestCase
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
        $wrapped = \openssl_encrypt($key, 'aes-256-gcm', $this->projectKeys->get($this->project(), 1), OPENSSL_RAW_DATA, $iv, $tag, '', 16);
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

    public function testAnEnvelopeWithANullProjectKeyIsNeverRotated(): void
    {
        // Readers treat any projectKey field as a project envelope, so rotation must leave it too
        $envelope = ['key' => \base64_encode(Cipher::generate()->wrap('first-key')), 'version' => '1', 'projectKey' => null];
        $file = [
            'path' => $this->root . '/bucket/photo.png',
            'openSSLVersion' => '1',
            'openSSLCipher' => Cipher::NAME,
            'metadata' => ['content_type' => 'image/png', 'encryption' => $envelope],
        ];

        $found = new FileRewriter($this->projectKeys, false, 100, 0)->rewrite($this->project(), $this->bucket($file), $this->device);
        $database = $this->bucket($file);
        $this->reencrypt($database);

        $this->assertSame(0, $found);
        $this->assertSame([], $database->stored);
    }

    public function testAFileWithAMalformedEnvelopeDoesNotStopTheOthers(): void
    {
        $cipher = Cipher::generate();
        $this->device->write($this->root . '/bucket/photo.png', new Stream($cipher->encrypt('pixels', 0, true)), 'image/png');
        $file = ['path' => $this->root . '/bucket/photo.png', 'openSSLVersion' => '1', 'openSSLCipher' => Cipher::NAME];
        $database = new CursorRecordingDatabase(
            rows: [
                'projects' => [new Document(['$id' => 'project', '$sequence' => '1'])],
                'buckets' => [new Document(['$id' => 'bucket', '$sequence' => '3'])],
                'bucket_3' => [
                    new Document(['$id' => 'broken', '$sequence' => '1', 'metadata' => ['encryption' => 'not an envelope'], ...$file]),
                    new Document(['$id' => 'photo', '$sequence' => '2', 'metadata' => ['encryption' => ['key' => \base64_encode($cipher->wrap('first-key')), 'version' => '1']], ...$file]),
                ],
            ],
            collections: ['projects', 'buckets', 'bucket_3'],
        );

        $this->reencrypt($database);

        $this->assertSame(['photo'], \array_keys($database->stored['bucket_3']));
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

    /**
     * A whole-file envelope has no key of its own: the rewriter gives it one, a new file key as an upload's.
     */
    #[DataProvider('projectKeyVersions')]
    public function testAProjectsWholeFileEnvelopeGetsAKeyWrappedByItsProjectKey(int $version, string $read): void
    {
        $this->dbForKeys->getAuthorization()->skip(fn () => $this->dbForKeys->createDocument('projects', new Document([
            '$id' => 'project',
            '$sequence' => '1',
            'encryptionKeyVersion' => $version,
        ])));
        if ($version > 0) {
            $this->projectKeys->create($this->project(), $version);
        }
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $path = $this->root . '/bucket/photo.png';
        $this->device->write($path, new Stream(OpenSSL::encrypt('pixels', OpenSSL::CIPHER_AES_128_GCM, 'first-key', 0, $iv, $tag)), 'image/png');

        $database = $this->bucket([
            'path' => $path,
            'openSSLVersion' => '1',
            'openSSLCipher' => OpenSSL::CIPHER_AES_128_GCM,
            'openSSLTag' => \bin2hex($tag ?? ''),
            'openSSLIV' => \bin2hex($iv),
        ]);

        new FileRewriter($this->projectKeys, true, 100, 0)->rewrite($this->project(), $database, $this->device);

        $this->assertSame('pixels', $this->download($database));
        $stored = $database->stored['bucket_3']['photo'] ?? null;
        $this->assertSame($read, $stored['metadata']['encryption']['projectKey'] ?? '');
        $this->assertNull($stored['openSSLVersion'] ?? null);
        // Refused without a project key: the old object is all there is, and still what the file points at
        $this->assertSame([$stored['path'] ?? $path], $this->objects());
    }

    public static function projectKeyVersions(): \Iterator
    {
        yield 'a project with a key' => [1, '1:1'];
        yield 'a project without a key is skipped' => [0, ''];
    }

    public function testFilesPauseAfterEveryBatchRewritten(): void
    {
        $files = [];
        foreach (['a', 'b', 'c'] as $sequence => $id) {
            $cipher = Cipher::generate();
            $this->device->write($this->root . '/bucket/' . $id . '.png', new Stream($cipher->encrypt('pixels', 0, true)), 'image/png');
            $files[] = new Document([
                '$id' => $id,
                '$sequence' => (string) ($sequence + 1),
                'path' => $this->root . '/bucket/' . $id . '.png',
                'openSSLVersion' => '1',
                'openSSLCipher' => Cipher::NAME,
                'metadata' => ['encryption' => ['key' => \base64_encode($cipher->wrap('first-key')), 'version' => '1']],
            ]);
        }
        $database = new CursorRecordingDatabase(
            rows: [
                'projects' => [new Document(['$id' => 'project', '$sequence' => '1'])],
                'buckets' => [new Document(['$id' => 'bucket', '$sequence' => '3'])],
                'bucket_3' => $files,
            ],
            collections: ['projects', 'buckets', 'bucket_3'],
        );
        $rewriter = new class ($this->projectKeys, true, 2, 250) extends FileRewriter {
            /** @var list<int> */
            public array $pauses = [];

            #[\Override]
            protected function wait(int $milliseconds): void
            {
                $this->pauses[] = $milliseconds;
            }
        };

        $rewriter->rewrite($this->project(), $database, $this->device);

        // Three files in batches of two: one full batch rewritten, so one wait

        $this->assertCount(3, $database->stored['bucket_3']);
        $this->assertSame([250], $rewriter->pauses);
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
        new FileRewriter($this->projectKeys, true, 100, 0)->rewrite($this->project(), $database, $this->device);
        \putenv('_APP_OPENSSL_KEY_V1');
    }

    /**
     * What a download does with the stored document, once the old key is gone.
     */
    private function download(CursorRecordingDatabase $database): string
    {
        $file = new Document($database->stored['bucket_3']['photo'] ?? $database->rows['bucket_3'][0]->getArrayCopy());

        return new FileEncryption($file, $this->project(), $this->projectKeys)->decrypt((string) $this->device->read($file->getAttribute('path')));
    }

    /**
     * The project the doubles hold, as the rewriter reads it.
     */
    private function project(): Document
    {
        return new Document(['$id' => 'project', '$sequence' => '1', 'encryptionKeyVersion' => 0]);
    }

    /**
     * @return list<string>
     */
    private function objects(): array
    {
        return \glob($this->root . '/bucket/*') ?: [];
    }
}
