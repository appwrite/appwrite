<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Override;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Database\Document;
use Utopia\Psr7\Response\Factory as ResponseFactory;
use Utopia\Psr7\Stream\Factory as StreamFactory;

/**
 * The ClickHouse `executions` table in memory, answering the statements the
 * execution store sends it. Rows are append-only snapshots versioned as the
 * store versions them: a status rank in the top bits over a write instant.
 * Every conjunct of a WHERE clause is interpreted, and one this table does not
 * understand fails the test, so a statement that drops a guard removes exactly
 * the rows the real table would.
 */
final class ExecutionTable implements ClientInterface
{
    public const int SHIFT = 60;

    public const int DELETE_RANK = 7;

    private const string EQUALITY = '/^(\w+) = \{(\w+):\w+\}$/';

    private const string INSTANT_BOUND = '/^bitAnd\(version, \{(\w+):UInt64\}\) <= \{(\w+):UInt64\}$/';

    private const string ID_BOUND = '/^id (>|<=) \{(\w+):String\}$/';

    private const string MARK = '/^SELECT max\(instant\) AS mark FROM \(SELECT max\(bitAnd\(version, \{(\w+):UInt64\}\)\) AS instant FROM \S+ WHERE (.+) GROUP BY id HAVING argMax\(deleted, version\) = 0\) FORMAT JSON$/';

    private const string BOUNDARY = '/^SELECT id FROM \S+ WHERE (.+) ORDER BY id LIMIT 1 OFFSET \{(\w+):UInt64\} FORMAT JSON$/';

    private const string RETIRE = '/^INSERT INTO (\S+) \(projectId, resourceType, resourceInternalId, id, .+, document, deleted, version\) SELECT projectId, resourceType, resourceInternalId, id, .+, \'\', 1, max\(version\) \+ 1 FROM \1 WHERE (.+) GROUP BY projectId, resourceType, resourceInternalId, id HAVING argMax\(deleted, version\) = 0$/';

    /** @var list<array{projectId: string, id: string, resourceType: string, resourceInternalId: string, resourceId: string, deploymentInternalId: string, sequence: int, deleted: bool, version: int, document: array<string, mixed>}> */
    private array $rows = [];

    /** @var list<array{sql: string, parameters: array<string, string>}> */
    private array $statements = [];

    private int $clock = 1_000;

    /** @var (callable(array<string, mixed>): void)|null */
    private $afterWrite = null;

    public function write(string $projectId, Document $execution, int $rank, bool $deleted = false): void
    {
        $this->rows[] = [
            'projectId' => $projectId,
            'id' => $execution->getId(),
            'resourceType' => (string) $execution->getAttribute('resourceType', ''),
            'resourceInternalId' => (string) $execution->getAttribute('resourceInternalId', ''),
            'resourceId' => (string) $execution->getAttribute('resourceId', ''),
            'deploymentInternalId' => (string) $execution->getAttribute('deploymentInternalId', ''),
            'sequence' => (int) $execution->getSequence(),
            'deleted' => $deleted,
            'version' => ($rank << self::SHIFT) | ++$this->clock,
            'document' => \json_decode((string) \json_encode($execution->getArrayCopy()), true),
        ];

        if ($this->afterWrite !== null) {
            $hook = $this->afterWrite;
            $this->afterWrite = null;
            $hook($this->rows[\array_key_last($this->rows)]);
            $this->afterWrite ??= $hook;
        }
    }

    /**
     * Runs after each write with the row it appended. Writes the hook makes do
     * not re-enter it, and a hook that throws is not run again.
     *
     * @param (callable(array<string, mixed>): void)|null $afterWrite
     */
    public function afterWrite(?callable $afterWrite): void
    {
        $this->afterWrite = $afterWrite;
    }

    /**
     * @return list<array{projectId: string, id: string, resourceType: string, resourceInternalId: string, resourceId: string, deploymentInternalId: string, sequence: int, deleted: bool, version: int, document: array<string, mixed>}>
     */
    public function rows(): array
    {
        return $this->rows;
    }

    /**
     * Each execution's newest snapshot, as the store's argMax resolves it, keyed by id.
     *
     * @param list<array<string, mixed>>|null $rows
     * @return array<string, array<string, mixed>>
     */
    public function latest(?array $rows = null): array
    {
        $latest = [];
        foreach ($rows ?? $this->rows as $row) {
            if (!isset($latest[$row['id']]) || $row['version'] > $latest[$row['id']]['version']) {
                $latest[$row['id']] = $row;
            }
        }

        return $latest;
    }

    /**
     * @return list<array{sql: string, parameters: array<string, string>}>
     */
    public function statements(): array
    {
        return $this->statements;
    }

    #[Override]
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $parts = $this->parts((string) $request->getBody());
        $sql = $parts['query'] ?? '';
        $parameters = [];
        foreach ($parts as $name => $value) {
            if (\str_starts_with($name, 'param_')) {
                $parameters[\substr($name, 6)] = $value;
            }
        }

        $this->statements[] = ['sql' => $sql, 'parameters' => $parameters];

        $body = match (true) {
            (bool) \preg_match(self::MARK, $sql, $mark) => $this->mark((int) $parameters[$mark[1]], $mark[2], $parameters),
            (bool) \preg_match(self::BOUNDARY, $sql, $boundary) => $this->boundary($boundary[1], (int) $parameters[$boundary[2]], $parameters),
            (bool) \preg_match(self::RETIRE, $sql, $retire) => $this->retire($retire[2], $parameters),
            default => throw new \LogicException("The executions table does not understand: {$sql}"),
        };

        return (new ResponseFactory())->createResponse(200)->withBody((new StreamFactory())->createStream($body));
    }

    /**
     * @param array<string, string> $parameters
     */
    private function mark(int $mask, string $where, array $parameters): string
    {
        $mark = 0;
        foreach ($this->live($where, $parameters) as $rows) {
            foreach ($rows as $row) {
                $mark = \max($mark, $row['version'] & $mask);
            }
        }

        return (string) \json_encode(['data' => [['mark' => (string) $mark]]]);
    }

    /**
     * The id of the row at $offset among the rows the WHERE keeps, in id order,
     * every version of an id a row of its own as ClickHouse reads them.
     *
     * @param array<string, string> $parameters
     */
    private function boundary(string $where, int $offset, array $parameters): string
    {
        $ids = [];
        foreach ($this->rows as $row) {
            if ($this->matches($row, $where, $parameters)) {
                $ids[] = $row['id'];
            }
        }
        \sort($ids, SORT_STRING);

        return (string) \json_encode(['data' => isset($ids[$offset]) ? [['id' => $ids[$offset]]] : []]);
    }

    /**
     * Appends a tombstone over every execution still live among the rows the
     * WHERE keeps, one version above the newest of those rows.
     *
     * @param array<string, string> $parameters
     */
    private function retire(string $where, array $parameters): string
    {
        foreach ($this->live($where, $parameters) as $rows) {
            $newest = $this->newest($rows);
            $this->rows[] = [...$newest, 'deleted' => true, 'version' => $newest['version'] + 1, 'document' => []];
        }

        return '';
    }

    /**
     * The rows the WHERE keeps, grouped by sort key, for every group whose
     * newest row is not deleted.
     *
     * @param array<string, string> $parameters
     * @return array<string, non-empty-list<array<string, mixed>>>
     */
    private function live(string $where, array $parameters): array
    {
        $groups = [];
        foreach ($this->rows as $row) {
            if ($this->matches($row, $where, $parameters)) {
                $groups[\implode("\0", [$row['projectId'], $row['resourceType'], $row['resourceInternalId'], $row['id']])][] = $row;
            }
        }

        return \array_filter($groups, fn (array $rows): bool => !$this->newest($rows)['deleted']);
    }

    /**
     * @param non-empty-list<array<string, mixed>> $rows
     * @return array<string, mixed>
     */
    private function newest(array $rows): array
    {
        $newest = $rows[0];
        foreach ($rows as $row) {
            if ($row['version'] > $newest['version']) {
                $newest = $row;
            }
        }

        return $newest;
    }

    /**
     * @param array<string, mixed> $row
     * @param array<string, string> $parameters
     */
    private function matches(array $row, string $where, array $parameters): bool
    {
        foreach (\explode(' AND ', $where) as $conjunct) {
            $holds = match (true) {
                (bool) \preg_match(self::EQUALITY, $conjunct, $match) => (string) $row[$match[1]] === $parameters[$match[2]],
                (bool) \preg_match(self::INSTANT_BOUND, $conjunct, $match) => ($row['version'] & (int) $parameters[$match[1]]) <= (int) $parameters[$match[2]],
                (bool) \preg_match(self::ID_BOUND, $conjunct, $match) => $match[1] === '>'
                    ? \strcmp($row['id'], $parameters[$match[2]]) > 0
                    : \strcmp($row['id'], $parameters[$match[2]]) <= 0,
                default => throw new \LogicException("The executions table does not understand the predicate: {$conjunct}"),
            };

            if (!$holds) {
                return false;
            }
        }

        return true;
    }

    /**
     * @return array<string, string>
     */
    private function parts(string $body): array
    {
        \preg_match_all('/name="([^"]+)"\r?\n\r?\n(.*?)\r?\n--/s', $body, $matches, PREG_SET_ORDER);

        $parts = [];
        foreach ($matches as $match) {
            $parts[$match[1]] = $match[2];
        }

        return $parts;
    }
}
