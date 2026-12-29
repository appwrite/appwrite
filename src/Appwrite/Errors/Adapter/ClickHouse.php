<?php

namespace Appwrite\Errors\Adapter;

use Appwrite\Errors\Adapter;
use Psr\Http\Client\ClientInterface;
use Throwable;
use Utopia\DSN\DSN;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory as RequestFactory;

/**
 * ClickHouse schema for error events.
 *
 * Events are append-only, so MergeTree with a per-row TTL is enough. A
 * materialized view rolls them up per issue and hour for charts, facets and
 * release health without scanning events.
 */
class ClickHouse extends Adapter
{
    public const string TABLE_EVENTS = 'errors_events';

    public const string TABLE_ISSUE_HOURLY = 'errors_issue_hourly';

    public const string VIEW_ISSUE_HOURLY = 'errors_issue_hourly_mv';

    /**
     * Outlives the longest event retention, so charts and release health keep a year of history.
     */
    public const int ISSUE_HOURLY_RETENTION_DAYS = 400;

    /**
     * Recent insert blocks remembered on a non-replicated table, so a retried batch is not stored twice.
     */
    public const int DEDUPLICATION_WINDOW = 1000;

    private readonly RequestFactory $requestFactory;

    private ?string $host = null;

    private int $port = 8123;

    private string $database = 'default';

    private string $username = 'default';

    private string $password = '';

    private bool $secure = false;

    /**
     * @param int $retention Days an event is kept when its insert leaves retentionDays out; 0 keeps it forever
     */
    public function __construct(
        private readonly string $dsn,
        private readonly ?ClientInterface $client,
        private readonly int $retention = 30,
    ) {
        $this->requestFactory = new RequestFactory();
    }

    public function setup(): void
    {
        $this->connect();
        $database = $this->identifier($this->database);
        $events = $database . '.' . $this->identifier(self::TABLE_EVENTS);
        $hourly = $database . '.' . $this->identifier(self::TABLE_ISSUE_HOURLY);
        $view = $database . '.' . $this->identifier(self::VIEW_ISSUE_HOURLY);

        $retention = \min(\max(0, $this->retention), 65535);
        $hourlyRetention = self::ISSUE_HOURLY_RETENTION_DAYS;

        $this->query("CREATE DATABASE IF NOT EXISTS {$database}");
        $replicated = $this->replicated() ? 'Replicated' : '';
        // Replicated tables dedupe retried inserts already; plain ones only with this window. The hourly
        // table needs it too, or a retried batch the events table drops is still counted by the view.
        $deduplication = $replicated === '' ? ', non_replicated_deduplication_window = ' . self::DEDUPLICATION_WINDOW : '';

        // Retention is per row so an override (a plan, a project) needs no second table; a part
        // then mixes retentions, so expired rows are deleted instead of whole parts dropped.
        $this->query(<<<SQL
            CREATE TABLE IF NOT EXISTS {$events} (
                `projectId` String,
                `eventId` FixedString(32),
                `issueId` String,
                `fingerprint` FixedString(32),
                `groupingVersion` LowCardinality(String),
                `timestamp` DateTime64(3) CODEC(DoubleDelta, LZ4),
                `receivedAt` DateTime64(3) CODEC(DoubleDelta, LZ4),
                `level` LowCardinality(String),
                `type` String CODEC(ZSTD(3)),
                `value` String CODEC(ZSTD(3)),
                `culprit` String CODEC(ZSTD(3)),
                `transaction` String CODEC(ZSTD(3)),
                `handled` UInt8,
                `mechanism` LowCardinality(String),
                `platform` LowCardinality(String),
                `sdk` LowCardinality(String),
                `sdkVersion` LowCardinality(String),
                `environment` LowCardinality(String),
                `release` String,
                `deploymentId` String,
                `resourceType` LowCardinality(String),
                `resourceId` String,
                `executionId` String,
                `userId` String,
                `userEmail` String,
                `ip` String,
                `country` LowCardinality(String),
                `os` LowCardinality(String),
                `osVersion` LowCardinality(String),
                `browser` LowCardinality(String),
                `browserVersion` LowCardinality(String),
                `device` LowCardinality(String),
                `appVersion` LowCardinality(String),
                `tags` Map(LowCardinality(String), String),
                `exception` String CODEC(ZSTD(3)),
                `breadcrumbs` String CODEC(ZSTD(3)),
                `request` String CODEC(ZSTD(3)),
                `contexts` String CODEC(ZSTD(3)),
                `extra` String CODEC(ZSTD(3)),
                `retentionDays` UInt16 DEFAULT {$retention},
                INDEX `eventId` `eventId` TYPE bloom_filter GRANULARITY 1,
                INDEX `userId` `userId` TYPE bloom_filter GRANULARITY 1,
                INDEX `release` `release` TYPE bloom_filter GRANULARITY 1,
                INDEX `executionId` `executionId` TYPE bloom_filter GRANULARITY 1
            )
            ENGINE = {$replicated}MergeTree
            PARTITION BY toYYYYMM(`timestamp`)
            ORDER BY (`projectId`, `issueId`, `timestamp`, `eventId`)
            TTL toDateTime(`timestamp`) + toIntervalDay(`retentionDays`) WHERE `retentionDays` > 0
            SETTINGS ttl_only_drop_parts = 0{$deduplication}
            SQL);

        // CREATE TABLE IF NOT EXISTS keeps the first default, so a changed retention is applied here.
        $this->query(<<<SQL
            ALTER TABLE {$events}
            MODIFY COLUMN `retentionDays` UInt16 DEFAULT {$retention}
            SQL);

        $this->query(<<<SQL
            CREATE TABLE IF NOT EXISTS {$hourly} (
                `projectId` String,
                `issueId` String,
                `hour` DateTime,
                `environment` LowCardinality(String),
                `release` String,
                `events` SimpleAggregateFunction(sum, UInt64),
                `users` AggregateFunction(uniq, Nullable(String)),
                `firstSeen` SimpleAggregateFunction(min, DateTime64(3)),
                `lastSeen` SimpleAggregateFunction(max, DateTime64(3))
            )
            ENGINE = {$replicated}AggregatingMergeTree
            PARTITION BY toYYYYMM(`hour`)
            ORDER BY (`projectId`, `issueId`, `hour`, `environment`, `release`)
            TTL `hour` + INTERVAL {$hourlyRetention} DAY
            SETTINGS ttl_only_drop_parts = 1{$deduplication}
            SQL);

        // Tables created before the window was set get it here.
        if ($replicated === '') {
            foreach ([$events, $hourly] as $table) {
                $this->query("ALTER TABLE {$table} MODIFY SETTING non_replicated_deduplication_window = " . self::DEDUPLICATION_WINDOW);
            }
        }

        // A view only sees rows inserted after it exists, so it is created before any event is written.
        // NULL (neither a user id nor an IP) is skipped by uniq.
        $this->query(<<<SQL
            CREATE MATERIALIZED VIEW IF NOT EXISTS {$view} TO {$hourly} AS
            SELECT
                `projectId`,
                `issueId`,
                toStartOfHour(toDateTime(`timestamp`)) AS `hour`,
                `environment`,
                `release`,
                count() AS `events`,
                uniqState(if(`userId` != '', `userId`, if(`ip` != '', `ip`, NULL))) AS `users`,
                min(`timestamp`) AS `firstSeen`,
                max(`timestamp`) AS `lastSeen`
            FROM {$events}
            GROUP BY `projectId`, `issueId`, `hour`, `environment`, `release`
            SQL);
    }

    /** @return array<string, mixed> */
    public function healthCheck(): array
    {
        try {
            $this->connect();
            $rows = $this->rows($this->query(
                'SELECT count() AS tables FROM system.tables WHERE database = {database:String} AND name IN ({events:String}, {hourly:String}, {view:String}) FORMAT JSON',
                [
                    'database' => $this->database,
                    'events' => self::TABLE_EVENTS,
                    'hourly' => self::TABLE_ISSUE_HOURLY,
                    'view' => self::VIEW_ISSUE_HOURLY,
                ]
            ));

            return [
                'healthy' => true,
                'schemaReady' => (int) ($rows[0]['tables'] ?? 0) === 3,
                'database' => $this->database,
            ];
        } catch (Throwable $th) {
            return [
                'healthy' => false,
                'schemaReady' => false,
                'error' => $th->getMessage(),
            ];
        }
    }

    /**
     * Whether the database replicates its tables. A Replicated database runs
     * the CREATE on every replica, but a plain MergeTree made there keeps its
     * rows on the replica that wrote them, so reads miss the others' rows.
     */
    private function replicated(): bool
    {
        $rows = $this->rows($this->query(
            'SELECT engine FROM system.databases WHERE name = {database:String} FORMAT JSON',
            ['database' => $this->database]
        ));

        return ($rows[0]['engine'] ?? '') === 'Replicated';
    }

    /** @param array<string, mixed> $params */
    private function query(string $sql, array $params = []): string
    {
        $parts = ['query' => $sql];
        foreach ($params as $key => $value) {
            $parts['param_' . $key] = (string) $value;
        }
        $request = $this->requestFactory->multipart(
            Method::POST,
            ($this->secure ? 'https' : 'http') . "://{$this->host}:{$this->port}/",
            $parts,
            [
                'X-ClickHouse-User' => $this->username,
                'X-ClickHouse-Key' => $this->password,
                'X-ClickHouse-Database' => $this->database,
            ]
        );

        try {
            $response = $this->client()->sendRequest($request);
        } catch (Throwable $th) {
            throw new \RuntimeException('ClickHouse errors query failed: ' . $th->getMessage(), previous: $th);
        }

        $body = (string) $response->getBody();
        if ($response->getStatusCode() !== 200) {
            throw new \RuntimeException('ClickHouse errors query failed with HTTP ' . $response->getStatusCode() . ': ' . $body);
        }

        return $body;
    }

    /** @return list<array<string, mixed>> */
    private function rows(string $response): array
    {
        $data = \json_decode($response, true);

        return \is_array($data) && \is_array($data['data'] ?? null) ? $data['data'] : [];
    }

    private function connect(): void
    {
        if ($this->host !== null) {
            return;
        }
        if ($this->dsn === '') {
            throw new \RuntimeException('Errors ClickHouse connection is not configured');
        }

        try {
            $dsn = new DSN($this->dsn);
        } catch (\InvalidArgumentException $exception) {
            throw new \RuntimeException('Invalid errors ClickHouse DSN: ' . $exception->getMessage(), previous: $exception);
        }

        $this->host = $dsn->getHost();
        $this->port = (int) ($dsn->getPort() ?: 8123);
        $this->database = \ltrim($dsn->getPath(), '/') ?: 'default';
        $this->username = $dsn->getUser() ?: 'default';
        $this->password = $dsn->getPassword();
        $this->secure = \strtolower((string) $dsn->getParam('secure', '')) === 'true';

        $this->identifier($this->database);
    }

    private function identifier(string $value): string
    {
        if ($value === '' || \str_contains($value, '`') || \str_contains($value, '.') || \str_contains($value, ' ')) {
            throw new \RuntimeException("Invalid ClickHouse identifier: {$value}");
        }

        $first = $value[0];
        if (!(($first >= 'A' && $first <= 'Z') || ($first >= 'a' && $first <= 'z') || $first === '_')) {
            throw new \RuntimeException("Invalid ClickHouse identifier: {$value}");
        }

        $length = \strlen($value);
        for ($i = 1; $i < $length; $i++) {
            $char = $value[$i];
            if (!(($char >= 'A' && $char <= 'Z') || ($char >= 'a' && $char <= 'z') || ($char >= '0' && $char <= '9') || $char === '_')) {
                throw new \RuntimeException("Invalid ClickHouse identifier: {$value}");
            }
        }

        return '`' . $value . '`';
    }

    private function client(): ClientInterface
    {
        return $this->client ?? throw new \RuntimeException('Errors ClickHouse HTTP client is not configured');
    }
}
