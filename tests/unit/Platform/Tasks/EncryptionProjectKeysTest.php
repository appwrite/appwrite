<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Factory;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Platform\Tasks\Encryption;
use Appwrite\Storage\Encryption as FileEncryption;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Event\DispatcherHook;
use Utopia\Database\Event\Document\Found;
use Utopia\Database\Filter\Callback;
use Utopia\Database\Filter\Registry as Filters;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Registry\Registry;
use Utopia\Storage\Cipher;

/**
 * `bin/encryption --to=project-keys`: values without a project `key` move onto their project's key.
 */
final class EncryptionProjectKeysTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3', '_APP_REGION'];

    private const string GLOBAL_KEY = 'global-key';

    private const string HOST = 'database_db_main';

    /** @var array<string, string|false> */
    private array $environment = [];

    private mixed $register = null;

    private Database $dbForPlatform;

    private Database $dbForProject;

    private Document $project;

    private Document $bucket;

    /** @var list<int> */
    private array $pauses = [];

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_OPENSSL_KEY_V2=' . self::GLOBAL_KEY);
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));
        \putenv('_APP_REGION=default');

        // Databases built by the real factory, as the task gets them, with the registry the encrypt filter reads
        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $connection = new ConnectedMemory();
            $pools->add(new Pool(new Stack(), $name, 4, static fn (): Adapter => $connection, 1.0));
        }
        $cache = new Cache(new MemoryCache());
        $register = new Registry();
        $register->set('pools', fn () => $pools);
        $register->set('cache', fn () => $cache);
        $register->set('databaseFactory', fn () => fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $this->register = $GLOBALS['register'] ?? null;
        $GLOBALS['register'] = $register;

        // Tasks run with authorization disabled, as app/cli.php sets it up
        $factory = new Factory($pools, $cache, new Authorization()->disable());
        $this->dbForPlatform = $factory->platform();
        $this->dbForPlatform->create();
        $this->collection($this->dbForPlatform, 'projects', [
            Attribute::string(key: 'region', size: 128),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
            Attribute::string(key: 'smtp', size: 16384, filters: ['json', 'encrypt']),
        ]);
        $this->collection($this->dbForPlatform, 'webhooks', [
            Attribute::string(key: 'projectInternalId', size: 128),
            Attribute::string(key: 'httpPass', size: 16384, filters: ['encrypt']),
        ]);
        $this->collection($this->dbForPlatform, 'schedules', [
            Attribute::string(key: 'resourceType', size: 100),
            Attribute::string(key: 'projectId', size: 128),
            Attribute::string(key: 'projectInternalId', size: 128),
            Attribute::string(key: 'region', size: 10),
            Attribute::string(key: 'data', size: 16384, filters: ['encrypt']),
        ]);
        $this->collection($this->dbForPlatform, 'users', [Attribute::string(key: 'password', size: 16384, filters: ['encrypt'])]);
        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));

        // After `bin/encryption --only=keys`, which runs before values move: the console and the project have key version 1
        $this->project = $this->raw($this->dbForPlatform, 'projects', ['$id' => 'project', 'region' => 'default', 'encryptionKeyVersion' => 1, 'smtp' => null]);
        $projectKeys = new Keys($this->dbForPlatform, new Env());
        $projectKeys->create(new Document(['$id' => 'console', '$sequence' => 'console']), 1);
        $projectKeys->create($this->project, 1);

        $this->dbForProject = $factory->project(new Document([
            '$id' => 'project',
            '$sequence' => $this->project->getSequence(),
            'database' => 'mysql://' . self::HOST,
        ]));
        $this->dbForProject->create();
        $this->collection($this->dbForProject, 'databases', [Attribute::string(key: 'type', size: 128)]);
        $this->collection($this->dbForProject, 'variables', [Attribute::string(key: 'value', size: 8192, filters: ['encrypt'])]);
        $this->collection($this->dbForProject, 'tokens', [
            Attribute::string(key: 'secret', size: 512, filters: ['encrypt']),
            Attribute::datetime(key: 'expire'),
        ]);
        $this->collection($this->dbForProject, 'buckets', [Attribute::string(key: 'name', size: 128)]);
        $this->bucket = $this->dbForProject->createDocument('buckets', new Document(['$id' => 'photos', 'name' => 'photos']));
        $this->collection($this->dbForProject, 'bucket_' . $this->bucket->getSequence(), [
            Attribute::string(key: 'openSSLCipher', size: 64),
            Attribute::string(key: 'openSSLVersion', size: 64),
            Attribute::string(key: 'metadata', size: 16384, filters: ['json']),
        ]);
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;

        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testDryRunCountsValuesWithoutAProjectKeyAndWritesNothing(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'second', 'value' => $this->legacy('two')]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $this->keyed()]);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => $this->legacy('pass')]);
        $before = $this->stored();

        $found = $this->move(commit: false);

        $this->assertSame(3, $found);
        $this->assertSame($before, $this->stored());
    }

    public function testLegacyValuesMoveOntoTheProjectsKey(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => $this->legacy('pass')]);

        $moved = $this->move(commit: true);

        $this->assertSame(2, $moved);
        $this->assertSame($this->project->getSequence() . ':1', $this->envelope($this->dbForProject, 'variables', 'first', 'value')['key'] ?? null);
        $this->assertSame($this->project->getSequence() . ':1', $this->envelope($this->dbForPlatform, 'webhooks', 'hook', 'httpPass')['key'] ?? null);
        $this->assertSame('one', $this->dbForProject->getDocument('variables', 'first')->getAttribute('value'));
        $this->assertSame('pass', $this->dbForPlatform->getDocument('webhooks', 'hook')->getAttribute('httpPass'));
    }

    public function testAProjectWithoutAKeyIsNotMovedAndFailsTheRun(): void
    {
        $this->dbForPlatform->deleteDocument('projectKeys', $this->project->getSequence() . '-1');
        $this->dbForPlatform->updateDocument('projects', 'project', new Document(['encryptionKeyVersion' => 0]));
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => $this->legacy('pass')]);
        $before = $this->stored();

        foreach ([false, true] as $commit) {
            try {
                $this->move(commit: $commit);
                $this->fail('A project without a key must fail the run');
            } catch (\RuntimeException $error) {
                $this->assertStringContainsString('--only=keys', $error->getMessage());
                $this->assertStringContainsString('project', $error->getMessage());
            }
        }

        $this->assertSame($before, $this->stored());
        $this->assertTrue($this->keyRow()->isEmpty());
        $this->assertSame(0, $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('encryptionKeyVersion'));
    }

    public function testTheConsoleWithoutItsKeyIsNotMovedAndFailsTheRun(): void
    {
        $this->dbForPlatform->deleteDocument('projectKeys', 'console-1');
        $this->raw($this->dbForPlatform, 'users', ['$id' => 'admin', 'password' => $legacy = $this->legacy('hash')]);

        try {
            $this->move(commit: true);
            $this->fail('The console without its key must fail the run');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString('console', $error->getMessage());
        }

        $this->assertSame($legacy, $this->envelopeRaw($this->dbForPlatform, 'users', 'admin', 'password'));
        $this->assertTrue($this->dbForPlatform->getDocument('projectKeys', 'console-1')->isEmpty());
    }

    public function testAMovedValueIsEncryptedOnce(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);

        $this->move(commit: true);

        // Writing the stored ciphertext back through the filter would encrypt it a second time and read back as JSON
        $this->dbForProject->purgeCachedDocument('variables', 'first');
        $this->assertSame('one', $this->dbForProject->getDocument('variables', 'first')->getAttribute('value'));
    }

    public function testTheConsolesOwnRowsMoveOntoTheConsoleKey(): void
    {
        $this->raw($this->dbForPlatform, 'users', ['$id' => 'admin', 'password' => $this->legacy('hash')]);

        $moved = $this->move(commit: true);

        $this->assertSame(1, $moved);
        $this->assertSame('console:1', $this->envelope($this->dbForPlatform, 'users', 'admin', 'password')['key'] ?? null);
        $this->assertSame('hash', $this->dbForPlatform->getDocument('users', 'admin')->getAttribute('password'));
    }

    public function testValuesThatAlreadyNameAKeyAreNotRewritten(): void
    {
        $keyed = $this->keyed();
        $this->raw($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $keyed]);

        $moved = $this->move(commit: true);

        $this->assertSame(0, $moved);
        $this->assertSame($keyed, $this->dbForProject->skipFilters(fn () => $this->dbForProject->getDocument('variables', 'keyed'))->getAttribute('value'));
    }

    public function testRotatingTheGlobalKeyLeavesValuesUnderAProjectKeyAlone(): void
    {
        $keyed = $this->keyed();
        $this->raw($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $keyed]);

        $found = new Encryption()->action('false', '', 100, 'documents', Encryption::TO_CURRENT_VERSION, 0, $this->dbForPlatform, fn () => $this->dbForProject, $this->createStub(Provisioner::class), new Keys($this->dbForPlatform, new Env()));

        // A value under a project key records the master key version, which is not a global key version to rotate
        $this->assertSame(0, $found);
        $this->assertSame($keyed, $this->dbForProject->skipFilters(fn () => $this->dbForProject->getDocument('variables', 'keyed'))->getAttribute('value'));
    }

    public function testASecondRunHasNothingLeftToMove(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => $this->legacy('pass')]);
        $this->move(commit: true);
        $after = $this->stored();

        $this->assertSame(0, $this->move(commit: true));
        $this->assertSame(0, $this->move(commit: false));
        $this->assertSame($after, $this->stored());
    }

    public function testMovingAValueKeepsTheRowsUpdatedAt(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one'), '$updatedAt' => '2020-01-01T00:00:00.000+00:00']);

        $this->move(commit: true);

        $this->assertSame('2020-01-01T00:00:00.000+00:00', $this->dbForProject->getDocument('variables', 'first')->getUpdatedAt());
    }

    public function testPausesOnceAfterEachBatchThatWrote(): void
    {
        foreach (['a', 'b', 'c', 'd', 'e'] as $id) {
            $this->raw($this->dbForProject, 'variables', ['$id' => $id, 'value' => $this->legacy($id)]);
        }

        $this->move(commit: true, batch: 2, pause: 250);

        // Five rows in batches of two are three batches, each of which wrote
        $this->assertSame([250, 250, 250], $this->pauses);

        $this->pauses = [];
        $this->move(commit: true, batch: 2, pause: 250);

        $this->assertSame([], $this->pauses);
    }

    public function testTokensThatExpireOnTheirOwnAreLeftOnTheGlobalKey(): void
    {
        $expiring = 'short';
        $this->raw($this->dbForProject, 'tokens', ['$id' => 'expiring', 'secret' => $this->legacy('short'), 'expire' => '2099-01-01T00:00:00.000+00:00']);
        $this->raw($this->dbForProject, 'tokens', ['$id' => 'lasting', 'secret' => $this->legacy('long'), 'expire' => null]);
        $expiring = $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret');

        $moved = $this->move(commit: true);

        $this->assertSame(1, $moved);
        $this->assertArrayNotHasKey('key', $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret'));
        $this->assertSame($expiring, $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret'));
        $this->assertArrayHasKey('key', $this->envelope($this->dbForProject, 'tokens', 'lasting', 'secret'));
    }

    public function testFileKeysMoveOntoTheProjectKeyAndStillOpenTheFile(): void
    {
        $cipher = Cipher::generate();
        $stored = $cipher->encrypt('pixels', 0, true);
        $this->file('photo', $cipher);

        $moved = $this->move(commit: true, only: 'files');

        $file = $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'photo');
        $envelope = $file->getAttribute('metadata')['encryption'];
        $this->assertSame(1, $moved);
        $this->assertSame($this->project->getSequence() . ':1', $envelope['projectKey'] ?? null);
        $this->assertNull($file->getAttribute('openSSLVersion'));
        $this->assertSame('2020-01-01T00:00:00.000+00:00', $file->getUpdatedAt());
        // The stored bytes are not rewritten: the same file key opens them, now unwrapped by the project key
        $this->assertSame('pixels', FileEncryption::cipher($envelope, new Keys($this->dbForPlatform, new Env()), $this->project, $this->bucket, 'photo')->decrypt($stored, 0, true));
    }

    public function testASecondRunHasNoFileKeyLeftToMove(): void
    {
        $this->file('photo', Cipher::generate());
        $this->move(commit: true, only: 'files');
        $after = $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'photo')->getArrayCopy();

        $this->assertSame(0, $this->move(commit: false, only: 'files'));
        $this->assertSame(0, $this->move(commit: true, only: 'files'));
        $this->dbForProject->purgeCachedDocument('bucket_' . $this->bucket->getSequence(), 'photo');
        $this->assertSame($after, $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'photo')->getArrayCopy());
    }

    public function testAFileKeyThatDoesNotOpenIsLeftAndNotCounted(): void
    {
        // Wrapped by a server key version this server does not have
        $this->file('photo', Cipher::generate(), version: '9');
        $before = $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'photo')->getAttribute('metadata');

        $moved = $this->move(commit: true, only: 'files');

        $this->assertSame(0, $moved);
        $this->assertSame($before, $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'photo')->getAttribute('metadata'));
    }

    public function testAFileDeletedMidRunIsSkippedAndTheRunGoesOn(): void
    {
        $this->file('photo', Cipher::generate());
        $this->file('video', Cipher::generate());
        $bucket = 'bucket_' . $this->bucket->getSequence();
        // Deleted after the task's page of files is read and before its key is written
        $deleted = false;
        $this->dbForProject->addHook(new DispatcherHook()->on(Found::class, function (Found $event) use ($bucket, &$deleted): void {
            if ($deleted || $event->collection !== $bucket) {
                return;
            }
            $deleted = true;
            $this->dbForProject->deleteDocument($bucket, 'photo');
        }));

        $moved = $this->move(commit: true, only: 'files');

        $this->assertSame(1, $moved);
        $this->assertTrue($this->dbForProject->getDocument($bucket, 'photo')->isEmpty());
        $this->assertArrayHasKey('projectKey', $this->dbForProject->getDocument($bucket, 'video')->getAttribute('metadata')['encryption']);
    }

    public function testAFileKeyMoveKeepsMetadataWrittenSinceTheFileWasRead(): void
    {
        $this->file('photo', Cipher::generate());
        $bucket = 'bucket_' . $this->bucket->getSequence();
        // Written after the task's page of files is read and before its key is written
        $written = false;
        $this->dbForProject->addHook(new DispatcherHook()->on(Found::class, function (Found $event) use ($bucket, &$written): void {
            if ($written || $event->collection !== $bucket) {
                return;
            }
            $written = true;
            $metadata = $this->dbForProject->getDocument($bucket, 'photo')->getAttribute('metadata');
            $this->dbForProject->updateDocument($bucket, 'photo', new Document(['metadata' => [...$metadata, 'content_type' => 'image/png']]));
        }));

        $this->assertSame(1, $this->move(commit: true, only: 'files'));

        $this->dbForProject->purgeCachedDocument($bucket, 'photo');
        $metadata = $this->dbForProject->getDocument($bucket, 'photo')->getAttribute('metadata');
        $this->assertSame('image/png', $metadata['content_type'] ?? null);
        $this->assertArrayHasKey('projectKey', $metadata['encryption']);
    }

    public function testTheProjectsOwnRowIsCountedWhenItsValuesMove(): void
    {
        $this->dbForPlatform->getAdapter()->updateDocument($this->dbForPlatform->getCollection('projects'), 'project', new Document([
            ...$this->dbForPlatform->getAdapter()->getDocument($this->dbForPlatform->getCollection('projects'), 'project')->getArrayCopy(),
            'smtp' => $this->legacy('{"enabled":true}'),
        ]), true);
        $this->dbForPlatform->purgeCachedDocument('projects', 'project');

        $found = $this->move(commit: false);
        $moved = $this->move(commit: true);

        // The project's own row holds encrypted values like any other platform row
        $this->assertSame(1, $found);
        $this->assertSame(1, $moved);
        $this->assertSame($this->project->getSequence() . ':1', \json_decode((string) $this->envelopeRaw($this->dbForPlatform, 'projects', 'project', 'smtp'), true)['key'] ?? null);
        $this->assertSame(['enabled' => true], $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('smtp'));
    }

    public function testADryRunDoesNotCountAFileKeyThatDoesNotOpen(): void
    {
        $this->file('photo', Cipher::generate(), version: '9');
        $this->file('other', Cipher::generate());

        $this->assertSame(1, $this->move(commit: false, only: 'files'));
    }

    public function testAMalformedFileKeyEnvelopeIsLeftAndNotCounted(): void
    {
        $this->dbForProject->createDocument('bucket_' . $this->bucket->getSequence(), new Document([
            '$id' => 'broken',
            'openSSLCipher' => Cipher::NAME,
            'openSSLVersion' => '2',
            'metadata' => ['encryption' => ['key' => ['not', 'a', 'string'], 'version' => '2']],
        ]));
        $this->file('photo', Cipher::generate());

        $this->assertSame(1, $this->move(commit: false, only: 'files'));
        $this->assertSame(1, $this->move(commit: true, only: 'files'));
        $this->assertSame(['key' => ['not', 'a', 'string'], 'version' => '2'], $this->dbForProject->getDocument('bucket_' . $this->bucket->getSequence(), 'broken')->getAttribute('metadata')['encryption']);
    }

    public function testPausesOnceAfterEachBatchOfFileKeys(): void
    {
        foreach (['a', 'b', 'c'] as $id) {
            $this->file($id, Cipher::generate());
        }

        $this->move(commit: true, batch: 2, pause: 250, only: 'files');

        $this->assertSame([250, 250], $this->pauses);
    }

    public function testABackupScheduleIsFoundByItsProjectIdAndLeftByTheConsole(): void
    {
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'function', 'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'projectId' => 'project', 'projectInternalId' => $this->project->getSequence(), 'region' => 'default', 'data' => $this->legacy('{}')]);
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'backup', 'resourceType' => Encryption::SCHEDULE_BACKUP, 'projectId' => 'project', 'projectInternalId' => '', 'region' => 'default', 'data' => $this->legacy('{}')]);
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'elsewhere', 'resourceType' => Encryption::SCHEDULE_BACKUP, 'projectId' => 'project', 'projectInternalId' => '', 'region' => 'other', 'data' => $this->legacy('{}')]);

        // Each schedule is counted once, by its project's walk: the console walk leaves both to it
        $this->assertSame(2, $this->move(commit: false, task: new BackupOwner($this->dbForPlatform)));
        $this->assertSame('', $this->dbForPlatform->getDocument('schedules', 'backup')->getAttribute('projectInternalId'));
    }

    public function testEmptyValuesStoredAsTheyAreAreNotLegacyValues(): void
    {
        // The filter stores an empty value as it is, in every collection
        $this->dbForPlatform->getAdapter()->updateDocument($this->dbForPlatform->getCollection('projects'), 'project', new Document([
            ...$this->dbForPlatform->getAdapter()->getDocument($this->dbForPlatform->getCollection('projects'), 'project')->getArrayCopy(),
            'smtp' => '[]',
        ]), true);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'empty', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => '']);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'empty', 'value' => '{}']);

        $this->assertSame(0, $this->move(commit: false));
        $this->assertSame(0, $this->move(commit: true));

        $this->assertSame('[]', $this->envelopeRaw($this->dbForPlatform, 'projects', 'project', 'smtp'));
        $this->assertSame('', $this->envelopeRaw($this->dbForPlatform, 'webhooks', 'empty', 'httpPass'));
        $this->assertSame('{}', $this->envelopeRaw($this->dbForProject, 'variables', 'empty', 'value'));
    }

    private function move(bool $commit, int $batch = 100, int $pause = 0, string $only = 'documents', ?Encryption $task = null): int
    {
        $provisioner = $this->createStub(Provisioner::class);

        return ($task ?? new Encryption())->action(
            $commit ? 'true' : 'false',
            '',
            $batch,
            $only,
            Encryption::TO_PROJECT_KEYS,
            $pause,
            $this->dbForPlatform,
            fn () => $this->dbForProject,
            $provisioner,
            new Keys($this->dbForPlatform, new Env()),
            sleep: function (int $milliseconds): void {
                $this->pauses[] = $milliseconds;
            },
        );
    }

    /**
     * A segmented file whose key is wrapped by a server key version, as uploads stored it before project keys.
     */
    private function file(string $id, Cipher $cipher, string $version = '2'): void
    {
        $master = (string) \getenv('_APP_OPENSSL_KEY_V' . $version);
        $this->dbForProject->withPreserveDates(true, fn () => $this->dbForProject->createDocument('bucket_' . $this->bucket->getSequence(), new Document([
            '$id' => $id,
            '$updatedAt' => '2020-01-01T00:00:00.000+00:00',
            'openSSLCipher' => Cipher::NAME,
            'openSSLVersion' => $version,
            'metadata' => ['encryption' => ['key' => \base64_encode($cipher->wrap($master === '' ? 'not-this-servers-key' : $master)), 'version' => $version]],
        ])));
    }

    private function envelopeRaw(Database $database, string $collection, string $id, string $attribute): mixed
    {
        $database->purgeCachedDocument($collection, $id);

        return $database->getAdapter()->getDocument($database->getCollection($collection), $id)->getAttribute($attribute);
    }

    /**
     * @param list<Attribute> $attributes
     */
    private function collection(Database $database, string $id, array $attributes): void
    {
        $database->createCollection(Collection::create(id: $id, attributes: $attributes, permissions: [], documentSecurity: false));
    }

    /**
     * Store a row with its encrypted attributes as given, the way rows written before project keys hold them.
     * This handle's own `encrypt` passes values through; every other handle still encrypts.
     *
     * @param array<string, mixed> $attributes
     */
    private function raw(Database $database, string $collection, array $attributes): Document
    {
        $filters = $database->getFilters();
        $database->setFilters(new Filters()->register(new Callback('encrypt', fn (mixed $value) => $value, fn (mixed $value) => $value)));

        try {
            return $database->withPreserveDates(true, fn () => $database->createDocument($collection, new Document($attributes)));
        } finally {
            $database->setFilters($filters);
        }
    }

    /**
     * A value as the encrypt filter stored it before project keys: under the global key, without `key`.
     */
    private function legacy(string $plain): string
    {
        $iv = \random_bytes(12);
        $tag = '';
        $data = \openssl_encrypt($plain, 'aes-128-gcm', self::GLOBAL_KEY, 0, $iv, $tag);

        return (string) \json_encode(['data' => $data, 'method' => 'aes-128-gcm', 'iv' => \bin2hex($iv), 'tag' => \bin2hex($tag), 'version' => '2'], JSON_UNESCAPED_SLASHES);
    }

    /**
     * A value that already names a project key. Its bytes are never decrypted by the move.
     */
    private function keyed(): string
    {
        return (string) \json_encode([
            'data' => \base64_encode(\random_bytes(16)),
            'method' => 'aes-256-gcm',
            'iv' => \bin2hex(\random_bytes(12)),
            'tag' => \bin2hex(\random_bytes(16)),
            'version' => '3',
            'key' => $this->project->getSequence() . ':1',
        ], JSON_UNESCAPED_SLASHES);
    }

    /**
     * @return array<string, mixed>
     */
    private function envelope(Database $database, string $collection, string $id, string $attribute): array
    {
        $raw = $database->getAuthorization()->skip(fn () => $database->skipFilters(fn () => $database->getDocument($collection, $id)));

        return (array) \json_decode((string) $raw->getAttribute($attribute), true);
    }

    private function keyRow(): Document
    {
        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->project->getSequence() . '-1'));
    }

    /**
     * Every stored row of the fixture, raw, to tell whether a run wrote anything.
     *
     * @return array<string, mixed>
     */
    private function stored(): array
    {
        $rows = [];
        foreach ([[$this->dbForPlatform, 'projects'], [$this->dbForPlatform, 'webhooks'], [$this->dbForPlatform, 'schedules'], [$this->dbForPlatform, 'users'], [$this->dbForProject, 'variables'], [$this->dbForProject, 'tokens']] as [$database, $collection]) {
            $rows[$collection] = \array_map(
                fn (Document $row) => $row->getArrayCopy(),
                $database->getAuthorization()->skip(fn () => $database->skipFilters(fn () => $database->find($collection))),
            );
        }

        return $rows;
    }
}

/**
 * The task with the owner rule #17467 adds for Cloud's backup schedules: the project named by `projectId`.
 */
final class BackupOwner extends Encryption
{
    public function __construct(private readonly Database $platform)
    {
        parent::__construct();
    }

    protected function owner(Database $database, string $collection, array $keys, Document $raw): ?string
    {
        if ($collection === 'schedules' && $raw->getAttribute('resourceType') === self::SCHEDULE_BACKUP) {
            return (string) $this->platform->getDocument('projects', (string) $raw->getAttribute('projectId'))->getSequence();
        }

        return parent::owner($database, $collection, $keys, $raw);
    }
}
