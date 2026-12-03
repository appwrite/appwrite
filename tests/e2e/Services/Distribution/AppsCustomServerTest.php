<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class AppsCustomServerTest extends Scope
{
    use DistributionBase;
    use AppsBase;
    use ProjectCustom;
    use SideServer;

    public function testGetAppOfAnotherProject(): void
    {
        $created = $this->createApp();
        $this->assertSame(201, $created['headers']['status-code']);
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $app = $this->client->call(Client::METHOD_GET, '/distribution/apps/' . $created['body']['$id'], $headers);
        $this->assertSame(404, $app['headers']['status-code']);
        $this->assertSame('distribution_app_not_found', $app['body']['type']);
    }

    public function testUpdateAppOfAnotherProject(): void
    {
        $created = $this->createApp();
        $this->assertSame(201, $created['headers']['status-code']);
        $appId = $created['body']['$id'];
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $update = $this->client->call(Client::METHOD_PATCH, '/distribution/apps/' . $appId, $headers, ['name' => 'Taken']);
        $this->assertSame(404, $update['headers']['status-code']);
        $this->assertSame('distribution_app_not_found', $update['body']['type']);

        $this->assertSame($created['body']['name'], $this->getApp($appId)['body']['name']);
    }

    public function testDeleteAppOfAnotherProject(): void
    {
        $created = $this->createApp();
        $this->assertSame(201, $created['headers']['status-code']);
        $appId = $created['body']['$id'];
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $deleted = $this->client->call(Client::METHOD_DELETE, '/distribution/apps/' . $appId, $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);
        $this->assertSame('distribution_app_not_found', $deleted['body']['type']);

        $this->assertSame($created['body']['name'], $this->getApp($appId)['body']['name']);
    }

    public function testListAppsExcludesAnotherProject(): void
    {
        $created = $this->createApp();
        $this->assertSame(201, $created['headers']['status-code']);
        $headers = $this->otherProjectHeaders();

        /**
         * Test for FAILURE
         */
        $list = $this->client->call(Client::METHOD_GET, '/distribution/apps', $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotContains($created['body']['$id'], \array_column($list['body']['apps'], '$id'));
    }
}
