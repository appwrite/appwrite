<?php

declare(strict_types=1);

namespace Tests\Unit\Storage;

use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Extend\Exception;
use Appwrite\Storage\Encryption;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Profiler\Log;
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

    private Keys $projectKeys;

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

        $this->start(new Memory());

        $this->root = \sys_get_temp_dir() . '/storage-encryption-test-' . \bin2hex(\random_bytes(4));
        $this->device = new Local($this->root);
    }

    /**
     * A platform database on the adapter, with the collections project keys are read from.
     */
    private function start(Adapter $adapter): void
    {
        $this->dbForPlatform = (new Database($adapter, new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('files')
            ->setAuthorization(new Authorization());
        $this->dbForPlatform->create();

        // CE's own collections: an image that extends this config adds collections these tests never create
        $collections = (include __DIR__ . '/../../../app/config/collections.php')['console'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $collections['projectKeys']['attributes'],
            indexes: $collections['projectKeys']['indexes'],
        ));
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projects',
            attributes: \array_values(\array_filter($collections['projects']['attributes'], fn ($attribute) => $attribute->key === 'encryptionKeyVersion')),
        ));

        $this->projectKeys = new Keys($this->dbForPlatform, new Env());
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

        $this->assertSame('pixels', $this->read($file, $project));
        $this->assertTrue($this->row('7-1')->isEmpty(), 'Reading a file wrapped by the master key creates no project key');
    }

    public function testAKeyWrappedByTheProjectKeyDecrypts(): void
    {
        $project = $this->project('7');
        [$envelope, $cipher] = $this->wrap($project);
        $file = $this->store($this->file('photo', $envelope), $cipher, 'pixels');

        $this->assertSame('pixels', $this->read($file, $project));
    }

    public function testANewKeyIsWrappedByTheProjectKeyAndRoundTrips(): void
    {
        $project = $this->keyedProject('7');

        $envelope = Encryption::create($this->projectKeys, $project);

        $this->assertSame(['key', 'projectKey'], \array_keys($envelope));
        $this->assertSame('7:1', $envelope['projectKey']);

        $file = $this->store($this->file('photo', $envelope), Encryption::cipher($envelope, $this->projectKeys, $project, 'photo'), 'pixels');

        $this->assertSame('pixels', $this->read($file, $project));
    }

    public function testANewKeyOfAProjectWithoutAKeyIsRefused(): void
    {
        $project = $this->project('7');

        try {
            Encryption::create($this->projectKeys, $project);
            $this->fail('A file key was made for a project without a key');
        } catch (Exception $error) {
            $this->assertSame(Exception::GENERAL_SERVER_ERROR, $error->getType());
            $this->assertStringContainsString('has no encryption key version', $error->getMessage());
        }
        $this->assertTrue($this->row('7-1')->isEmpty(), 'A write creates no project key');
    }

    public function testANewKeyIsWrappedByTheVersionTheProjectIsAt(): void
    {
        $project = $this->keyedProject('7');
        $this->projectKeys->create($project, 2);
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projects', 'project7', new Document(['encryptionKeyVersion' => 2])));

        $current = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projects', 'project7'));
        $this->assertSame('7:2', Encryption::create($this->projectKeys, $current)['projectKey']);
        $this->assertSame('7:1', Encryption::create($this->projectKeys, $project)['projectKey'], 'A project read before the rotation keeps its version, which still opens');
    }

    public function testANewKeyTakesItsVersionFromTheProjectWithoutReadingItsRow(): void
    {
        $this->start(new SQLite(new \PDO('sqlite::memory:', options: [\PDO::ATTR_ERRMODE => \PDO::ERRMODE_EXCEPTION])));
        $project = $this->keyedProject('7');
        $this->dbForPlatform->setProfiling(true);

        $envelope = Encryption::create($this->projectKeys, $project);
        Encryption::cipher($envelope, $this->projectKeys, $project, 'photo');

        $this->assertSame('7:1', $envelope['projectKey']);
        $this->assertSame([], $this->projectsQueries());
    }

    public function testAProjectReadWithoutItsVersionTakesItFromItsRow(): void
    {
        $this->start(new SQLite(new \PDO('sqlite::memory:', options: [\PDO::ATTR_ERRMODE => \PDO::ERRMODE_EXCEPTION])));
        $this->keyedProject('7');
        $this->dbForPlatform->setProfiling(true);

        // Read with a select that left the version out, or cached before the project had a key
        foreach ([[], ['encryptionKeyVersion' => 0]] as $version) {
            $this->dbForPlatform->getProfiler()?->reset();
            $project = new Document(['$id' => 'project7', '$sequence' => '7', ...$version]);

            $this->assertSame('7:1', Encryption::create($this->projectKeys, $project)['projectKey']);
            $this->assertCount(1, $this->projectsQueries());
        }
    }

    public function testTheConsoleKeepsTheServerKey(): void
    {
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);
        $this->projectKeys->create($console, 1);

        $envelope = Encryption::create($this->projectKeys, $console);

        $this->assertSame(['key', 'version'], \array_keys($envelope));
        $this->assertSame('1', $envelope['version']);
        $this->assertArrayNotHasKey('projectKey', $envelope, 'Its own key, for its encrypted values, wraps no file key');
    }

    /**
     * A file key is wrapped with no bound context: the same envelope opens for any file of its project.
     */
    public function testAKeyMovedToAnotherFileOfItsProjectUnwraps(): void
    {
        $project = $this->project('7');
        [$envelope, $cipher] = $this->wrap($project);
        $file = $this->store($this->file('photo', $envelope), $cipher, 'pixels');

        $moved = Encryption::cipher($envelope, $this->projectKeys, $project, 'other');

        $this->assertSame('pixels', $moved->decrypt((string) $this->device->read($file->getAttribute('path')), 0, true));
    }

    public function testAKeyCopiedToAnotherProjectDoesNotUnwrap(): void
    {
        [$envelope] = $this->wrap($this->project('7'));
        $other = $this->project('8');
        $this->projectKeys->create($other, 1);

        $this->assertDoesNotUnwrap($envelope, $other, 'photo');
        // Naming the other project's key does not help: the key it was wrapped with is project 7's
        $this->assertDoesNotUnwrap(['projectKey' => '8:1'] + $envelope, $other, 'photo');
    }

    public function testAnEnvelopeWithOtherFieldsDoesNotUnwrap(): void
    {
        $project = $this->project('7');
        [$envelope] = $this->wrap($project);

        $this->assertDoesNotUnwrap($envelope + ['method' => 'aes-256-gcm'], $project, 'photo');
        $this->assertDoesNotUnwrap($envelope + ['version' => '1'], $project, 'photo');
    }

    public function testAnEnvelopeWithAnyProjectKeyFieldNeverFallsBackToTheMasterKey(): void
    {
        $project = $this->project('7');
        $legacy = ['key' => \base64_encode(Cipher::generate()->wrap('first-key')), 'version' => '1'];

        // As Rust does: a projectKey field, whatever its value, is a project envelope
        foreach ([null, '', 7, ['7', '1']] as $projectKey) {
            $this->assertDoesNotUnwrap(['key' => $legacy['key'], 'projectKey' => $projectKey], $project, 'photo');
            $this->assertDoesNotUnwrap($legacy + ['projectKey' => $projectKey], $project, 'photo');
        }
    }

    public function testRangesAndStreamsReadNewFilesSegmentBySegment(): void
    {
        $project = $this->project('7');
        [$envelope, $cipher] = $this->wrap($project);
        // Three segments, the last one partial
        $plain = \random_bytes(Cipher::SEGMENT * 2 + 100);
        $file = $this->store($this->file('video', $envelope), $cipher, $plain);
        $encryption = new Encryption($file, $project, $this->projectKeys);

        $this->assertTrue($encryption->isSegmented());
        $this->assertSame(\substr($plain, Cipher::SEGMENT - 10, 20), $encryption->range($this->device, Cipher::SEGMENT - 10, Cipher::SEGMENT + 9));

        $streamed = '';
        $encryption->stream($this->device, function (string $chunk) use (&$streamed): void {
            $streamed .= $chunk;
        });
        $this->assertSame($plain, $streamed);
    }

    /**
     * @param array<string, mixed> $envelope
     */
    private function assertDoesNotUnwrap(array $envelope, Document $project, string $fileId): void
    {
        try {
            Encryption::cipher($envelope, $this->projectKeys, $project, $fileId);
            $this->fail('The file key unwrapped outside the project it was created for');
        } catch (Exception $error) {
            $this->assertSame(Exception::GENERAL_SERVER_ERROR, $error->getType());
        }
    }

    /**
     * A file key wrapped by version 1 of the project's key with no additional authenticated data, in the stored format: the envelope and the key.
     *
     * @return array{array<string, string>, Cipher}
     */
    private function wrap(Document $project): array
    {
        if ($this->row($project->getSequence() . '-1')->isEmpty()) {
            $this->projectKeys->create($project, 1);
        }
        $key = \random_bytes(32);
        $iv = \random_bytes(12);
        $tag = '';
        $wrapped = \openssl_encrypt($key, 'aes-256-gcm', $this->projectKeys->get($project, 1), OPENSSL_RAW_DATA, $iv, $tag, '', 16);

        return [
            ['key' => \base64_encode($iv . $wrapped . $tag), 'projectKey' => $project->getSequence() . ':1'],
            new Cipher($key),
        ];
    }

    private function project(string $sequence): Document
    {
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document([
            '$id' => 'project' . $sequence,
            '$sequence' => $sequence,
            'encryptionKeyVersion' => 0,
        ])));

        return new Document(['$id' => 'project' . $sequence, '$sequence' => $sequence, 'encryptionKeyVersion' => 0]);
    }

    /**
     * A project as creation makes it: key version 1, recorded on its row.
     */
    private function keyedProject(string $sequence): Document
    {
        $project = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document([
            '$id' => 'project' . $sequence,
            '$sequence' => $sequence,
            'encryptionKeyVersion' => 1,
        ])));
        $this->projectKeys->create($project, 1);

        return $project;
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

    private function read(Document $file, Document $project): string
    {
        return new Encryption($file, $project, $this->projectKeys)->decrypt((string) $this->device->read($file->getAttribute('path')));
    }

    /**
     * The statements run on the platform's `projects` table since profiling was turned on or reset.
     *
     * @return list<string>
     */
    private function projectsQueries(): array
    {
        $queries = \array_map(fn (Log $log): string => $log->query, $this->dbForPlatform->getProfiler()?->getLogs() ?? []);

        return \array_values(\array_filter($queries, fn (string $query): bool => \str_contains($query, 'files_projects')));
    }

    private function row(string $id): Document
    {
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $id));
    }
}
