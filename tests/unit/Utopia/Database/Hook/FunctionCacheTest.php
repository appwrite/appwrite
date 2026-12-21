<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database\Hook;

use Appwrite\Functions\EventProcessor;
use Appwrite\Utopia\Database\Hook\FunctionCache;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Event;
use Utopia\Database\Event\Document\Created;
use Utopia\Database\Event\Document\Deleted;
use Utopia\Database\Event\Document\Updated;
use Utopia\Database\Event\Domain;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Authorization;

final class FunctionCacheTest extends TestCase
{
    private Database $database;

    private Document $project;

    protected function setUp(): void
    {
        $this->database = (new Database((new ConnectedMemory())->setHostname('db1'), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('_1')
            ->setAuthorization(new Authorization());
        $this->project = new Document(['$id' => 'project1', '$sequence' => '1']);

        $this->database->getAuthorization()->skip(function (): void {
            $this->database->create();
            $this->database->createCollection(Collection::create(
                id: 'functions',
                attributes: [Attribute::string('events', size: 256, array: true)],
            ));
        });
    }

    public static function functionWrites(): \Iterator
    {
        $function = new Document(['$id' => 'function1', '$collection' => 'functions']);

        yield 'create' => [new Created('functions', $function)];
        yield 'update' => [new Updated('functions', $function)];
        yield 'delete' => [new Deleted('functions', $function)];
    }

    #[DataProvider('functionWrites')]
    public function testAFunctionWritePurgesTheEventsTheProcessorCached(Domain $event): void
    {
        $processor = new EventProcessor();
        $this->assertSame([], $processor->getFunctionsEvents($this->project, $this->database));

        $this->addFunction(['users.*.create']);
        $this->assertSame([], $processor->getFunctionsEvents($this->project, $this->database), 'the processor reads its cached events');

        (new FunctionCache($this->project, $this->database))->handle($event);

        $this->assertSame(['users.*.create' => true], $processor->getFunctionsEvents($this->project, $this->database));
    }

    public function testAWriteToAnotherCollectionKeepsTheCachedEvents(): void
    {
        $processor = new EventProcessor();
        $processor->getFunctionsEvents($this->project, $this->database);
        $this->addFunction(['users.*.create']);

        (new FunctionCache($this->project, $this->database))->handle(new Created('users', new Document(['$id' => 'user1', '$collection' => 'users'])));

        $this->assertSame([], $processor->getFunctionsEvents($this->project, $this->database));
    }

    public static function deletedFunctions(): \Iterator
    {
        yield 'first of the page' => ['function1'];
        yield 'last of the page' => ['function100'];
    }

    #[DataProvider('deletedFunctions')]
    public function testADeleteBetweenPagesKeepsLaterSubscribers(string $deleted): void
    {
        $database = new class ((new ConnectedMemory())->setHostname('db1'), new Cache(new MemoryCache()), $deleted) extends Database {
            private bool $pending = true;

            public function __construct(ConnectedMemory $adapter, Cache $cache, private readonly string $deleted)
            {
                parent::__construct($adapter, $cache);
            }

            public function find(string $collection, array $queries = [], PermissionType $forPermission = PermissionType::Read): array
            {
                $documents = parent::find($collection, $queries, $forPermission);
                if ($this->pending && $collection === 'functions') {
                    $this->pending = false;
                    $this->deleteDocument($collection, $this->deleted);
                }

                return $documents;
            }
        };
        $database->setDatabase('appwrite')->setNamespace('_1')->setAuthorization(new Authorization());
        $database->getAuthorization()->skip(function () use ($database): void {
            $database->create();
            $database->createCollection(Collection::create(
                id: 'functions',
                attributes: [Attribute::string('events', size: 256, array: true)],
            ));
            for ($i = 1; $i <= 101; $i++) {
                $database->createDocument('functions', new Document([
                    '$id' => 'function' . $i,
                    'events' => $i === 101 ? ['users.*.create'] : [],
                ]));
            }
        });

        $this->assertSame(['users.*.create' => true], (new EventProcessor())->getFunctionsEvents($this->project, $database));
        $this->assertTrue($database->getAuthorization()->skip(fn () => $database->getDocument('functions', $deleted)->isEmpty()));
    }

    public function testAFailedLookupReturnsNoEventsAndIsNotCached(): void
    {
        $database = new class ((new ConnectedMemory())->setHostname('db1'), new Cache(new MemoryCache())) extends Database {
            public bool $failing = false;

            public function find(string $collection, array $queries = [], PermissionType $forPermission = PermissionType::Read): array
            {
                if ($this->failing && $collection === 'functions') {
                    throw new \RuntimeException('Connection lost');
                }

                return parent::find($collection, $queries, $forPermission);
            }
        };
        $database->setDatabase('appwrite')->setNamespace('_1')->setAuthorization(new Authorization());
        $database->getAuthorization()->skip(function () use ($database): void {
            $database->create();
            $database->createCollection(Collection::create(
                id: 'functions',
                attributes: [Attribute::string('events', size: 256, array: true)],
            ));
            $database->createDocument('functions', new Document(['$id' => 'function1', 'events' => ['users.*.create']]));
        });

        $processor = new EventProcessor();
        $database->failing = true;
        $this->assertSame([], $processor->getFunctionsEvents($this->project, $database));

        $database->failing = false;
        $this->assertSame(['users.*.create' => true], $processor->getFunctionsEvents($this->project, $database));
    }

    #[DataProvider('cacheOperations')]
    public function testAFailedCacheOperationStillReturnsTheEvents(string $operation): void
    {
        $cache = new class ($operation) extends MemoryCache {
            public int $failures = 0;

            public function __construct(private readonly string $failing)
            {
            }

            public function load(string $key, int $ttl, string $hash = ''): mixed
            {
                $this->fail('load', $key);

                return parent::load($key, $ttl, $hash);
            }

            public function save(string $key, array|string $data, string $hash = '', int $ttl = 0): bool|string|array
            {
                $this->fail('save', $key);

                return parent::save($key, $data, $hash, $ttl);
            }

            private function fail(string $operation, string $key): void
            {
                if ($operation === $this->failing && \str_ends_with($key, ':functions:events')) {
                    $this->failures++;
                    throw new \RuntimeException('Redis went away');
                }
            }
        };
        $this->database->setCache(new Cache($cache));
        $this->addFunction(['users.*.create']);

        $this->assertSame(['users.*.create' => true], (new EventProcessor())->getFunctionsEvents($this->project, $this->database));
        $this->assertSame(1, $cache->failures);
    }

    public static function cacheOperations(): \Iterator
    {
        yield 'load' => ['load'];
        yield 'save' => ['save'];
    }

    public static function handledEvents(): \Iterator
    {
        yield 'create' => [Event::DocumentCreate, true];
        yield 'update' => [Event::DocumentUpdate, true];
        yield 'delete' => [Event::DocumentDelete, true];
        yield 'read' => [Event::DocumentRead, false];
        yield 'bulk create' => [Event::DocumentsCreate, false];
    }

    #[DataProvider('handledEvents')]
    public function testItSelectsOnlySingleDocumentWrites(Event $event, bool $handled): void
    {
        $this->assertSame($handled, (new FunctionCache($this->project, $this->database))->handles($event));
    }

    /**
     * @param list<string> $events
     */
    private function addFunction(array $events): void
    {
        $this->database->getAuthorization()->skip(fn () => $this->database->silent(
            fn () => $this->database->createDocument('functions', new Document(['$id' => 'function1', 'events' => $events]))
        ));
    }
}
