<?php

namespace Appwrite\GraphQL;

use GraphQL\Error\Error as GraphQLError;
use Utopia\Database\Exception\Query as QueryException;
use Utopia\Database\Query;
use Utopia\Query\Method;

/**
 * Prices a list field for the QueryComplexity rule. Each operation in a request is held to the same cap, and a
 * field can be aliased many times within one, so every row the list resolver makes the database touch has to be
 * charged, or a request can repeat unbounded work at no cost.
 */
final class Complexity
{
    /**
     * Rows a list may skip with an offset for one unit of complexity. A skipped row costs the database a scan step
     * but is never read into the response, resolved or serialized, so it is priced far below a returned row. Deep
     * pages stay reachable in one operation; a request can no longer fan an unbounded skip out across aliases.
     */
    public const int OFFSET_ROWS_PER_UNIT = 1000;

    /**
     * @param int $complexity the complexity of one row's selection
     * @param array<string, mixed> $args the field's arguments
     * @param int $max the most complexity one operation may have
     * @return int the field's complexity, capped at one past $max
     */
    public static function list(int $complexity, array $args, int $max): int
    {
        $rawQueries = $args['queries'] ?? [];

        if (!\is_array($rawQueries)) {
            if (\is_string($rawQueries)) {
                $rawQueries = [$rawQueries];
            } else {
                throw new GraphQLError('Parameter "queries" must be an array of query strings.');
            }
        }

        try {
            $queries = Query::parseQueries($rawQueries);
        } catch (QueryException $e) {
            throw new GraphQLError($e->getMessage());
        }

        // Anything past the cap fails the query either way; capping keeps the sum an int.
        $over = $max + 1;

        $limit = self::largest($queries, Method::Limit, APP_LIMIT_LIST_DEFAULT);
        $offset = self::largest($queries, Method::Offset, 0);
        if ($limit === null || $limit < 1 || $limit >= $over || $offset === null || $offset < 0) {
            return $over;
        }

        // graphql-php still runs the list resolver (a REST find() + count()) when @skip/@include
        // removes every selected field and the child complexity is 0, so charge at least one unit
        // per row; otherwise the same field aliased many times repeats unbounded work at no cost.
        $rows = \max($complexity, 1) * $limit;

        // The database walks past every skipped row before it returns the page.
        $skipped = \intdiv($offset, self::OFFSET_ROWS_PER_UNIT) + ($offset % self::OFFSET_ROWS_PER_UNIT === 0 ? 0 : 1);

        return \min($rows + \min($skipped, $over), $over);
    }

    /**
     * The largest value among the queries of one method, so repeating the method cannot hide a larger value
     * behind a smaller one. Null when a value is not an int.
     *
     * @param array<Query> $queries
     */
    private static function largest(array $queries, Method $method, int $default): ?int
    {
        $found = Query::getByType($queries, [$method]);
        if ($found === []) {
            return $default;
        }

        $largest = null;
        foreach ($found as $query) {
            $value = $query->getValue();
            if (!\is_int($value)) {
                return null;
            }
            $largest = \max($largest ?? $value, $value);
        }

        return $largest;
    }
}
