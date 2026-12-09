<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Counter;
use ArrayObject;
use PDO;
use PDOStatement;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Adapter\Postgres;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Pool;

final class CounterTest extends TestCase
{
    private const string NAMESPACE = '_projects';

    /**
     * @var ArrayObject<int, string>
     */
    private ArrayObject $statements;

    protected function setUp(): void
    {
        $this->statements = new ArrayObject();
    }

    public function testPostgresMovesTheCounterPastTheHighestSequenceInTheTable(): void
    {
        Counter::advance($this->postgres(), 'database_1_collection_2');

        $this->assertSame(
            ['SELECT setval(pg_get_serial_sequence(?, \'_id\'), GREATEST(COALESCE((SELECT MAX("_id") FROM "appwrite"."_projects_database_1_collection_2"), 1), 1))'],
            $this->statements->getArrayCopy(),
        );
    }

    public function testATableNamePastThePostgresIdentifierLimitIsHashedAsTheTableWasCreated(): void
    {
        Counter::advance($this->postgres(), 'database_12345678901_collection_12345678901_attachments');

        $this->assertCount(1, $this->statements);
        $this->assertStringContainsString('FROM "appwrite"."0ed06c6d71f960a6520b8ac230b7de3c_attachments")', $this->statements[0]);
    }

    public function testAPooledPostgresHandleAdvancesThroughAPooledConnection(): void
    {
        $adapter = new Postgres($this->connection());
        $pool = new Pool(new Stack(), 'postgres', 1, static fn (): Postgres => $adapter, 1.0);

        $database = (new Database(new DatabasePool($pool), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace(self::NAMESPACE);

        Counter::advance($database, 'users');

        $this->assertCount(1, $this->statements);
        $this->assertStringContainsString('FROM "appwrite"."_projects_users")', $this->statements[0]);
    }

    public function testNothingHappensOnAnEngineThatMovesItsOwnCounter(): void
    {
        $fixture = new Fixture();
        $fixture->shared(system: false);
        $project = $fixture->project('7');
        $destination = $fixture->destination($project);
        $destination->createCollection(Collection::create(
            id: 'orders',
            attributes: [Attribute::string('item', 64)],
            permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
        ));
        $fixture->create($destination, 'orders', ['$id' => 'kept', '$sequence' => '41', 'item' => 'kept']);

        Counter::advance($destination, 'orders');

        $this->assertGreaterThan(41, (int) $fixture->create($destination, 'orders', ['$id' => 'next', 'item' => 'next'])->getSequence());
    }

    private function postgres(): Database
    {
        return (new Database(new Postgres($this->connection()), new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace(self::NAMESPACE);
    }

    /**
     * A connection that records each statement it is asked to prepare and runs a stand-in
     * taking the one binding in its place, as no Postgres server is at hand.
     */
    private function connection(): PDO
    {
        return new class ($this->statements) extends PDO {
            /**
             * @param ArrayObject<int, string> $statements
             */
            public function __construct(private readonly ArrayObject $statements)
            {
                parent::__construct('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]);
            }

            #[\Override]
            public function prepare(string $query, array $options = []): PDOStatement|false
            {
                $this->statements->append($query);

                return parent::prepare('SELECT ?', $options);
            }
        };
    }
}
