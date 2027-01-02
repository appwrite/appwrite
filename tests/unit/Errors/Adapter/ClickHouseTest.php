<?php

declare(strict_types=1);

namespace Tests\Unit\Errors\Adapter;

use Appwrite\Errors\Adapter\ClickHouse;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class ClickHouseTest extends TestCase
{
    public function testSetupCreatesEventsTable(): void
    {
        $client = new CapturingClient();

        $this->store($client)->setup();

        $bodies = $this->bodies($client);
        $this->assertCount(8, $bodies);
        $this->assertStringContainsString('CREATE DATABASE IF NOT EXISTS `appwrite`', $bodies[0]);
        $this->assertStringContainsString('SELECT engine FROM system.databases', $bodies[1]);
        $this->assertStringContainsString('CREATE TABLE IF NOT EXISTS `appwrite`.`errors_events`', $bodies[2]);
        $this->assertStringContainsString('`projectId` String,', $bodies[2]);
        $this->assertStringContainsString('ENGINE = MergeTree', $bodies[2]);
        $this->assertStringContainsString('PARTITION BY toYYYYMM(`timestamp`)', $bodies[2]);
        $this->assertStringContainsString('ORDER BY (`projectId`, `issueId`, `timestamp`, `eventId`)', $bodies[2]);
        $this->assertStringContainsString('`retentionDays` UInt16 DEFAULT 30', $bodies[2]);
        $this->assertStringContainsString('TTL toDateTime(`timestamp`) + toIntervalDay(`retentionDays`) WHERE `retentionDays` > 0', $bodies[2]);
        $this->assertStringContainsString('SETTINGS ttl_only_drop_parts = 0, non_replicated_deduplication_window = 1000', $bodies[2]);
        $this->assertStringContainsString('MODIFY COLUMN `retentionDays` UInt16 DEFAULT 30', $bodies[3]);
    }

    public function testSetupCreatesHourlyAggregateBeforeItsView(): void
    {
        $client = new CapturingClient();

        $this->store($client)->setup();

        $bodies = $this->bodies($client);
        $this->assertStringContainsString('CREATE TABLE IF NOT EXISTS `appwrite`.`errors_issue_hourly`', $bodies[4]);
        $this->assertStringContainsString('ENGINE = AggregatingMergeTree', $bodies[4]);
        $this->assertStringContainsString('ORDER BY (`projectId`, `issueId`, `hour`, `environment`, `release`)', $bodies[4]);
        $this->assertStringContainsString('TTL `hour` + INTERVAL 400 DAY', $bodies[4]);
        $this->assertStringContainsString('SETTINGS ttl_only_drop_parts = 1, non_replicated_deduplication_window = 1000', $bodies[4]);
        $this->assertStringContainsString('ALTER TABLE `appwrite`.`errors_events` MODIFY SETTING non_replicated_deduplication_window = 1000', $bodies[5]);
        $this->assertStringContainsString('ALTER TABLE `appwrite`.`errors_issue_hourly` MODIFY SETTING non_replicated_deduplication_window = 1000', $bodies[6]);
        $this->assertStringContainsString('CREATE MATERIALIZED VIEW IF NOT EXISTS `appwrite`.`errors_issue_hourly_mv` TO `appwrite`.`errors_issue_hourly`', $bodies[7]);
        $this->assertStringContainsString('FROM `appwrite`.`errors_events`', $bodies[7]);
    }

    public function testSetupCreatesReplicatedTablesInAReplicatedDatabase(): void
    {
        $client = new CapturingClient([
            new Response(200),
            new Response(200, body: new Stream(\json_encode(['data' => [['engine' => 'Replicated']]], JSON_THROW_ON_ERROR))),
        ]);

        $this->store($client)->setup();

        $bodies = $this->bodies($client);
        $this->assertStringContainsString('ENGINE = ReplicatedMergeTree', $bodies[2]);
        $this->assertStringContainsString('ENGINE = ReplicatedAggregatingMergeTree', $bodies[4]);
        $this->assertStringNotContainsString('non_replicated_deduplication_window', \implode("\n", $bodies));
    }

    public function testSetupClampsRetentionToTheColumnRange(): void
    {
        $client = new CapturingClient();

        (new ClickHouse('http://appwrite:secret@clickhouse:8123/appwrite', $client, retention: 100_000))->setup();

        $this->assertStringContainsString('`retentionDays` UInt16 DEFAULT 65535', $this->bodies($client)[2]);
        $this->assertStringContainsString('`retentionDays` UInt16 DEFAULT 65535', $this->bodies($client)[3]);
    }

    public function testHealthCheckIsReadyWhenEveryTableExists(): void
    {
        $client = new CapturingClient([
            new Response(200, body: new Stream(\json_encode(['data' => [['tables' => 3]]], JSON_THROW_ON_ERROR))),
        ]);

        $health = $this->store($client)->healthCheck();

        $this->assertTrue($health['healthy']);
        $this->assertTrue($health['schemaReady']);
    }

    public function testHealthCheckIsNotReadyWhenATableIsMissing(): void
    {
        $client = new CapturingClient([
            new Response(200, body: new Stream(\json_encode(['data' => [['tables' => 2]]], JSON_THROW_ON_ERROR))),
        ]);

        $health = $this->store($client)->healthCheck();

        $this->assertTrue($health['healthy']);
        $this->assertFalse($health['schemaReady']);
    }

    public function testHealthCheckReportsAnUnreachableServer(): void
    {
        $health = $this->store(new FailingClient())->healthCheck();

        $this->assertFalse($health['healthy']);
        $this->assertFalse($health['schemaReady']);
    }

    private function store(ClientInterface $client): ClickHouse
    {
        return new ClickHouse(
            dsn: 'http://appwrite:secret@clickhouse:8123/appwrite',
            client: $client,
        );
    }

    /** @return list<string> */
    private function bodies(CapturingClient $client): array
    {
        return \array_map(
            static fn (RequestInterface $request): string => (string) $request->getBody(),
            $client->requests
        );
    }
}

final class CapturingClient implements ClientInterface
{
    /** @var list<RequestInterface> */
    public array $requests = [];

    /** @param list<ResponseInterface> $responses */
    public function __construct(private array $responses = [])
    {
    }

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $this->requests[] = $request;

        return \array_shift($this->responses) ?? new Response(200);
    }
}

final class FailingClient implements ClientInterface
{
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        throw new \RuntimeException('ClickHouse unavailable');
    }
}
