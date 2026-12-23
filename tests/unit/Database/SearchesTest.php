<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use Appwrite\Database\Searches;
use Appwrite\Database\StatementLimit;
use PDO;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None as NoCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Feature\Timeouts;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Adapter\Pool as PoolAdapter;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Adapter\Timeout as TimeoutState;
use Utopia\Database\Database;
use Utopia\Database\Event;
use Utopia\Database\Exception\Timeout;
use Utopia\Database\Hook\Transform;
use Utopia\Database\Profiler\Log;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Pool;
use Utopia\Span\Span;
use Utopia\Span\Storage\Memory as SpanMemory;

final class SearchesTest extends TestCase
{
    private Database $database;

    protected function setUp(): void
    {
        Span::setStorage(new SpanMemory());

        $adapter = new class () extends Memory implements Timeouts {
            use TimeoutState;

            public function setTimeout(int $milliseconds, Event $event = Event::All): void
            {
                $this->setTimeoutState($milliseconds, $event);
            }

            public function clearTimeout(Event $event = Event::All): void
            {
                $this->clearTimeoutState($event);
            }
        };

        $this->database = new Database($adapter, new Cache(new NoCache()));
        $this->database->setTimeout(APP_DATABASE_TIMEOUT_MILLISECONDS_API);
    }

    protected function tearDown(): void
    {
        Span::current()?->finish();
        Span::setStorage(null);
    }

    public function testAListWithoutASearchKeepsItsStatements(): void
    {
        $span = Span::init('test');

        $result = (new Searches())->run($this->database, [Query::equal('name', ['a']), Query::limit(5)], $this->statement(...), fn (): int => 3);

        $this->assertSame(['SELECT 1', 3], $result);
        $this->assertFalse($span->get('database.search'));
        $this->assertNull($span->get('database.search.page_ms'));
    }

    public function testAPooledConnectionKeepsNoLimit(): void
    {
        $adapter = new SQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));
        $pool = new Pool(new Stack(), 'pool', 1, static fn (): SQLite => $adapter, 1.0);
        $database = new Database(new PoolAdapter($pool), new Cache(new NoCache()));
        $database->setDatabase('appwrite')->setNamespace('pool')->setAuthorization(new Authorization());
        $database->create();
        $database->setProfiling(true);
        $list = fn (): array => $database->find(Database::METADATA);
        $limits = fn (): array => \array_unique(\array_map(
            fn (Log $log): bool => \str_contains($log->query, 'MAX_EXECUTION_TIME'),
            $database->getProfiler()?->getLogs() ?? [],
        ));

        try {
            (new Searches())->run($database, [Query::search('search', 'term')], $list, fn (): int => throw new Timeout('Query timed out'));
            $this->fail('The search must time out');
        } catch (Timeout) {
            $this->assertSame([true], $limits());
        }

        $database->getProfiler()?->reset();
        (new Searches())->run($database, [], $list, null);

        $this->assertSame([false], $limits());
    }

    /**
     * @param array<Query> $queries
     */
    #[DataProvider('provideSearches')]
    public function testASearchLimitsEachStatement(array $queries): void
    {
        $span = Span::init('test');
        $statements = [];

        (new Searches())->run($this->database, $queries, function () use (&$statements): array {
            $statements[] = $this->statement();

            return [];
        }, function () use (&$statements): int {
            $statements[] = $this->statement();

            return 0;
        });

        $limited = (new StatementLimit(APP_DATABASE_TIMEOUT_MILLISECONDS_SEARCH))->transform(Event::DocumentFind, 'SELECT 1');
        $this->assertSame([$limited, $limited], $statements);
        $this->assertSame('SELECT 1', $this->statement());
        $this->assertTrue($span->get('database.search'));
        $this->assertIsInt($span->get('database.search.page_ms'));
        $this->assertIsInt($span->get('database.search.total_ms'));
    }

    /**
     * @return iterable<string, array{array<Query>}>
     */
    public static function provideSearches(): iterable
    {
        yield 'search' => [[Query::limit(5), Query::search('search', 'term')]];
        yield 'not search' => [[Query::notSearch('search', 'term')]];
        yield 'nested search' => [[Query::or([Query::equal('name', ['a']), Query::and([Query::search('search', 'term'), Query::equal('name', ['b'])])])]];
    }

    public function testAShorterTimeoutStays(): void
    {
        $this->database->setTimeout(500);

        [$statement] = (new Searches())->run($this->database, [Query::search('search', 'term')], $this->statement(...), null);

        $this->assertStringContainsString('MAX_EXECUTION_TIME(500)', $statement);
    }

    #[DataProvider('provideTimeouts')]
    public function testASearchOverItsTimeoutFailsAsAnyOtherList(bool $page): void
    {
        $timeout = new Timeout('Query timed out');
        $caught = [];

        foreach ([[], [Query::search('search', 'term')]] as $queries) {
            $span = Span::init('test');

            try {
                (new Searches())->run($this->database, $queries, fn (): array => $page ? throw $timeout : [], fn (): int => throw $timeout);
            } catch (Timeout $e) {
                $caught[] = $e;
            }
        }

        $this->assertSame([$timeout, $timeout], $caught);
        $this->assertSame('SELECT 1', $this->statement());
        $this->assertIsInt($span->get('database.search.page_ms'));
        $this->assertSame($page, $span->get('database.search.total_ms') === null);
    }

    /**
     * @return iterable<string, array{bool}>
     */
    public static function provideTimeouts(): iterable
    {
        yield 'page' => [true];
        yield 'total' => [false];
    }

    #[DataProvider('provideStatements')]
    public function testTheLimitFollowsTheFirstSelect(string $query, string $expected): void
    {
        $this->assertSame($expected, (new StatementLimit(1500))->transform(Event::DocumentFind, $query));
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function provideStatements(): iterable
    {
        $limited = '/*M!100100 SET STATEMENT max_statement_time=1.5 FOR */ SELECT /*+ MAX_EXECUTION_TIME(1500) */';
        $comments = "/* host: SELECT 1 */\n/* project: a */\n";

        yield 'after the comments' => ["{$comments}SELECT 1 FROM (SELECT 2) AS a", "{$comments}{$limited} 1 FROM (SELECT 2) AS a"];
        yield 'another statement' => ["{$comments}UPDATE a SET b = (SELECT 1)", "{$comments}UPDATE a SET b = (SELECT 1)"];
        yield 'a later comment' => ['/* a */ UPDATE a /* b */ SELECT', '/* a */ UPDATE a /* b */ SELECT'];
    }

    private function statement(): string
    {
        $transforms = new \ReflectionProperty(Adapter::class, 'transforms')->getValue($this->database->getAdapter());
        $this->assertIsArray($transforms);

        return \array_reduce($transforms, fn (string $query, Transform $transform): string => $transform->transform(Event::DocumentFind, $query), 'SELECT 1');
    }
}
