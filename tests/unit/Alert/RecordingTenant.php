<?php

namespace Tests\Unit\Alert;

use Utopia\Query\Query;
use Utopia\Usage\Tenant;

/**
 * A usage tenant that answers each metric from a fixed table and records the
 * series it was asked for, so a test sees which usage names and filters a
 * meter reads. A metric missing from the table has no rows at all, unless it
 * is listed as having rows earlier than any window.
 */
final class RecordingTenant extends Tenant
{
    /**
     * @var list<array{metric: string, type: ?string, queries: list<string>}>
     */
    public array $reads = [];

    /**
     * @param array<string, int|\Closure(list<Query>): int> $totals
     * @param list<string> $earlier metrics with rows only before any window, so a read bounded by a start time finds none
     */
    public function __construct(private readonly array $totals = [], private readonly array $earlier = [])
    {
    }

    #[\Override]
    public function getTotal(string $metric, array $queries = [], ?string $type = null): int
    {
        $this->reads[] = [
            'metric' => $metric,
            'type' => $type,
            'queries' => \array_map(static fn (Query $query): string => $query->getMethod()->value . ':' . $query->getAttribute() . '=' . \implode(',', $query->getValues()), $queries),
        ];

        $total = $this->totals[$metric] ?? 0;

        return $total instanceof \Closure ? $total($queries) : $total;
    }

    /**
     * A series has rows when the table lists it, whatever its total.
     */
    #[\Override]
    public function count(array $queries = [], ?string $type = null, ?int $max = null): int
    {
        $metric = null;
        $bounded = false;
        foreach ($queries as $query) {
            if ($query->getAttribute() === 'metric') {
                $metric = (string) $query->getValues()[0];
            }
            if ($query->getAttribute() === 'time' && $query->getMethod()->value === 'greaterThanEqual') {
                $bounded = true;
            }
        }

        if ($metric === null) {
            return 0;
        }

        return \array_key_exists($metric, $this->totals) || (!$bounded && \in_array($metric, $this->earlier, true)) ? 1 : 0;
    }
}
