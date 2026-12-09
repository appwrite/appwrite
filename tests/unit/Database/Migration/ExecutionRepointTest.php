<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\ExecutionRepoint;
use PDO;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Filter\Callback;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

/**
 * Executions are keyed and read by their resource's `$sequence`, which the
 * shared destination renumbers. Without the repoint a relocated function's
 * history disappears from its list, its executions 404 on get and delete, and
 * deleting the function leaves them orphaned in ClickHouse.
 */
#[Group('relocation')]
final class ExecutionRepointTest extends TestCase
{
    private const int TENANT = 5;

    private const string PROJECT = 'project';

    private const array COLLECTIONS = [RESOURCE_TYPE_FUNCTIONS, RESOURCE_TYPE_SITES, 'deployments'];

    private const string COUNTED = 'counted';

    private const string BOUND = 'bitAnd(version, {mask:UInt64}) <= {instant:UInt64}';

    /** Two full pages of a function's executions and part of a third. */
    private const int EXECUTIONS = 1_200;

    private Authorization $authorization;

    private Database $source;

    private Database $destination;

    private Document $project;

    private ExecutionTable $table;

    private ExecutionTableStore $store;

    private int $decoded = 0;

    protected function setUp(): void
    {
        $this->authorization = new Authorization();
        $this->source = $this->database(false);
        $this->destination = $this->database(true);
        $this->project = new Document(['$id' => self::PROJECT, '$sequence' => (string) self::TENANT]);
        $this->table = new ExecutionTable();
        $this->store = new ExecutionTableStore($this->table);

        foreach (self::COLLECTIONS as $collection) {
            $this->source->createCollection(Collection::create(id: $collection, permissions: [Permission::create(Role::any()), Permission::read(Role::any())]));
            $this->destination->createCollection(Collection::create(id: $collection, permissions: [Permission::create(Role::any()), Permission::read(Role::any())]));
        }
    }

    public function testRelocatedExecutionsFollowTheirResourcesToTheNewIds(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource(RESOURCE_TYPE_SITES, 'site', 12, 32);
        $this->resource('deployments', 'fnDeployment', 21, 41);
        $this->resource('deployments', 'siteDeployment', 22, 42);

        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '21', 'fnDeployment', 101);
        $this->execution('e2', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '21', 'fnDeployment', 102);
        $this->execution('l1', RESOURCE_TYPE_SITES, '12', 'site', '22', 'siteDeployment', 103);
        $mark = $this->instant(RESOURCE_TYPE_FUNCTIONS, '11', 'fn');
        $siteMark = $this->instant(RESOURCE_TYPE_SITES, '12', 'site');

        $this->assertSame(3, $this->repoint());

        $latest = $this->table->latest();
        foreach (['e1' => ['31', '41', 101], 'e2' => ['31', '41', 102], 'l1' => ['32', '42', 103]] as $id => [$resource, $deployment, $sequence]) {
            $this->assertSame($resource, $latest[$id]['resourceInternalId'], "{$id} must be listed under its resource's new id");
            $this->assertSame($resource, $latest[$id]['document']['resourceInternalId'], "{$id}'s served document must carry the new id, or get() 404s it");
            $this->assertSame($deployment, $latest[$id]['deploymentInternalId']);
            $this->assertSame($deployment, $latest[$id]['document']['deploymentInternalId']);
            $this->assertSame($sequence, $latest[$id]['sequence'], "{$id} must keep its sequence, or its place in the list moves");
            $this->assertSame($sequence, $latest[$id]['document']['$sequence']);
        }

        $this->assertSame([], $this->under('11'), 'No execution may stay live under the old function id.');
        $this->assertSame([], $this->under('12'), 'No execution may stay live under the old site id.');

        $purges = $this->purges();
        $this->assertCount(2, $purges, 'Each moved resource is retired by its own statement.');
        $this->assertStringContainsString(self::BOUND, $purges[0]['sql']);
        $this->assertSame('11', $purges[0]['parameters']['resourceInternalId']);
        $this->assertSame((string) $mark, $purges[0]['parameters']['instant'], 'Each resource is bounded by the newest instant its old id held before the rewrite.');
        $this->assertSame('12', $purges[1]['parameters']['resourceInternalId']);
        $this->assertSame((string) $siteMark, $purges[1]['parameters']['instant']);
        foreach ($this->table->statements() as $statement) {
            $this->assertDoesNotMatchRegularExpression('/^\s*(DELETE|ALTER)\b/i', $statement['sql'], 'Nothing the repoint sends may be a mutation.');
        }
    }

    public function testResourcesAreReadWithoutDecodingTheirOtherAttributes(): void
    {
        $codec = new Callback(
            self::COUNTED,
            static fn (mixed $value): mixed => $value,
            function (mixed $value): mixed {
                $this->decoded++;

                return $value;
            },
        );

        foreach ([$this->source, $this->destination] as $database) {
            $database->getFilters()->register($codec);
            foreach (self::COLLECTIONS as $collection) {
                $database->createAttribute($collection, Attribute::string(key: 'vars', size: 64, filters: [self::COUNTED]));
            }
        }

        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource('deployments', 'fnDeployment', 21, 41);
        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '21', 'fnDeployment', 101);
        $this->decoded = 0;

        $this->assertSame(1, $this->repoint());
        $this->assertSame('41', $this->table->latest()['e1']['deploymentInternalId']);
        $this->assertSame(0, $this->decoded, 'Only uid and sequence may be read, so no other attribute, a subquery among them, is decoded');
    }

    public function testASecondRunRewritesNothing(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource('deployments', 'fnDeployment', 21, 41);
        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '21', 'fnDeployment', 101);

        $this->assertSame(1, $this->repoint());
        $rows = $this->table->rows();
        $statements = \count($this->table->statements());

        $this->assertSame(0, $this->repoint());
        $this->assertSame($rows, $this->table->rows());
        $this->assertCount(1, $this->purges(), 'A run with nothing live under the old id retires nothing.');
        $this->assertCount($statements + 1, $this->table->statements(), 'A settled resource costs one instant read.');
    }

    public function testUnresolvedAndUnchangedResourcesKeepTheirExecutions(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'gone', 13, null);
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'same', 14, 14);
        $this->execution('g1', RESOURCE_TYPE_FUNCTIONS, '13', 'gone', '', '', 101);
        $this->execution('s1', RESOURCE_TYPE_FUNCTIONS, '14', 'same', '', '', 102);
        $rows = $this->table->rows();

        $this->assertSame(0, $this->repoint());
        $this->assertSame($rows, $this->table->rows());
        $this->assertSame([], $this->table->statements());
    }

    /**
     * Two functions trading ids is the case a bare `resourceInternalId` filter
     * gets wrong: once the first has moved, the second's old id holds the
     * first's new rows.
     */
    public function testAResourceWhoseNewIdIsAnothersOldIdKeepsItsOwnRows(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'first', 5, 9);
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'second', 9, 5);
        $this->execution('a1', RESOURCE_TYPE_FUNCTIONS, '5', 'first', '', '', 101);
        $this->execution('b1', RESOURCE_TYPE_FUNCTIONS, '9', 'second', '', '', 102);

        $this->assertSame(2, $this->repoint());

        $latest = $this->table->latest();
        $this->assertSame('9', $latest['a1']['resourceInternalId']);
        $this->assertSame('first', $latest['a1']['resourceId']);
        $this->assertSame('5', $latest['b1']['resourceInternalId']);
        $this->assertSame('second', $latest['b1']['resourceId']);
        $this->assertSame(['a1'], \array_column($this->under('9'), 'id'));
        $this->assertSame(['b1'], \array_column($this->under('5'), 'id'));
    }

    /**
     * Status ranks the version above its instant, so with a tombstone under the
     * old id a raw version bound would take a later, lower-ranked straggler
     * with it.
     */
    public function testAStragglerWrittenDuringTheRewriteSurvivesForTheNextRun(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 101);
        $this->execution('gone', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 102);
        $this->table->write(self::PROJECT, $this->document('gone', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 102), ExecutionTable::DELETE_RANK, deleted: true);

        $this->table->afterWrite(function (array $row): void {
            if ($row['resourceInternalId'] === '31') {
                $this->execution('late', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 103, 'waiting');
            }
        });

        $this->assertSame(1, $this->repoint(), 'Only the live execution is rewritten; a deleted one stays deleted.');
        $this->table->afterWrite(null);

        $this->assertSame(['late'], \array_column($this->under('11'), 'id'), 'The straggler must outlive the retire that was bounded before it landed.');
        $this->assertTrue($this->table->latest()['gone']['deleted'], 'A deleted execution stays deleted and is not rewritten.');
        $this->assertSame([], \array_filter($this->table->rows(), static fn (array $row): bool => $row['id'] === 'gone' && $row['resourceInternalId'] === '31'), 'A deleted execution is not carried to the new id.');

        $this->assertSame(1, $this->repoint());
        $this->assertSame([], $this->under('11'));
        $this->assertSame('31', $this->table->latest()['late']['resourceInternalId']);
    }

    /**
     * Under a single bound taken from the newest instant, a straggler on an
     * earlier resource would be retired before the next run could move it.
     */
    public function testEachResourceKeepsItsOwnBound(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'first', 11, 31);
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'second', 12, 32);
        $this->execution('a1', RESOURCE_TYPE_FUNCTIONS, '11', 'first', '', '', 101);
        $this->execution('b1', RESOURCE_TYPE_FUNCTIONS, '12', 'second', '', '', 102);

        $this->table->afterWrite(function (array $row): void {
            if ($row['resourceInternalId'] === '31') {
                $this->execution('late', RESOURCE_TYPE_FUNCTIONS, '11', 'first', '', '', 103, 'waiting');
                $this->execution('b2', RESOURCE_TYPE_FUNCTIONS, '12', 'second', '', '', 104);
            }
        });

        $this->assertSame(3, $this->repoint());
        $this->table->afterWrite(null);

        $this->assertCount(2, $this->purges());
        $this->assertSame(['late'], \array_column($this->under('11'), 'id'), 'A straggler written after its own resource was read must outlive the retire.');
        $this->assertSame([], $this->under('12'));
    }

    /**
     * Retiring reads every row an id ever had, so one statement over a
     * resource with millions of executions outruns any timeout. Each statement
     * groups a slice of the resource's sort key, every row of an id in one slice.
     */
    public function testALargeResourceIsRetiredInSlices(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->executions(self::EXECUTIONS, 'fn', '11', '', '');

        $this->assertSame(self::EXECUTIONS, (new ExecutionRepoint(500))->run($this->store, $this->source, $this->destination, $this->project));
        $this->assertSame([], $this->under('11'), 'Every slice of the old id is retired');
        $this->assertSame(\array_fill_keys($this->ids(self::EXECUTIONS), 1), $this->rewrites(['31']), 'Every page is rewritten once');

        $purges = $this->purges();
        $this->assertCount(3, $purges, '1,200 rows retire in slices of at most 500');
        $this->assertStringContainsString('id <= {upto:String}', $purges[0]['sql'], 'A slice short of the end is bounded above');
        $this->assertSame('', $purges[0]['parameters']['after']);
        $this->assertSame($purges[0]['parameters']['upto'], $purges[1]['parameters']['after'], 'Each slice starts after the id the slice before ended on');
        $this->assertSame($purges[1]['parameters']['upto'], $purges[2]['parameters']['after']);
        $this->assertStringNotContainsString('{upto:String}', $purges[2]['sql'], 'The last slice runs to the end of the resource');

        $markers = \array_count_values(\array_column(\array_filter($this->table->rows(), static fn (array $row): bool => $row['resourceInternalId'] === '11' && $row['deleted']), 'id'));
        $expected = \array_fill_keys($this->ids(self::EXECUTIONS), 1);
        \ksort($markers);
        \ksort($expected);
        $this->assertSame($expected, $markers, 'Each execution is retired exactly once, however its slices fell');
    }

    public function testAFailureMidPassIsCompletedByTheNextRun(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource('deployments', 'fnDeployment', 21, 41);
        $this->executions(self::EXECUTIONS, 'fn', '11', 'fnDeployment', '21');

        $reads = 0;
        $this->store->reading = static function () use (&$reads): void {
            if (++$reads === 3) {
                throw new \RuntimeException('ClickHouse execution query failed: Operation timed out');
            }
        };

        try {
            $this->repoint();
            $this->fail('The third page read times out');
        } catch (\RuntimeException $timeout) {
            $this->assertStringContainsString('Operation timed out', $timeout->getMessage());
        }
        $this->assertCount(2 * 500, $this->rewrites(['31']), 'The two pages before the failure stay rewritten');
        $this->assertSame([], $this->purges(), 'Nothing is retired before every page is rewritten');

        $this->store->reading = null;
        $this->assertSame(self::EXECUTIONS, $this->repoint());
        $this->assertSame([], $this->under('11'));

        $latest = $this->table->latest();
        foreach ($this->ids(self::EXECUTIONS) as $id) {
            $this->assertSame('31', $latest[$id]['resourceInternalId']);
            $this->assertSame('41', $latest[$id]['deploymentInternalId']);
            $this->assertFalse($latest[$id]['deleted']);
        }
    }

    /**
     * A failure after a page landed runs that page again. Each execution is
     * set to its resource's and deployment's new ids, never translated from
     * the ids it holds, so two resources trading ids still end under their own.
     */
    public function testAPageRunAgainWritesTheSameIds(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'first', 5, 9);
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'second', 9, 5);
        $this->resource('deployments', 'firstDeployment', 7, 8);
        $this->resource('deployments', 'secondDeployment', 8, 7);
        $this->execution('a1', RESOURCE_TYPE_FUNCTIONS, '5', 'first', '7', 'firstDeployment', 101);
        $this->execution('b1', RESOURCE_TYPE_FUNCTIONS, '9', 'second', '8', 'secondDeployment', 102);

        $this->table->afterWrite(static function (): void {
            throw new \RuntimeException('Connection lost after the page landed');
        });

        try {
            $this->repoint();
            $this->fail('The first rewrite fails after it lands');
        } catch (\RuntimeException $failure) {
            $this->assertStringContainsString('Connection lost', $failure->getMessage());
        }

        $this->assertSame(2, $this->repoint());

        $latest = $this->table->latest();
        $this->assertSame(['9', '8'], [$latest['a1']['resourceInternalId'], $latest['a1']['deploymentInternalId']]);
        $this->assertSame(['5', '7'], [$latest['b1']['resourceInternalId'], $latest['b1']['deploymentInternalId']]);
        $this->assertSame(['a1'], \array_column($this->under('9'), 'id'));
        $this->assertSame(['b1'], \array_column($this->under('5'), 'id'));
    }

    public function testARunAfterTheSourceTablesWereDroppedDoesNothing(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource(RESOURCE_TYPE_SITES, 'site', 12, 32);
        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 101);
        $this->execution('l1', RESOURCE_TYPE_SITES, '12', 'site', '', '', 102);
        $rows = $this->table->rows();

        $this->source->deleteCollection(RESOURCE_TYPE_FUNCTIONS);
        $this->source->deleteCollection(RESOURCE_TYPE_SITES);

        $this->assertSame(0, $this->repoint());
        $this->assertSame($rows, $this->table->rows());
        $this->assertSame([], $this->table->statements());
    }

    public function testADroppedResourceTypeLeavesTheOtherToMove(): void
    {
        $this->resource(RESOURCE_TYPE_FUNCTIONS, 'fn', 11, 31);
        $this->resource(RESOURCE_TYPE_SITES, 'site', 12, 32);
        $this->execution('e1', RESOURCE_TYPE_FUNCTIONS, '11', 'fn', '', '', 101);
        $this->execution('l1', RESOURCE_TYPE_SITES, '12', 'site', '', '', 102);

        $this->source->deleteCollection(RESOURCE_TYPE_SITES);

        $this->assertSame(1, $this->repoint());
        $this->assertSame([], $this->under('11'));
        $this->assertSame('31', $this->table->latest()['e1']['resourceInternalId']);
        $this->assertSame('12', $this->table->latest()['l1']['resourceInternalId']);
    }

    private function repoint(): int
    {
        return (new ExecutionRepoint())->run($this->store, $this->source, $this->destination, $this->project);
    }

    private function executions(int $count, string $uid, string $resource, string $deploymentId, string $deployment): void
    {
        foreach ($this->ids($count) as $index => $id) {
            $this->execution($id, RESOURCE_TYPE_FUNCTIONS, $resource, $uid, $deployment, $deploymentId, 101 + $index);
        }
    }

    /**
     * @return list<string>
     */
    private function ids(int $count): array
    {
        return \array_map(static fn (int $index): string => "e{$index}", \range(1, $count));
    }

    /**
     * How many rows each execution was written under the given ids.
     *
     * @param list<string> $resources
     * @return array<string, int>
     */
    private function rewrites(array $resources): array
    {
        $rows = \array_filter($this->table->rows(), static fn (array $row): bool => \in_array($row['resourceInternalId'], $resources, true));

        return \array_count_values(\array_column($rows, 'id'));
    }

    private function resource(string $collection, string $uid, int $source, ?int $destination): void
    {
        $create = fn (Database $database, int $sequence): Document => $database->withPreserveSequence(
            true,
            fn (): Document => $this->authorization->skip(fn (): Document => $database->createDocument($collection, new Document([
                '$id' => $uid,
                '$sequence' => (string) $sequence,
                '$permissions' => [Permission::read(Role::any())],
            ]))),
        );

        $create($this->source, $source);
        if ($destination !== null) {
            $create($this->destination, $destination);
        }
    }

    private function execution(string $id, string $type, string $resource, string $uid, string $deployment, string $deploymentId, int $sequence, string $status = 'completed'): void
    {
        $this->table->write(self::PROJECT, $this->document($id, $type, $resource, $uid, $deployment, $deploymentId, $sequence, $status), $status === 'completed' ? 3 : 1);
    }

    private function document(string $id, string $type, string $resource, string $uid, string $deployment, string $deploymentId, int $sequence, string $status = 'completed'): Document
    {
        return new Document([
            '$id' => $id,
            '$sequence' => $sequence,
            '$createdAt' => '2026-10-01T00:00:00.000+00:00',
            '$updatedAt' => '2026-10-01T00:00:00.000+00:00',
            '$permissions' => [],
            'resourceType' => $type,
            'resourceInternalId' => $resource,
            'resourceId' => $uid,
            'deploymentInternalId' => $deployment,
            'deploymentId' => $deploymentId,
            'status' => $status,
        ]);
    }

    /**
     * @return list<array<string, mixed>>
     */
    private function under(string $resource): array
    {
        $rows = \array_values(\array_filter($this->table->rows(), static fn (array $row): bool => $row['resourceInternalId'] === $resource));

        return \array_values(\array_filter($this->table->latest($rows), static fn (array $row): bool => !$row['deleted']));
    }

    private function instant(string $type, string $resource, string $uid): int
    {
        $instant = 0;
        foreach ($this->table->rows() as $row) {
            if ($row['resourceType'] === $type && $row['resourceInternalId'] === $resource && $row['resourceId'] === $uid) {
                $instant = \max($instant, $row['version'] & ((1 << ExecutionTable::SHIFT) - 1));
            }
        }

        return $instant;
    }

    /**
     * @return list<array{sql: string, parameters: array<string, string>}>
     */
    private function purges(): array
    {
        return \array_values(\array_filter($this->table->statements(), static fn (array $statement): bool => \str_starts_with($statement['sql'], 'INSERT INTO')));
    }

    private function database(bool $shared): Database
    {
        $database = new Database(
            new SQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION])),
            new Cache(new NoCache()),
        );
        $database
            ->setAuthorization($this->authorization)
            ->setDatabase('repoint')
            ->setNamespace($shared ? 'shared' : 'dedicated');

        if ($shared) {
            $database->setSharedTables(true)->setTenant(self::TENANT);
        }

        $database->create();

        return $database;
    }
}
