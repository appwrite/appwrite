<?php

declare(strict_types=1);

namespace Tests\Unit\GraphQL;

use Appwrite\GraphQL\Complexity;
use GraphQL\Error\Error as GraphQLError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Query;

final class ComplexityTest extends TestCase
{
    private const int MAX = 250;

    protected function setUp(): void
    {
        if (!\defined('APP_LIMIT_LIST_DEFAULT')) {
            \define('APP_LIMIT_LIST_DEFAULT', 25);
        }
    }

    /**
     * @param list<string> $queries
     */
    #[DataProvider('prices')]
    public function testPrice(int $complexity, array $queries, int $expected): void
    {
        $this->assertSame($expected, Complexity::list($complexity, ['queries' => $queries], self::MAX));
    }

    /**
     * @return \Iterator<string, array{int, list<string>, int}>
     */
    public static function prices(): \Iterator
    {
        $over = self::MAX + 1;

        yield 'default limit' => [2, [], 2 * 25];
        yield 'explicit limit' => [3, [Query::limit(10)->toString()], 30];
        yield 'empty selection still pays per row' => [0, [Query::limit(10)->toString()], 10];
        yield 'zero offset is free' => [2, [Query::limit(10)->toString(), Query::offset(0)->toString()], 20];
        yield 'shallow offset pays one unit' => [2, [Query::limit(10)->toString(), Query::offset(1)->toString()], 21];
        yield 'one unit per thousand skipped rows' => [2, [Query::limit(10)->toString(), Query::offset(1000)->toString()], 21];
        yield 'partial unit rounds up' => [2, [Query::limit(10)->toString(), Query::offset(1001)->toString()], 22];
        yield 'paging deep stays under the cap' => [4, [Query::limit(25)->toString(), Query::offset(100_000)->toString()], 200];
        yield 'offset without limit uses the default limit' => [1, [Query::offset(5000)->toString()], 30];
        yield 'huge offset is over the cap' => [1, [Query::limit(1)->toString(), Query::offset(1_000_000_000)->toString()], $over];
        yield 'max int offset is over the cap' => [1, [Query::limit(1)->toString(), Query::offset(PHP_INT_MAX)->toString()], $over];
        yield 'huge limit is over the cap' => [1, [Query::limit(5000)->toString()], $over];
        yield 'zero limit is over the cap' => [1, [Query::limit(0)->toString()], $over];
        yield 'negative offset is over the cap' => [1, [Query::limit(1)->toString(), Query::offset(-1)->toString()], $over];
        yield 'largest repeated offset is charged' => [1, [
            Query::limit(1)->toString(),
            Query::offset(0)->toString(),
            Query::offset(1_000_000_000)->toString(),
        ], $over];
        yield 'largest repeated limit is charged' => [1, [
            Query::limit(1)->toString(),
            Query::limit(5000)->toString(),
        ], $over];
    }

    /**
     * Before offset was priced, aliasing a one-row list was nearly free however deep it skipped, so one operation
     * could fan an unbounded scan out across many aliases. Now the skipped rows alone exhaust the budget.
     */
    public function testAliasedDeepOffsetsExhaustTheBudget(): void
    {
        $queries = [Query::limit(1)->toString(), Query::offset(100_000)->toString()];
        $perAlias = Complexity::list(1, ['queries' => $queries], self::MAX);

        $this->assertSame(101, $perAlias);
        $this->assertGreaterThan(self::MAX, $perAlias * 3);
    }

    public function testSingleQueryStringIsAccepted(): void
    {
        $this->assertSame(10, Complexity::list(1, ['queries' => Query::limit(10)->toString()], self::MAX));
    }

    public function testNonArrayQueriesAreRejected(): void
    {
        $this->expectException(GraphQLError::class);
        Complexity::list(1, ['queries' => 5], self::MAX);
    }

    public function testInvalidQueryIsRejected(): void
    {
        $this->expectException(GraphQLError::class);
        Complexity::list(1, ['queries' => ['not a query']], self::MAX);
    }
}
