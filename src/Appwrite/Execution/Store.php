<?php

namespace Appwrite\Execution;

use Appwrite\ClickHouse\Store as ClickHouseStore;
use Utopia\Database\Document;

/**
 * ClickHouse persistence for function and site executions.
 *
 * Rows are immutable snapshots, written by the worker-executions app
 * (apps/worker-executions) and by this store, for deletes and for the
 * repoint of a relocated project's executions. See {@see ClickHouseStore} for
 * how snapshots are versioned and read.
 */
class Store extends ClickHouseStore
{
    private const array VERSION_STATUS_RANKS = [
        'scheduled' => 1,
        'waiting' => 1,
        'processing' => 2,
        'completed' => 3,
        'failed' => 3,
    ];

    private const int INSTANT_MASK = (1 << self::VERSION_SHIFT) - 1;

    private const string LIVE = 'argMax(deleted, version) = 0';

    private const string RESOURCE = 'resourceType = {resourceType:String} AND resourceInternalId = {resourceInternalId:String} AND resourceId = {resourceId:String}';

    private const array UNCARRIED = ['document', 'deleted', 'version'];

    private const array SCHEMA = [
        'resourceInternalId' => 'String',
        'resourceId' => 'String',
        'resourceType' => 'LowCardinality(String)',
        'deploymentInternalId' => 'String',
        'deploymentId' => 'String',
        'trigger' => 'LowCardinality(String)',
        'status' => 'LowCardinality(String)',
        'responseStatusCode' => 'Int32',
        'duration' => 'Float64',
        'requestMethod' => 'LowCardinality(String)',
        'requestPath' => 'String',
    ];

    private const array QUERY_COLUMNS = [
        'resourceInternalId' => ['resourceInternalId', 'String'],
        'resourceId' => ['resourceId', 'String'],
        'resourceType' => ['resourceType', 'String'],
        'deploymentId' => ['deploymentId', 'String'],
        'trigger' => ['trigger', 'String'],
        'status' => ['status', 'String'],
        'responseStatusCode' => ['responseStatusCode', 'Int32'],
        'duration' => ['duration', 'Float64'],
        'requestMethod' => ['requestMethod', 'String'],
        'requestPath' => ['requestPath', 'String'],
    ];

    public function deleteByResource(
        string $projectId,
        string $resourceInternalId,
        string $resourceType,
        ?string $createdBefore = null,
    ): void {
        $this->deleteWhere($projectId, [
            'resourceInternalId' => $resourceInternalId,
            'resourceType' => $resourceType,
        ], $createdBefore);
    }

    /**
     * The creation time of the live execution at position $keep, newest first,
     * among one resource's executions, or null when the resource has $keep or
     * fewer. Resolves each execution's latest createdAt and deleted flag only,
     * so a resource with many executions does not read every document.
     */
    public function retentionCutoff(
        string $projectId,
        string $resourceInternalId,
        string $resourceType,
        int $keep,
    ): ?string {
        $params = [
            'projectId' => $projectId,
            'resourceInternalId' => $resourceInternalId,
            'resourceType' => $resourceType,
        ];
        $offset = \max(0, $keep);
        $response = $this->query(<<<SQL
            SELECT toString(createdAt) AS createdAt
            FROM (
                SELECT argMax(source.createdAt, source.version) AS createdAt,
                    argMax(source.deleted, source.version) AS deleted
                FROM {$this->table()} AS source
                WHERE source.projectId = {projectId:String}
                    AND source.resourceInternalId = {resourceInternalId:String}
                    AND source.resourceType = {resourceType:String}
                GROUP BY source.id
            )
            WHERE deleted = 0
            ORDER BY createdAt DESC
            LIMIT 1 OFFSET {$offset}
            FORMAT JSON
            SQL, $params);

        $createdAt = $this->rows($response)[0]['createdAt'] ?? null;

        return \is_string($createdAt) && $createdAt !== '' ? $createdAt : null;
    }

    public function deleteBefore(string $projectId, string $createdBefore): void
    {
        $this->deleteWhere($projectId, createdBefore: $createdBefore);
    }

    /**
     * The write instant of the newest snapshot of a resource's live executions,
     * 0 when none is live. The instant is the version's low bits: the top bits
     * rank the status, so a raw version would put an earlier tombstone above
     * every later write.
     */
    public function instant(string $projectId, string $resourceInternalId, string $resourceType, string $resourceId): int
    {
        $response = $this->query(
            'SELECT max(instant) AS mark FROM (SELECT max(bitAnd(version, {mask:UInt64})) AS instant FROM ' . $this->table()
            . ' WHERE projectId = {projectId:String} AND ' . self::RESOURCE . ' GROUP BY id HAVING ' . self::LIVE . ') FORMAT JSON',
            [
                ...$this->resource($projectId, $resourceInternalId, $resourceType, $resourceId),
                'mask' => self::INSTANT_MASK,
            ],
        );

        return (int) ($this->rows($response)[0]['mark'] ?? 0);
    }

    /**
     * The id that ends a slice of $size snapshots of a resource's executions
     * after the id $after, or null when the rest fits in one slice.
     */
    public function boundary(string $projectId, string $resourceInternalId, string $resourceType, string $resourceId, string $after, int $size): ?string
    {
        $response = $this->query(
            'SELECT id FROM ' . $this->table()
            . ' WHERE projectId = {projectId:String} AND ' . self::RESOURCE . ' AND id > {after:String} ORDER BY id LIMIT 1 OFFSET {offset:UInt64} FORMAT JSON',
            [
                ...$this->resource($projectId, $resourceInternalId, $resourceType, $resourceId),
                'after' => $after,
                'offset' => \max(0, $size - 1),
            ],
        );

        $id = $this->rows($response)[0]['id'] ?? null;

        return $id === null ? null : (string) $id;
    }

    /**
     * Hides each live execution of a resource with an id after $after, up to
     * and including $upto, behind a tombstone one version above its newest
     * snapshot written by $instant. It is an insert, never a mutation, and a
     * snapshot written after $instant stays live.
     */
    public function retire(string $projectId, string $resourceInternalId, string $resourceType, string $resourceId, int $instant, string $after = '', ?string $upto = null): void
    {
        $parameters = [
            ...$this->resource($projectId, $resourceInternalId, $resourceType, $resourceId),
            'mask' => self::INSTANT_MASK,
            'instant' => $instant,
            'after' => $after,
        ];

        $slice = 'id > {after:String}';
        if ($upto !== null) {
            $slice .= ' AND id <= {upto:String}';
            $parameters['upto'] = $upto;
        }

        $key = $this->key();
        $keys = \implode(', ', $key);
        $carried = \array_values(\array_diff($this->columns(), $key, self::UNCARRIED));
        $columns = \implode(', ', $carried);
        $latest = \implode(', ', \array_map(static fn (string $column): string => "argMax({$column}, version)", $carried));

        $this->query(
            "INSERT INTO {$this->table()} ({$keys}, {$columns}, document, deleted, version)"
            . " SELECT {$keys}, {$latest}, '', 1, max(version) + 1 FROM {$this->table()}"
            . ' WHERE projectId = {projectId:String} AND ' . self::RESOURCE . ' AND bitAnd(version, {mask:UInt64}) <= {instant:UInt64} AND ' . $slice
            . " GROUP BY {$keys} HAVING " . self::LIVE,
            $parameters,
        );
    }

    protected function name(): string
    {
        return 'executions';
    }

    protected function noun(): string
    {
        return 'execution';
    }

    protected function schema(): array
    {
        return self::SCHEMA;
    }

    /**
     * The resource sits next to the id, and resource identity is immutable,
     * so one key is one execution. Every list is of one resource (the
     * function executions and site logs routes), and that filter on the key
     * prefix narrows the read through the primary index.
     */
    protected function key(): array
    {
        return ['projectId', 'resourceType', 'resourceInternalId', 'id'];
    }

    protected function partition(): string
    {
        return 'cityHash64(projectId) % 32';
    }

    protected function attributes(): array
    {
        return self::QUERY_COLUMNS;
    }

    protected function row(Document $document): array
    {
        return [
            'resourceInternalId' => (string) $document->getAttribute('resourceInternalId', ''),
            'resourceId' => (string) $document->getAttribute('resourceId', ''),
            'resourceType' => (string) $document->getAttribute('resourceType', ''),
            'deploymentInternalId' => (string) $document->getAttribute('deploymentInternalId', ''),
            'deploymentId' => (string) $document->getAttribute('deploymentId', ''),
            'trigger' => (string) $document->getAttribute('trigger', ''),
            'status' => (string) $document->getAttribute('status', ''),
            'responseStatusCode' => (int) $document->getAttribute('responseStatusCode', 0),
            'duration' => (float) $document->getAttribute('duration', 0),
            'requestMethod' => (string) $document->getAttribute('requestMethod', ''),
            'requestPath' => (string) $document->getAttribute('requestPath', ''),
        ];
    }

    protected function rank(Document $document): int
    {
        return self::VERSION_STATUS_RANKS[$document->getAttribute('status', '')] ?? 2;
    }

    protected function dates(): array
    {
        return ['$createdAt', '$updatedAt', 'scheduledAt'];
    }

    /** @return array<string, string> */
    private function resource(string $projectId, string $resourceInternalId, string $resourceType, string $resourceId): array
    {
        return [
            'projectId' => $projectId,
            'resourceType' => $resourceType,
            'resourceInternalId' => $resourceInternalId,
            'resourceId' => $resourceId,
        ];
    }
}
