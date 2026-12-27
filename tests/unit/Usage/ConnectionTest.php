<?php

declare(strict_types=1);

namespace Tests\Unit\Usage;

use Appwrite\Usage\Connection;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Usage\Adapter\ClickHouse;
use Utopia\Usage\Usage;

final class ConnectionTest extends TestCase
{
    public function testSetupAppliesTheSchemaThroughAWrappedConnection(): void
    {
        $usage = new class (new ClickHouse('clickhouse')) extends Usage {
            public int $setups = 0;

            public function setup(): void
            {
                $this->setups++;
            }
        };

        Connection::fromUsage($usage)->setup();

        $this->assertSame(1, $usage->setups, 'The usage-setup task must apply the schema on a wrapped connection');
    }

    public function testWrappedConnectionIsReadyWithoutAHealthCheck(): void
    {
        $usage = new class (new ClickHouse('clickhouse')) extends Usage {
            public function healthCheck(): array
            {
                throw new \LogicException('A wrapped connection must not run a health check');
            }
        };

        $this->assertTrue(Connection::fromUsage($usage)->isReady());
    }

    public function testHealthCheckProbesEveryTableWithoutReadingAcrossTenants(): void
    {
        $usage = new class (new ClickHouse('clickhouse')) extends Usage {
            /** @var list<string> */
            public array $probes = [];

            public function healthCheck(): array
            {
                return ['healthy' => true];
            }

            public function find(string $tenant, array $queries = [], ?string $type = null): array
            {
                $this->probes[] = $tenant . ':' . $type;

                return [];
            }

            public function findAcrossTenants(array $queries = [], ?string $type = null): array
            {
                throw new \LogicException('A cross-tenant probe scans purged rows');
            }

            public function findDaily(string $tenant, array $queries = []): array
            {
                $this->probes[] = $tenant . ':daily';

                return [];
            }
        };

        $health = Connection::fromUsage($usage)->healthCheck();

        $this->assertTrue($health['schemaReady']);
        $this->assertEqualsCanonicalizing([
            '__health__:' . Usage::TYPE_EVENT,
            '__health__:' . Usage::TYPE_GAUGE,
            '__health__:daily',
        ], $usage->probes);
    }

    public function testDsnSchemeSelectsTheTransport(): void
    {
        $client = new class () implements ClientInterface {
            /** @var list<string> */
            public array $schemes = [];

            public function sendRequest(RequestInterface $request): ResponseInterface
            {
                $this->schemes[] = $request->getUri()->getScheme();

                throw new \RuntimeException('No network in this test');
            }
        };

        foreach ([
            'https://user:pass@clickhouse:8443/appwrite' => 'https',
            'http://user:pass@clickhouse:8123/appwrite?secure=true' => 'https',
            'http://user:pass@clickhouse:8123/appwrite' => 'http',
        ] as $dsn => $scheme) {
            $client->schemes = [];
            (new Connection(enabled: true, dsn: $dsn, client: $client))->getUsage()->healthCheck();

            $this->assertSame([$scheme], \array_values(\array_unique($client->schemes)), "Wrong transport for {$dsn}");
        }
    }
}
