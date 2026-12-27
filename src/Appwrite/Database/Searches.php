<?php

namespace Appwrite\Database;

use Closure;
use Utopia\Database\Adapter\Feature\Timeouts;
use Utopia\Database\Database;
use Utopia\Database\Event;
use Utopia\Database\Query;
use Utopia\Query\Method;
use Utopia\Span\Span;

/**
 * Searches in Appwrite's own lists: each statement has a time limit. Not for the rows and documents of a project's
 * databases.
 */
final readonly class Searches
{
    /**
     * Reads the page of a list and its total, each statement with the search timeout when a search is among the queries.
     *
     * @template T
     *
     * @param array<Query> $queries
     * @param Closure(): T $page
     * @param (Closure(): int)|null $total
     * @return array{T, int}
     */
    public function run(Database $database, array $queries, Closure $page, ?Closure $total): array
    {
        $searches = $this->searches($queries);
        Span::add('database.search', $searches);

        if (!$searches) {
            return [$page(), $total === null ? 0 : $total()];
        }

        $adapter = $database->getAdapter();
        $timeout = $adapter instanceof Timeouts ? $adapter->getTimeout(Event::DocumentFind) : 0;
        $database->addHook(new StatementLimit($timeout > 0 ? \min($timeout, APP_DATABASE_TIMEOUT_MILLISECONDS_SEARCH) : APP_DATABASE_TIMEOUT_MILLISECONDS_SEARCH));

        try {
            return [
                // Includes what the list reads with each of its documents, as the variables of functions and sites
                $this->timed('database.search.page_ms', $page),
                $total === null ? 0 : $this->timed('database.search.total_ms', $total),
            ];
        } finally {
            $database->removeHook(StatementLimit::class);
        }
    }

    /**
     * @template T
     *
     * @param Closure(): T $read
     * @return T
     */
    private function timed(string $field, Closure $read): mixed
    {
        $started = \hrtime(true);

        try {
            return $read();
        } finally {
            Span::add($field, \intdiv(\hrtime(true) - $started, 1_000_000));
        }
    }

    /**
     * @param array<mixed> $queries
     */
    private function searches(array $queries): bool
    {
        return \array_any($queries, fn (mixed $query): bool => $query instanceof Query
            && (\in_array($query->getMethod(), [Method::Search, Method::NotSearch], true) || $this->searches($query->getValues())));
    }
}
