<?php

declare(strict_types=1);

namespace Tests\Unit\Storage;

use Appwrite\Encryption\EnvWrapper;
use Appwrite\Encryption\ProjectKeys;
use Appwrite\Extend\Exception;
use Appwrite\Storage\Encryption;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Psr7\Stream;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device\Local;

final class EncryptionTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V3'];

    /** @var array<string, string|false> */
    private array $environment = [];

    private Database $dbForPlatform;

    private ProjectKeys $projectKeys;

    private string $root;

    private Local $device;

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=1');
        \putenv('_APP_OPENSSL_KEY_V1=first-key');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        $this->dbForPlatform = (new Database(new Memory(), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('files')
            ->setAuthorization(new Authorization());
        $this->dbForPlatform->create();

        $collections = Config::getParam('collections', [])['console'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $collections['projectKeys']['attributes'],
            indexes: $collections['projectKeys']['indexes'],
        ));
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_values(\array_filter($collections['projects']['attributes'], fn ($attribute) => $attribute->key === 'encryptionKeyVersion')),
        ));

        $this->projectKeys = new ProjectKeys($this->dbForPlatform, new EnvWrapper());

        $this->root = \sys_get_temp_dir() . '/storage-encryption-test-' . \bin2hex(\random_bytes(4));
        $this->device = new Local($this->root);
    }

    protected function tearDown(): void
    {
        $this->device->delete($this->root, true);
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testAKeyWrappedByTheMasterKeyStillDecrypts(): void
    {
        $project = $this->project('7');
        $envelope = [
            'key' => \base64_encode(($cipher = Cipher::generate())->wrap('first-key')),
            'version' => '1',
        ];
        $file = $this->store($this->file('photo', $envelope), $cipher, 'pixels');

        $this->assertSame('pixels', $this->read($file, $this->bucket('3'), $project));
        $this->assertTrue($this->row('7-1')->isEmpty(), 'Reading a file wrapped by the master key creates no project key');
    }

    public function testANewKeyIsWrappedByTheProjectKeyAndRoundTrips(): void
    {
        $project = $this->project('7');
        $bucket = $this->bucket('3');

        $envelope = Encryption::create($this->projectKeys, $project, $bucket, 'photo');

        $this->assertSame(['key', 'method', 'projectKey'], \array_keys($envelope));
        $this->assertSame('aes-256-gcm', $envelope['method']);
        $this->assertSame('7:1', $envelope['projectKey']);
        $this->assertFalse($this->row('7-1')->isEmpty(), 'The first write created the project key');

        $file = $this->store($this->file('photo', $envelope), Encryption::cipher($envelope, $this->projectKeys, $project, $bucket, 'photo'), 'pixels');

        $this->assertSame('pixels', $this->read($file, $bucket, $project));
    }

    public function testTheConsoleKeepsTheMasterKey(): void
    {
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);

        $envelope = Encryption::create($this->projectKeys, $console, $this->bucket('1'), 'photo');

        $this->assertSame(['key', 'version'], \array_keys($envelope));
        $this->assertSame('1', $envelope['version']);
        $this->assertTrue($this->row('console-1')->isEmpty(), 'No project key is created for the console');
    }

    public function testAKeyCopiedToAnotherBucketDoesNotUnwrap(): void
    {
        $project = $this->project('7');
        $envelope = Encryption::create($this->projectKeys, $project, $this->bucket('3'), 'photo');

        $this->assertDoesNotUnwrap($envelope, $project, $this->bucket('4'), 'photo');
    }

    public function testAKeyCopiedToAnotherFileDoesNotUnwrap(): void
    {
        $project = $this->project('7');
        $envelope = Encryption::create($this->projectKeys, $project, $this->bucket('3'), 'photo');

        $this->assertDoesNotUnwrap($envelope, $project, $this->bucket('3'), 'other');
    }

    public function testAKeyCopiedToAnotherProjectDoesNotUnwrap(): void
    {
        $envelope = Encryption::create($this->projectKeys, $this->project('7'), $this->bucket('3'), 'photo');
        $other = $this->project('8');
        Encryption::create($this->projectKeys, $other, $this->bucket('3'), 'other');

        $this->assertDoesNotUnwrap($envelope, $other, $this->bucket('3'), 'photo');
        // Naming the other project's key does not help: the key it was wrapped with is project 7's
        $this->assertDoesNotUnwrap(['projectKey' => '8:1'] + $envelope, $other, $this->bucket('3'), 'photo');
    }

    public function testRangesAndStreamsReadNewFilesSegmentBySegment(): void
    {
        $project = $this->project('7');
        $bucket = $this->bucket('3');
        $envelope = Encryption::create($this->projectKeys, $project, $bucket, 'video');
        // Three segments, the last one partial
        $plain = \random_bytes(Cipher::SEGMENT * 2 + 100);
        $file = $this->store($this->file('video', $envelope), Encryption::cipher($envelope, $this->projectKeys, $project, $bucket, 'video'), $plain);
        $encryption = new Encryption($file, $bucket, $project, $this->projectKeys);

        $this->assertTrue($encryption->isSegmented());
        $this->assertSame(\substr($plain, Cipher::SEGMENT - 10, 20), $encryption->range($this->device, Cipher::SEGMENT - 10, Cipher::SEGMENT + 9));

        $streamed = '';
        $encryption->stream($this->device, function (string $chunk) use (&$streamed): void {
            $streamed .= $chunk;
        });
        $this->assertSame($plain, $streamed);
    }

    /**
     * @param array<string, string> $envelope
     */
    private function assertDoesNotUnwrap(array $envelope, Document $project, Document $bucket, string $fileId): void
    {
        try {
            Encryption::cipher($envelope, $this->projectKeys, $project, $bucket, $fileId);
            $this->fail('The file key unwrapped outside the file it was created for');
        } catch (Exception $error) {
            $this->assertSame(Exception::GENERAL_SERVER_ERROR, $error->getType());
        }
    }

    private function project(string $sequence): Document
    {
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document([
            '$id' => 'project' . $sequence,
            'encryptionKeyVersion' => 0,
        ])));

        return new Document(['$id' => 'project' . $sequence, '$sequence' => $sequence, 'encryptionKeyVersion' => 0]);
    }

    private function bucket(string $sequence): Document
    {
        return new Document(['$id' => 'bucket' . $sequence, '$sequence' => $sequence]);
    }

    /**
     * @param array<string, string> $envelope
     */
    private function file(string $id, array $envelope): Document
    {
        return new Document([
            '$id' => $id,
            'path' => $this->root . '/' . $id,
            'openSSLCipher' => Cipher::NAME,
            'metadata' => ['encryption' => $envelope],
        ]);
    }

    /**
     * Encrypt the content with the file's key and write it where the file points, as an upload does.
     */
    private function store(Document $file, Cipher $cipher, string $plain): Document
    {
        $this->device->write($file->getAttribute('path'), new Stream($cipher->encrypt($plain, 0, true)), 'application/octet-stream');

        return $file->setAttribute('sizeOriginal', \strlen($plain));
    }

    private function read(Document $file, Document $bucket, Document $project): string
    {
        return new Encryption($file, $bucket, $project, $this->projectKeys)->decrypt((string) $this->device->read($file->getAttribute('path')));
    }

    private function row(string $id): Document
    {
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $id));
    }
}
