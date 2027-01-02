<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Webhook;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Encryption\Fakes\RecordingCache;
use Tests\Unit\Encryption\Fakes\RecordingMemory;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\DI\Container;
use Utopia\Http\Http;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;
use Utopia\Queue\Message;
use Utopia\Queue\Publisher\Synchronous as Publisher;
use Utopia\Registry\Registry;

/**
 * How often the `encrypt` filter reads the row of a project key, from the cache or storage.
 * Rust: `crates/appwrite/core/tests/key_reads.rs`.
 */
final class KeyReadsTest extends TestCase
{
    private const string HOST = 'database_db_main';

    private const array SECRETS = ['providerAccessToken', 'providerRefreshToken', 'secret'];

    private string|false $wrappingKey = false;

    private mixed $register = null;

    private RecordingCache $cache;

    /** @var array<string, RecordingMemory> */
    private array $storage = [];

    private Factory $factory;

    private Database $dbForPlatform;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        $this->wrappingKey = \getenv('_APP_OPENSSL_KEY_V3');
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));

        $pools = new Group();
        foreach (['console', self::HOST] as $name) {
            $this->storage[$name] = $storage = new RecordingMemory();
            $pools->add(new Pool(new Stack(), $name, 1, static fn (): Adapter => $storage, 1.0));
        }
        $this->cache = new RecordingCache();
        $cache = new Cache($this->cache);

        $this->register = $GLOBALS['register'] ?? null;
        $register = new Registry();
        $register->set('pools', static fn (): Group => $pools);
        $register->set('cache', static fn (): Cache => $cache);
        $register->set('databaseFactory', static fn (): \Closure => static fn (Group $pools, Cache $cache, Authorization $authorization): Factory => new Factory($pools, $cache, $authorization));
        $GLOBALS['register'] = $register;

        $this->factory = new Factory($pools, $cache, new Authorization());
        $this->dbForPlatform = $this->factory->platform();
        $this->dbForPlatform->create();
        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));
        $this->dbForPlatform->createCollection(Collection::create(id: 'projects', attributes: [
            Attribute::string(key: 'database', size: 256),
            Attribute::string(key: 'smtp', size: 16384, filters: ['encrypt']),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
        ]));
        $this->sessions($this->dbForPlatform);

        $this->projectKeys = new Keys($this->dbForPlatform, new Env());
        $this->projectKeys->create(new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]), 1);
    }

    protected function tearDown(): void
    {
        $GLOBALS['register'] = $this->register;
        \putenv($this->wrappingKey === false ? '_APP_OPENSSL_KEY_V3' : '_APP_OPENSSL_KEY_V3=' . $this->wrappingKey);
    }

    public function testAProjectRowIsReadAndWrittenWithOneKeyRead(): void
    {
        $project = $this->project();
        $this->skip($this->factory->project($project), static fn (Database $database) => $database->createDocument('sessions', self::session('one')));

        $database = $this->factory->project($project);
        $reads = $this->keyReads(fn () => $this->skip($database, static function (Database $database): void {
            // It decrypts the row's three values and encrypts them again
            $database->updateDocument('sessions', 'one', new Document(['name' => 'after']));
        }));

        $this->assertSame(1, $reads);
        $this->assertSame('plain text', $this->skip($database, static fn (Database $database) => $database->getDocument('sessions', 'one'))->getAttribute('secret'));
    }

    public function testConsoleValuesLookTheirKeyUpOnce(): void
    {
        $database = $this->factory->platform();
        $rows = \array_map(self::session(...), ['one', 'two', 'three', 'four', 'five']);

        // Whether the key exists, then the key
        $this->assertSame(2, $this->keyReads(fn () => $this->skip($database, static fn (Database $database) => $database->createDocuments('sessions', $rows))));
        $this->assertSame(0, $this->keyReads(fn () => $this->skip($database, static fn (Database $database) => $database->createDocument('sessions', self::session('six')))));
    }

    public function testAKeyReadInATransactionIsKept(): void
    {
        $this->skip($this->dbForPlatform, static fn (Database $database) => $database->createDocument('sessions', self::session('one')));

        // An update reads and writes its row in a transaction
        $database = $this->factory->platform();
        $this->assertSame(1, $this->keyReads(fn () => $this->skip($database, static fn (Database $database) => $database->updateDocument('sessions', 'one', new Document(['name' => 'after'])))));
        $this->assertSame(0, $this->keyReads(fn () => $this->skip($database, static fn (Database $database) => $database->getDocument('sessions', 'one'))));
    }

    public function testAKeyMadeInATransactionIsKeptOnlyOnceItIsCommitted(): void
    {
        $project = new Document(['$id' => 'seven', '$sequence' => '7']);
        // Another handle on the transaction's connection sees the key too, as the one that leaves encrypted values sealed
        $keys = new Keys(clone $this->dbForPlatform, new Env());

        $this->dbForPlatform->withTransaction(function () use ($project, $keys): void {
            $this->projectKeys->create($project, 1);
            foreach ([$this->projectKeys, $keys] as $reader) {
                $reader->get($project, 1);
                $this->assertSame(1, $this->keyReads(static fn () => $reader->get($project, 1)));
            }
        });

        foreach ([$this->projectKeys, $keys] as $reader) {
            $this->assertSame(1, $this->keyReads(static fn () => $reader->get($project, 1)));
            $this->assertSame(0, $this->keyReads(static fn () => $reader->get($project, 1)));
        }
    }

    /**
     * @param 'request'|'worker' $process
     */
    #[DataProvider('processes')]
    public function testTheHandlesOfARequestReadItsProjectsKeyOnce(string $process): void
    {
        $project = $this->project();
        $this->skip($this->factory->project($project), static fn (Database $database) => $database->createDocument('sessions', self::session('one')));
        $container = $this->container($process);
        $read = fn (Database $database) => $this->skip($database, static fn (Database $database) => $database->getDocument('sessions', 'one'));

        $values = [];
        $reads = $this->keyReads(function () use ($container, $read, &$values): void {
            // The project's own row has encrypted settings
            $project = $container->get('project');
            $values[] = $project->getAttribute('smtp');
            foreach ([
                $container->get('dbForProject'),
                $container->get('getProjectDB')($project),
                $container->get('getDatabasesDB')(new Document(['$id' => 'cinema', '$sequence' => '4'])),
            ] as $database) {
                $values[] = $read($database)->getAttribute('secret');
            }
        });

        $this->assertSame(\array_fill(0, 4, 'plain text'), $values);
        $this->assertSame(1, $reads);

        // Deleted with the project, the key is gone for every handle of the process
        $this->skip($this->dbForPlatform, fn () => $this->projectKeys->delete($project));
        $this->expectExceptionMessage('Project key ' . $project->getSequence() . '-1 not found.');
        $read($container->get('dbForProject'));
    }

    /**
     * @return array<string, array{'request'|'worker'}>
     */
    public static function processes(): array
    {
        return [
            'a request' => ['request'],
            'a job' => ['worker'],
        ];
    }

    /**
     * A project with its key, and its database.
     */
    private function project(): Document
    {
        $project = $this->skip($this->dbForPlatform, function (Database $database): Document {
            $project = $database->createDocument('projects', new Document(['$id' => 'alpha', 'database' => 'mysql://' . self::HOST, 'encryptionKeyVersion' => 1]));
            $this->projectKeys->create($project, 1);

            return $database->updateDocument('projects', 'alpha', new Document(['smtp' => 'plain text']));
        });
        $database = $this->factory->project($project);
        $database->create();
        $this->sessions($database);

        return $project;
    }

    /**
     * The resources of a request or job of project `alpha`.
     *
     * @param 'request'|'worker' $process
     */
    private function container(string $process): Container
    {
        $register = $GLOBALS['register'];
        $container = new Container();
        $container->set('register', static fn (): Registry => $register);
        $container->set('pools', static fn (): Group => $register->get('pools'));
        $container->set('cache', static fn (): Cache => $register->get('cache'));
        $container->set('console', static fn (): Document => new Document(['$id' => 'console', '$sequence' => 'console']));

        if ($process === 'worker') {
            (require __DIR__ . '/../../../app/init/worker/message.php')($container);
            $container->set('message', static fn (): Message => new Message(['pid' => 'pid', 'queue' => 'v1-tests', 'timestamp' => 0, 'payload' => ['project' => ['$id' => 'alpha']]]));

            return $container;
        }

        (require __DIR__ . '/../../../app/init/resources/request.php')($container);
        $request = $this->createStub(Request::class);
        $request->method('getURI')->willReturn('/v1/databases/cinema/collections/movies/documents');
        $request->method('getMethod')->willReturn('GET');
        $request->method('getHeaderLine')->willReturn('');
        $container->set('authorization', static fn (): Authorization => new Authorization());
        $container->set('projectId', static fn (): string => 'alpha');
        $container->set('request', static fn (): Request => $request);
        $container->set('user', static fn (): User => new User());
        foreach ([
            'response' => Response::class,
            'publisher' => Publisher::class,
            'queueForEvents' => Event::class,
            'publisherForFunctions' => FunctionPublisher::class,
            'queueForWebhooks' => Webhook::class,
            'utopia' => Http::class,
        ] as $name => $class) {
            $stub = $this->createStub($class);
            $container->set($name, static fn (): object => $stub);
        }

        return $container;
    }

    private function sessions(Database $database): void
    {
        $database->createCollection(Collection::create(id: 'sessions', attributes: [
            Attribute::string(key: 'name', size: 128),
            ...\array_map(static fn (string $key): Attribute => Attribute::string(key: $key, size: 16384, filters: ['encrypt']), self::SECRETS),
        ]));
    }

    private static function session(string $id): Document
    {
        return new Document(['$id' => $id, ...\array_fill_keys(self::SECRETS, 'plain text')]);
    }

    /**
     * How many times a key's row is read while `$callback` runs, from the cache or, when the cache is not asked, storage.
     */
    private function keyReads(callable $callback): int
    {
        $this->cache->loads = [];
        $this->storage['console']->reads = [];
        $callback();

        $loads = \count(\array_filter($this->cache->loads, static fn (string $key): bool => \str_contains($key, ':projectkeys:')));

        return \max($loads, \count(\array_filter($this->storage['console']->reads, static fn (string $read): bool => \str_starts_with($read, 'projectKeys/'))));
    }

    private function skip(Database $database, callable $callback): mixed
    {
        return $database->getAuthorization()->skip(static fn () => $callback($database));
    }
}
