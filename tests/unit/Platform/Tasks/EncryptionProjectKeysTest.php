<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Factory;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Cipher as ProjectCipher;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Platform\Tasks\Encryption;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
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

    /** The project's connection */
    private LockingMemory $connection;

    private Database $dbForPlatform;

    private Database $dbForProject;

    /** @var array<string, Database> Databases of the projects beside `project`, by project ID */
    private array $others = [];

    private Document $project;

    private Document $bucket;

    /** @var list<int> */
    private array $pauses = [];

    /** @var list<string> What the last run said of values it can never move */
    private array $warnings = [];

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
            $connection = new LockingMemory();
            $this->connection = $connection;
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
        $this->collection($this->dbForPlatform, 'users', [
            Attribute::string(key: 'password', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'mfaRecoveryCodes', size: 16384, array: true, filters: ['encrypt']),
        ]);
        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));

        // After `migrate`, which runs before values move: the console and the project have key version 1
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
                $this->assertStringContainsString('`migrate`', $error->getMessage());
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

    public function testEachItemOfAnArrayIsCountedAsAValue(): void
    {
        $this->raw($this->dbForPlatform, 'users', ['$id' => 'admin', 'mfaRecoveryCodes' => [$this->legacy('one'), $this->legacy('two'), $this->legacy('three')]]);

        $this->assertSame(3, $this->move(commit: false));
        $this->assertSame(3, $this->move(commit: true));

        $this->assertSame(['one', 'two', 'three'], $this->dbForPlatform->getDocument('users', 'admin')->getAttribute('mfaRecoveryCodes'));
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

        $found = new Encryption()->action('false', '', '', 100, 'documents', Encryption::TO_CURRENT_VERSION, 0, $this->dbForPlatform, fn () => $this->dbForProject, $this->createStub(Provisioner::class), new Keys($this->dbForPlatform, new Env()));

        // A value under a project key records the master key version, which is not a global key version to rotate
        $this->assertSame(0, $found);
        $this->assertSame($keyed, $this->dbForProject->skipFilters(fn () => $this->dbForProject->getDocument('variables', 'keyed'))->getAttribute('value'));
    }

    public function testAValueWithANullKeyIsNeitherMovedNorRotated(): void
    {
        // Readers treat any key field as naming a project key, so both modes must leave it too
        $value = (string) \json_encode(['key' => null, 'version' => '1'] + (array) \json_decode($this->legacy('one'), true), JSON_UNESCAPED_SLASHES);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'null', 'value' => $value]);

        $moved = $this->move(commit: false);
        $rotated = new Encryption()->action('false', '', '', 100, 'documents', Encryption::TO_CURRENT_VERSION, 0, $this->dbForPlatform, fn () => $this->dbForProject, $this->createStub(Provisioner::class), new Keys($this->dbForPlatform, new Env()));

        $this->assertSame(0, $moved);
        $this->assertSame(0, $rotated);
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

    public function testFileKeysStayOnTheServerKey(): void
    {
        // Storage cannot open a file key under a project key yet, and moving never rotates
        $this->file('photo', Cipher::generate(), version: '3');
        $bucket = 'bucket_' . $this->bucket->getSequence();
        $before = $this->dbForProject->getDocument($bucket, 'photo')->getArrayCopy();

        $this->assertSame(0, $this->move(commit: false, only: ''));
        $this->assertSame(0, $this->move(commit: true, only: ''));

        $this->dbForProject->purgeCachedDocument($bucket, 'photo');
        $this->assertSame($before, $this->dbForProject->getDocument($bucket, 'photo')->getArrayCopy());
    }

    public function testTheProjectsOwnRowIsCountedWhenItsValuesMove(): void
    {
        $this->setSmtp($this->legacy('{"enabled":true}'));

        $found = $this->move(commit: false);
        $moved = $this->move(commit: true);

        // The project's own row holds encrypted values like any other platform row
        $this->assertSame(1, $found);
        $this->assertSame(1, $moved);
        $this->assertSame($this->project->getSequence() . ':1', \json_decode((string) $this->envelopeRaw($this->dbForPlatform, 'projects', 'project', 'smtp'), true)['key'] ?? null);
        $this->assertSame(['enabled' => true], $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('smtp'));
    }

    public function testABackupScheduleMovesOntoTheKeyOfTheProjectItNames(): void
    {
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'function', 'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'projectId' => 'project', 'projectInternalId' => $this->project->getSequence(), 'region' => 'default', 'data' => $this->legacy('{"hour":3}')]);
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'backup', 'resourceType' => Encryption::SCHEDULE_BACKUP, 'projectId' => 'project', 'projectInternalId' => '', 'region' => 'default', 'data' => $this->legacy('{"hour":3}')]);
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'elsewhere', 'resourceType' => Encryption::SCHEDULE_BACKUP, 'projectId' => 'project', 'projectInternalId' => '', 'region' => 'other', 'data' => $this->legacy('{"hour":3}')]);

        // Each schedule is counted once, by its project's walk: the console walk leaves both to it
        $this->assertSame(2, $this->move(commit: false));
        $this->assertSame(2, $this->move(commit: true));

        $this->assertSame($this->project->getSequence() . ':1', $this->envelope($this->dbForPlatform, 'schedules', 'backup', 'data')['key'] ?? null);
        $this->assertSame('{"hour":3}', $this->dbForPlatform->getDocument('schedules', 'backup')->getAttribute('data'));
        $this->assertSame('', $this->dbForPlatform->getDocument('schedules', 'backup')->getAttribute('projectInternalId'));
        // A backup schedule of another region is left to that region's run
        $this->assertArrayNotHasKey('key', $this->envelope($this->dbForPlatform, 'schedules', 'elsewhere', 'data'));
    }

    public function testAScheduleWithoutAnInternalIdMovesOntoTheKeyOfTheProjectItNames(): void
    {
        $sequence = $this->project->getSequence();
        $schedule = ['projectId' => 'project', 'region' => 'default', 'data' => $this->legacy('{"hour":3}')];
        foreach ([SCHEDULE_RESOURCE_TYPE_FUNCTION, SCHEDULE_RESOURCE_TYPE_EXECUTION, SCHEDULE_RESOURCE_TYPE_MESSAGE] as $type) {
            $this->raw($this->dbForPlatform, 'schedules', [...$schedule, '$id' => $type, 'resourceType' => $type, 'projectInternalId' => null]);
        }
        // Left by a deleted project of the same ID
        $this->raw($this->dbForPlatform, 'schedules', [...$schedule, '$id' => 'deleted', 'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'projectInternalId' => '999']);

        $this->assertSame(3, $this->move(commit: false));
        $this->assertSame(3, $this->move(commit: true));

        foreach ([SCHEDULE_RESOURCE_TYPE_FUNCTION, SCHEDULE_RESOURCE_TYPE_EXECUTION, SCHEDULE_RESOURCE_TYPE_MESSAGE] as $type) {
            $this->assertSame($sequence . ':1', $this->envelope($this->dbForPlatform, 'schedules', $type, 'data')['key'] ?? null, $type);
            $this->assertSame('{"hour":3}', $this->dbForPlatform->getDocument('schedules', $type)->getAttribute('data'), $type);
        }
        $this->assertArrayNotHasKey('key', $this->envelope($this->dbForPlatform, 'schedules', 'deleted', 'data'));
    }

    public function testAnInterruptedRunIsFinishedByTheNext(): void
    {
        foreach (['a', 'b', 'c'] as $id) {
            $this->raw($this->dbForProject, 'variables', ['$id' => $id, 'value' => $this->legacy($id)]);
        }

        try {
            $this->move(commit: true, batch: 1, pause: 250, sleep: fn () => throw new \LogicException('interrupted'));
            $this->fail('The run is interrupted after its first row');
        } catch (\LogicException) {
        }
        $first = $this->envelope($this->dbForProject, 'variables', 'a', 'value');
        $this->assertArrayHasKey('key', $first);
        $this->assertArrayNotHasKey('key', $this->envelope($this->dbForProject, 'variables', 'b', 'value'));

        $this->assertSame(2, $this->move(commit: true));

        $this->assertSame($first, $this->envelope($this->dbForProject, 'variables', 'a', 'value'), 'A moved value is not written again');
        foreach (['a', 'b', 'c'] as $id) {
            $this->assertSame($id, $this->dbForProject->getDocument('variables', $id)->getAttribute('value'));
        }
    }

    public function testARunResumesAfterTheProjectItNames(): void
    {
        $this->raw($this->dbForPlatform, 'users', ['$id' => 'admin', 'password' => $this->legacy('hash')]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $before = $this->stored();

        // The console and `project` are done: neither is walked again
        $this->assertSame(0, $this->move(commit: true, after: 'project'));

        $this->assertSame($before, $this->stored());
    }

    public function testProjectIdMovesThatProjectAlone(): void
    {
        $other = $this->other('other');
        $databases = ['project' => $this->dbForProject, 'other' => $this->others['other']];
        foreach (['project' => $this->project, 'other' => $other] as $id => $project) {
            $sequence = $project->getSequence();
            $this->raw($databases[$id], 'variables', ['$id' => 'first', 'value' => $this->legacy($id)]);
            $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook-' . $id, 'projectInternalId' => $sequence, 'httpPass' => $this->legacy($id)]);
            $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'schedule-' . $id, 'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION, 'projectId' => $id, 'projectInternalId' => $sequence, 'region' => 'default', 'data' => $this->legacy($id)]);
        }
        $this->raw($this->dbForPlatform, 'users', ['$id' => 'admin', 'password' => $this->legacy('hash')]);
        $rest = fn (): array => [
            'smtp' => $this->envelopeRaw($this->dbForPlatform, 'projects', 'other', 'smtp'),
            'httpPass' => $this->envelopeRaw($this->dbForPlatform, 'webhooks', 'hook-other', 'httpPass'),
            'data' => $this->envelopeRaw($this->dbForPlatform, 'schedules', 'schedule-other', 'data'),
            'value' => $this->envelopeRaw($databases['other'], 'variables', 'first', 'value'),
            'password' => $this->envelopeRaw($this->dbForPlatform, 'users', 'admin', 'password'),
        ];
        $before = $rest();

        $this->assertSame(3, $this->move(commit: false, projectId: 'project'));
        $this->assertSame(3, $this->move(commit: true, projectId: 'project'));

        $this->assertSame($before, $rest());
        foreach ([[$this->dbForProject, 'variables', 'first', 'value'], [$this->dbForPlatform, 'webhooks', 'hook-project', 'httpPass'], [$this->dbForPlatform, 'schedules', 'schedule-project', 'data']] as [$database, $collection, $id, $attribute]) {
            $this->assertSame($this->project->getSequence() . ':1', $this->envelope($database, $collection, $id, $attribute)['key'] ?? null, $collection);
            $this->assertSame('project', $database->getDocument($collection, $id)->getAttribute($attribute), $collection);
        }

        // A full run moves what the canary left: the other project's four values and the console's
        $this->assertSame(5, $this->move(commit: true));
        $this->assertSame($other->getSequence() . ':1', $this->envelope($databases['other'], 'variables', 'first', 'value')['key'] ?? null);
    }

    public function testProjectIdNeedsNoConsoleKeyButTheProjectsOwn(): void
    {
        $this->other('keyless', keyed: false);
        $this->dbForPlatform->deleteDocument('projectKeys', 'console-1');
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);

        $this->assertSame(1, $this->move(commit: true, projectId: 'project'));

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('1 projects have no key, nothing of theirs was moved: keyless');
        $this->move(commit: true, projectId: 'keyless');
    }

    public function testAProjectIdThatCannotBeMovedAloneFailsTheRun(): void
    {
        $this->raw($this->dbForPlatform, 'projects', ['$id' => 'abroad', 'region' => 'elsewhere', 'encryptionKeyVersion' => 1, 'smtp' => null]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);
        $before = $this->stored();

        foreach ([
            'given to --projectId was not found' => ['projectId' => 'missing'],
            'is in region elsewhere, not default' => ['projectId' => 'abroad'],
            'not both' => ['projectId' => 'project', 'after' => 'project'],
            '--projectId needs --to=project-keys' => ['projectId' => 'project', 'to' => Encryption::TO_CURRENT_VERSION],
        ] as $message => $options) {
            try {
                $this->move(true, ...$options);
                $this->fail($message);
            } catch (\RuntimeException $error) {
                $this->assertStringContainsString($message, $error->getMessage());
            }
        }

        $this->assertSame($before, $this->stored());
    }

    public function testAValueWrittenWhileTheTaskRunsIsKept(): void
    {
        foreach (['moved', 'updated'] as $id) {
            $this->raw($this->dbForProject, 'variables', ['$id' => $id, 'value' => $this->legacy($id), '$updatedAt' => '2020-01-01T00:00:00.000+00:00']);
        }
        // Between the listing and the lock, a client's write stores the value under the project's key
        $keyed = $this->keyed();
        $this->connection->beforeLock['updated'] = fn (Document $row): Document => $row->setAttribute('value', $keyed);

        $this->assertSame(1, $this->move(commit: true));

        $this->assertSame($keyed, $this->envelopeRaw($this->dbForProject, 'variables', 'updated', 'value'));
        $this->assertSame('moved', $this->dbForProject->getDocument('variables', 'moved')->getAttribute('value'));
    }

    public function testAValueTheJsonFilterDoesNotGiveBackIsLeftAsItIs(): void
    {
        // Text that is not JSON reads as an empty array, and a JSON scalar is stored unquoted, so it would next read as one
        foreach (['not json', '""', '"text"', 'false'] as $plain) {
            $this->setSmtp($stored = $this->legacy($plain));

            $this->assertIncomplete('1 rows were skipped, nothing in them was moved: projects 1.');

            $this->assertSame($stored, $this->envelopeRaw($this->dbForPlatform, 'projects', 'project', 'smtp'), $plain);
        }
    }

    public function testAValueUnderAProjectKeyThatReadsAsEmptyIsNeverOverwritten(): void
    {
        // A row is encoded whole, so moving `token` would store what the `json` filter reads `secrets` as
        $this->collection($this->dbForProject, 'identities', [
            Attribute::string(key: 'token', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'secrets', size: 16384, filters: ['json', 'encrypt']),
        ]);
        $keys = new Keys($this->dbForPlatform, new Env());
        $broken = new ProjectCipher($keys)->encrypt('not json', (string) $this->project->getSequence(), 1);
        $sound = new ProjectCipher($keys)->encrypt('{"a":1}', (string) $this->project->getSequence(), 1);
        foreach (['broken' => $broken, 'sound' => $sound] as $id => $secrets) {
            $this->raw($this->dbForProject, 'identities', ['$id' => $id, 'token' => $this->legacy($id)]);
            $adapter = $this->dbForProject->getAdapter();
            $collection = $this->dbForProject->getCollection('identities');
            $adapter->updateDocument($collection, $id, new Document([...$adapter->getDocument($collection, $id)->getArrayCopy(), 'secrets' => $secrets]), true);
        }

        $this->assertIncomplete('1 rows were skipped, nothing in them was moved: identities 1.');

        $this->assertSame($broken, $this->envelopeRaw($this->dbForProject, 'identities', 'broken', 'secrets'));
        $this->assertSame(['a' => 1], $this->dbForProject->getDocument('identities', 'sound')->getAttribute('secrets'));
        $this->assertSame('sound', $this->dbForProject->getDocument('identities', 'sound')->getAttribute('token'));

        // The repair: saving the value again, as a client does, encodes the row whole and leaves nothing to move
        $this->dbForProject->updateDocument('identities', 'broken', new Document(['secrets' => ['b' => 2]]));
        $this->assertSame(0, $this->move(commit: true));
        $this->assertSame(['b' => 2], $this->dbForProject->getDocument('identities', 'broken')->getAttribute('secrets'));
        $this->assertSame('broken', $this->dbForProject->getDocument('identities', 'broken')->getAttribute('token'));
    }

    public function testAValueThatDoesNotDecryptIsLeftAsItIs(): void
    {
        $broken = (string) \json_encode(['tag' => \str_repeat('0', 32)] + (array) \json_decode($this->legacy('one'), true), JSON_UNESCAPED_SLASHES);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'broken', 'value' => $broken]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);

        $this->assertIncomplete('1 rows were skipped, nothing in them was moved: variables 1.');

        $this->assertSame($broken, $this->envelopeRaw($this->dbForProject, 'variables', 'broken', 'value'));
        // The run goes on past it, and one with nothing else to move still fails
        $this->assertSame('one', $this->dbForProject->getDocument('variables', 'first')->getAttribute('value'));
        $this->assertIncomplete('1 rows were skipped, nothing in them was moved: variables 1.');
    }

    public function testAnEncryptedEmptyValueMovesAndStaysEmpty(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'empty', 'value' => $this->legacy('')]);
        $this->assertSame(1, $this->move(commit: true));
        $this->assertArrayHasKey('key', $this->envelope($this->dbForProject, 'variables', 'empty', 'value'));
        $this->assertSame('', $this->dbForProject->getDocument('variables', 'empty')->getAttribute('value'));

        foreach (['[]', '{}', '[ ]'] as $json) {
            $this->setSmtp($this->legacy($json));
            $this->assertSame(1, $this->move(commit: true), $json);
            $this->assertSame([], $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('smtp'), $json);
        }
    }

    public function testEmptyValuesStoredAsTheyAreAreNotLegacyValues(): void
    {
        // Such as a project's settings saved before `migrate` gave it a key: not an envelope, so it stays as it is until its row is next updated
        $this->setSmtp('[]');
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'empty', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => '']);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'empty', 'value' => '{}']);

        $this->assertSame(0, $this->move(commit: false));
        $this->assertSame(0, $this->move(commit: true));

        $this->assertSame('[]', $this->envelopeRaw($this->dbForPlatform, 'projects', 'project', 'smtp'));
        $this->assertSame('', $this->envelopeRaw($this->dbForPlatform, 'webhooks', 'empty', 'httpPass'));
        $this->assertSame('{}', $this->envelopeRaw($this->dbForProject, 'variables', 'empty', 'value'));
    }

    public function testAValueThatIsNotEncryptedFailsTheRunOnItsOwn(): void
    {
        // Nothing beside it is left to move: a plain text, and an envelope without its tag
        $broken = (string) \json_encode(\array_diff_key((array) \json_decode($this->legacy('one'), true), ['tag' => '']));
        $this->raw($this->dbForProject, 'variables', ['$id' => 'plain', 'value' => 'plain']);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'broken', 'value' => $broken]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'sound', 'value' => $this->legacy('two')]);
        // A platform row is read on the console's walk and on its project's, and counted once
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'plain', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => 'plain']);
        // One without an owning project is only read on the console's
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'unowned', 'projectInternalId' => null, 'httpPass' => 'plain']);

        $this->assertIncomplete('4 rows were skipped, nothing in them was moved: webhooks 2, variables 2.');

        $this->assertSame('plain', $this->envelopeRaw($this->dbForProject, 'variables', 'plain', 'value'));
        $this->assertSame($broken, $this->envelopeRaw($this->dbForProject, 'variables', 'broken', 'value'));
        $this->assertSame('two', $this->dbForProject->getDocument('variables', 'sound')->getAttribute('value'));
        $this->assertSame('plain', $this->envelopeRaw($this->dbForPlatform, 'webhooks', 'plain', 'httpPass'));
    }

    public function testARowThatAlsoHoldsAnUnencryptedEmptyValueIsLeftAsItIs(): void
    {
        // Only a project's row may hold an empty value as it is: anywhere else it does not decrypt, and a row is encoded whole
        $this->collection($this->dbForProject, 'identities', [
            Attribute::string(key: 'token', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'refresh', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'secrets', size: 16384, filters: ['json', 'encrypt']),
        ]);
        $token = $this->legacy('token');
        foreach (['text' => ['refresh' => ''], 'list' => ['secrets' => '[]'], 'object' => ['secrets' => '{}']] as $id => $empty) {
            $this->raw($this->dbForProject, 'identities', ['$id' => $id, 'token' => $token]);
            $adapter = $this->dbForProject->getAdapter();
            $collection = $this->dbForProject->getCollection('identities');
            $adapter->updateDocument($collection, $id, new Document([...$adapter->getDocument($collection, $id)->getArrayCopy(), ...$empty]), true);
        }
        $this->raw($this->dbForProject, 'variables', ['$id' => 'last', 'value' => $this->legacy('last')]);

        $this->assertIncomplete('3 rows were skipped, nothing in them was moved: identities 3.');

        foreach (['text' => ['refresh', ''], 'list' => ['secrets', '[]'], 'object' => ['secrets', '{}']] as $id => [$attribute, $empty]) {
            $this->assertSame($token, $this->envelopeRaw($this->dbForProject, 'identities', $id, 'token'), $id);
            $this->assertSame($empty, $this->envelopeRaw($this->dbForProject, 'identities', $id, $attribute), $id);
        }
        $this->assertSame('last', $this->dbForProject->getDocument('variables', 'last')->getAttribute('value'));

        // The repair: the plain value is cleared, and the next run moves the rest of the row
        foreach (['text' => 'refresh', 'list' => 'secrets', 'object' => 'secrets'] as $id => $attribute) {
            $adapter = $this->dbForProject->getAdapter();
            $collection = $this->dbForProject->getCollection('identities');
            $adapter->updateDocument($collection, $id, new Document([...$adapter->getDocument($collection, $id)->getArrayCopy(), $attribute => null]), true);
        }
        $this->assertSame(3, $this->move(commit: true));
        $this->assertSame('token', $this->dbForProject->getDocument('identities', 'text')->getAttribute('token'));
    }

    public function testRotatingKeepsAValueThatDoesNotDecryptAndWritesTheRestOfItsRow(): void
    {
        $this->collection($this->dbForProject, 'identities', [
            Attribute::string(key: 'token', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'refresh', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'secrets', size: 16384, filters: ['json', 'encrypt']),
        ]);
        $token = $this->legacy('token');
        $damaged = (string) \json_encode(['tag' => \str_repeat('0', 32), 'version' => '3'] + (array) \json_decode($token, true), JSON_UNESCAPED_SLASHES);
        $this->identity('row', ['token' => $token, 'refresh' => $damaged, 'secrets' => $damaged]);

        \putenv('_APP_OPENSSL_KEY_CURRENT=3');
        $this->assertSame(1, $this->move(commit: true, to: Encryption::TO_CURRENT_VERSION));

        $this->assertNotSame($token, $this->envelopeRaw($this->dbForProject, 'identities', 'row', 'token'));
        $this->assertSame('token', $this->dbForProject->getDocument('identities', 'row')->getAttribute('token'));
        $this->assertSame($damaged, $this->envelopeRaw($this->dbForProject, 'identities', 'row', 'refresh'));
        $this->assertSame($damaged, $this->envelopeRaw($this->dbForProject, 'identities', 'row', 'secrets'));
    }

    public function testRotatingSkipsARowThatAlsoHoldsAnUnencryptedValue(): void
    {
        // Reading the row throws on the plain value, which would end the run before the rows after it
        $this->collection($this->dbForProject, 'identities', [
            Attribute::string(key: 'token', size: 16384, filters: ['encrypt']),
            Attribute::string(key: 'refresh', size: 16384, filters: ['encrypt']),
        ]);
        $token = $this->legacy('token');
        $this->identity('plain', ['token' => $token, 'refresh' => '']);
        $this->identity('sound', ['token' => $token]);

        \putenv('_APP_OPENSSL_KEY_CURRENT=3');
        $this->assertSame(1, $this->move(commit: true, to: Encryption::TO_CURRENT_VERSION));

        $this->assertSame($token, $this->envelopeRaw($this->dbForProject, 'identities', 'plain', 'token'));
        $this->assertSame('', $this->envelopeRaw($this->dbForProject, 'identities', 'plain', 'refresh'));
        $this->assertNotSame($token, $this->envelopeRaw($this->dbForProject, 'identities', 'sound', 'token'));
        $this->assertSame('token', $this->dbForProject->getDocument('identities', 'sound')->getAttribute('token'));
    }

    public function testValuesWithoutAnOwningProjectFailTheRun(): void
    {
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'orphan', 'projectInternalId' => null, 'httpPass' => $legacy = $this->legacy('pass')]);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => $this->legacy('one')]);

        foreach ([false, true] as $commit) {
            $this->assertIncomplete('1 values have no owning project and stay on the server key: webhooks 1.', $commit);
        }

        $this->assertSame($legacy, $this->envelopeRaw($this->dbForPlatform, 'webhooks', 'orphan', 'httpPass'));
        $this->assertSame('one', $this->dbForProject->getDocument('variables', 'first')->getAttribute('value'));
    }

    /**
     * No key is left for them, so they are told and do not fail the run.
     */
    public function testValuesOfADeletedProjectAreCountedAndDoNotFailTheRun(): void
    {
        $elsewhere = $this->raw($this->dbForPlatform, 'projects', ['$id' => 'elsewhere', 'region' => 'other', 'encryptionKeyVersion' => 1]);
        foreach ([
            'first' => ['999', $this->legacy('one')],
            'second' => ['998', $this->legacy('two')],
            'third' => ['999', $this->legacy('three')],
            // Moved before its project was deleted, or without a value: nothing is under the server key
            'keyed' => ['999', $this->keyed()],
            'none' => ['999', null],
            // Its own region moves it
            'elsewhere' => [$elsewhere->getSequence(), $this->legacy('four')],
        ] as $id => [$project, $value]) {
            $this->raw($this->dbForPlatform, 'webhooks', ['$id' => $id, 'projectInternalId' => $project, 'httpPass' => $value]);
        }
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'owned', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => $this->legacy('five')]);
        $this->raw($this->dbForPlatform, 'schedules', ['$id' => 'gone', 'resourceType' => 'function', 'projectId' => 'gone', 'projectInternalId' => '999', 'region' => 'default', 'data' => $this->legacy('{}')]);
        $told = ['4 values belong to deleted projects and stay on the server key: schedules 1, webhooks 3.'];
        $before = $this->stored();

        // In batches smaller than the rows, and in a dry run too
        $this->assertSame(1, $this->move(commit: false, batch: 2));
        $this->assertEqualsCanonicalizing($told, $this->warnings);
        $this->assertSame($before, $this->stored());

        $this->assertSame(1, $this->move(commit: true));
        $this->assertEqualsCanonicalizing($told, $this->warnings);

        // One project alone, or a resumed run, does not walk the other platform rows
        $this->move(commit: false, projectId: 'project');
        $this->assertSame([], $this->warnings);
        $this->move(commit: false, after: 'project');
        $this->assertSame([], $this->warnings);
    }

    private function assertIncomplete(string $message, bool $commit = true): void
    {
        try {
            $this->move(commit: $commit);
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString($message, $error->getMessage());

            return;
        }

        $this->fail('A run that leaves values on the server key must fail: ' . $message);
    }

    private function move(bool $commit, int $batch = 100, int $pause = 0, string $only = 'documents', string $after = '', ?\Closure $sleep = null, string $projectId = '', string $to = Encryption::TO_PROJECT_KEYS): int
    {
        $provisioner = $this->createStub(Provisioner::class);
        $sleep ??= function (int $milliseconds): void {
            $this->pauses[] = $milliseconds;
        };
        $this->warnings = [];
        $warn = function (string $message): void {
            $this->warnings[] = $message;
        };
        $task = new class ($sleep, $warn) extends Encryption {
            public function __construct(private readonly \Closure $sleep, private readonly \Closure $warn)
            {
                parent::__construct();
            }

            protected function warn(string $message): void
            {
                ($this->warn)($message);
            }

            protected function wait(int $milliseconds): void
            {
                ($this->sleep)($milliseconds);
            }
        };

        return $task->action(
            $commit ? 'true' : 'false',
            $after,
            $projectId,
            $batch,
            $only,
            $to,
            $pause,
            $this->dbForPlatform,
            fn (Document $project) => $this->others[$project->getId()] ?? $this->dbForProject,
            $provisioner,
            new Keys($this->dbForPlatform, new Env()),
        );
    }

    /**
     * Another project beside `project`, with a database of its own and a legacy `smtp`.
     */
    private function other(string $id, bool $keyed = true): Document
    {
        $project = $this->raw($this->dbForPlatform, 'projects', ['$id' => $id, 'region' => 'default', 'encryptionKeyVersion' => $keyed ? 1 : 0, 'smtp' => $this->legacy('{"host":"' . $id . '"}')]);
        if ($keyed) {
            new Keys($this->dbForPlatform, new Env())->create($project, 1);
        }

        $register = $GLOBALS['register'];
        $database = new Factory($register->get('pools'), $register->get('cache'), new Authorization()->disable())->project(new Document([
            '$id' => $id,
            '$sequence' => $project->getSequence(),
            'database' => 'mysql://' . self::HOST,
        ]));
        $database->create();
        $this->collection($database, 'databases', [Attribute::string(key: 'type', size: 128)]);
        $this->collection($database, 'variables', [Attribute::string(key: 'value', size: 8192, filters: ['encrypt'])]);

        $this->others[$id] = $database;

        return $project;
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

    /**
     * A row of `identities` whose attributes are stored exactly as given, past every filter.
     *
     * @param array<string, string> $attributes
     */
    private function identity(string $id, array $attributes): void
    {
        $this->raw($this->dbForProject, 'identities', ['$id' => $id]);
        $adapter = $this->dbForProject->getAdapter();
        $collection = $this->dbForProject->getCollection('identities');
        $adapter->updateDocument($collection, $id, new Document([...$adapter->getDocument($collection, $id)->getArrayCopy(), ...$attributes]), true);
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
     * A value that already names a project key, in the stored format. Its bytes are never decrypted by the move.
     */
    private function keyed(): string
    {
        return (string) \json_encode([
            'data' => \base64_encode(\random_bytes(16)),
            'iv' => \bin2hex(\random_bytes(12)),
            'tag' => \bin2hex(\random_bytes(16)),
            'key' => $this->project->getSequence() . ':1',
        ], JSON_UNESCAPED_SLASHES);
    }

    /**
     * Store the project's own `smtp` as given.
     */
    private function setSmtp(string $value): void
    {
        $adapter = $this->dbForPlatform->getAdapter();
        $collection = $this->dbForPlatform->getCollection('projects');
        $adapter->updateDocument($collection, 'project', new Document([...$adapter->getDocument($collection, 'project')->getArrayCopy(), 'smtp' => $value]), true);
        $this->dbForPlatform->purgeCachedDocument('projects', 'project');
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
