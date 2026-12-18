<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Execution\Store;
use Closure;
use Override;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Query\Method;

/**
 * The execution store over an {@see ExecutionTable}. Its own statements reach
 * the table as SQL; `find()` and `upsertMany()` resolve in memory the way the
 * store's SQL does: the resource filters narrow the rows before each
 * execution's newest snapshot is chosen, then deleted executions and the
 * remaining filters apply to that snapshot.
 */
final class ExecutionTableStore extends Store
{
    public const string DSN = 'http://appwrite:secret@clickhouse:8123/appwrite';

    private const array RANKS = [
        'scheduled' => 1,
        'waiting' => 1,
        'processing' => 2,
        'completed' => 3,
        'failed' => 3,
    ];

    private const array COLUMNS = [
        'resourceInternalId' => 'resourceInternalId',
        'resourceType' => 'resourceType',
        'resourceId' => 'resourceId',
    ];

    private const array NARROWING = ['resourceInternalId', 'resourceType'];

    /**
     * Runs before each read, as a slow or failing ClickHouse would.
     *
     * @var (Closure(): void)|null
     */
    public ?Closure $reading = null;

    public function __construct(private readonly ExecutionTable $table)
    {
        parent::__construct(self::DSN, $table);
    }

    /** @param array<Document> $executions */
    #[Override]
    public function upsertMany(string $projectId, array $executions): void
    {
        foreach ($executions as $execution) {
            $this->table->write($projectId, $execution, self::RANKS[$execution->getAttribute('status', '')] ?? 2);
        }
    }

    /**
     * @param array<Query> $queries
     * @param list<string>|null $roles
     * @return array<Document>
     */
    #[Override]
    public function find(string $projectId, array $queries, ?array $roles = null): array
    {
        if ($this->reading !== null) {
            ($this->reading)();
        }

        $filters = [];
        $limit = 25;
        $cursor = null;

        foreach ($queries as $query) {
            match ($query->getMethod()) {
                Method::Equal => $filters[self::COLUMNS[$query->getAttribute()] ?? throw new \LogicException("Unsupported filter on {$query->getAttribute()}")] = \array_map(\strval(...), $query->getValues()),
                Method::Limit => $limit = (int) $query->getValue(),
                Method::CursorAfter => $cursor = $query->getValue(),
                Method::OrderAsc => $query->getAttribute() === '$sequence' ? null : throw new \LogicException("Unsupported order on {$query->getAttribute()}"),
                default => throw new \LogicException("Unsupported query {$query->getMethod()->value}"),
            };
        }

        $narrowed = \array_values(\array_filter($this->table->rows(), function (array $row) use ($projectId, $filters): bool {
            if ($row['projectId'] !== $projectId) {
                return false;
            }
            foreach (self::NARROWING as $column) {
                if (isset($filters[$column]) && !\in_array($row[$column], $filters[$column], true)) {
                    return false;
                }
            }

            return true;
        }));

        $latest = \array_values(\array_filter($this->table->latest($narrowed), function (array $row) use ($filters): bool {
            if ($row['deleted']) {
                return false;
            }
            foreach ($filters as $column => $values) {
                if (!\in_array($row[$column], $values, true)) {
                    return false;
                }
            }

            return true;
        }));

        \usort($latest, static fn (array $a, array $b): int => [$a['sequence'], $a['id']] <=> [$b['sequence'], $b['id']]);

        if ($cursor instanceof Document) {
            $after = [(int) $cursor->getSequence(), $cursor->getId()];
            $latest = \array_values(\array_filter($latest, static fn (array $row): bool => [$row['sequence'], $row['id']] > $after));
        }

        return \array_map(
            static fn (array $row): Document => new Document($row['document']),
            \array_slice($latest, 0, $limit),
        );
    }
}
