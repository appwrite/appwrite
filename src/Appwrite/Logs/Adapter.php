<?php

namespace Appwrite\Logs;

use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * A backend that stores log lines for a project.
 *
 * Schema setup and health belong to the backend, not to callers that read
 * and write logs, so they live here rather than on {@see Logs}.
 */
abstract class Adapter
{
    abstract public function setup(): void;

    /** @return array<string, mixed> */
    abstract public function healthCheck(): array;

    /** @param array<Document> $logs */
    abstract public function upsert(string $projectId, array $logs): void;

    /**
     * Delete a project's logs, optionally narrowed to one resource type or one resource.
     */
    abstract public function delete(string $projectId, ?string $resourceType = null, ?string $resourceInternalId = null): void;

    abstract public function get(string $projectId, string $logId): Document;

    /**
     * @param array<Query> $queries
     * @return array<Document>
     */
    abstract public function find(string $projectId, array $queries): array;

    /** @param array<Query> $queries */
    abstract public function count(string $projectId, array $queries, int $max): int;

    /**
     * Count matching lines per time bucket, oldest first. Buckets without lines are left out.
     *
     * @param array<Query> $queries Filters only; order, limit and cursor queries are ignored
     * @param int $interval Bucket width in seconds
     * @return list<array{time: string, total: int, stderr: int}>
     */
    abstract public function histogram(string $projectId, array $queries, int $interval): array;

    /**
     * Count lines per project, resource, deployment, region and time bucket across every
     * project, for timestamps in [from, to). Buckets without lines are left out.
     *
     * @param int $interval Bucket width in seconds
     * @return list<array{projectId: string, resourceType: string, resourceId: string, resourceInternalId: string, deploymentId: string, region: string, time: string, total: int, stderr: int}>
     */
    abstract public function volume(string $from, string $to, int $interval): array;
}
