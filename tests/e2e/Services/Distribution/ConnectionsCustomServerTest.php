<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class ConnectionsCustomServerTest extends Scope
{
    use DistributionBase;
    use MockStores;
    use ConnectionsBase;
    use ProjectCustom;
    use SideServer;

    public function testGetConnectionOfAnotherProject(): void
    {
        $created = $this->createGoogleConnection();
        $this->assertSame(201, $created['headers']['status-code']);
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $connection = $this->client->call(Client::METHOD_GET, '/distribution/connections/' . $created['body']['$id'], $headers);
        $this->assertSame(404, $connection['headers']['status-code']);
        $this->assertSame('distribution_connection_not_found', $connection['body']['type']);
    }

    public function testUpdateConnectionOfAnotherProject(): void
    {
        $created = $this->createGoogleConnection();
        $this->assertSame(201, $created['headers']['status-code']);
        $connectionId = $created['body']['$id'];
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $update = $this->client->call(Client::METHOD_PATCH, '/distribution/connections/google/' . $connectionId, $headers, ['name' => 'Taken']);
        $this->assertSame(404, $update['headers']['status-code']);
        $this->assertSame('distribution_connection_not_found', $update['body']['type']);

        $this->assertSame($created['body']['name'], $this->getConnection($connectionId)['body']['name']);
    }

    public function testDeleteConnectionOfAnotherProject(): void
    {
        $created = $this->createGoogleConnection();
        $this->assertSame(201, $created['headers']['status-code']);
        $connectionId = $created['body']['$id'];
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $deleted = $this->client->call(Client::METHOD_DELETE, '/distribution/connections/' . $connectionId, $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);

        $this->assertSame($created['body']['name'], $this->getConnection($connectionId)['body']['name']);
    }

    public function testListConnectionsExcludesAnotherProject(): void
    {
        $created = $this->createGoogleConnection();
        $this->assertSame(201, $created['headers']['status-code']);
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $list = $this->client->call(Client::METHOD_GET, '/distribution/connections', $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotContains($created['body']['$id'], \array_column($list['body']['connections'], '$id'));
    }
}
