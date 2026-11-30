<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class TargetsCustomServerTest extends Scope
{
    use DistributionBase;
    use TargetsBase;
    use ProjectCustom;
    use SideServer;

    public function testGetTargetOfAnotherProject(): void
    {
        ['path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $target = $this->client->call(Client::METHOD_GET, $path . '/' . $targetId, $headers);
        $this->assertSame(404, $target['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $target['body']['type']);
    }

    public function testUpdateTargetOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $update = $this->client->call(Client::METHOD_PATCH, $path . '/' . $targetId, $headers, ['automatic' => true]);
        $this->assertSame(404, $update['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $update['body']['type']);

        $fetched = $this->getTarget($appId, $targetId);
        $this->assertSame(200, $fetched['headers']['status-code']);
        $this->assertFalse($fetched['body']['automatic']);
    }

    public function testDeleteTargetOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $deleted = $this->client->call(Client::METHOD_DELETE, $path . '/' . $targetId, $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $deleted['body']['type']);

        $fetched = $this->getTarget($appId, $targetId);
        $this->assertSame(200, $fetched['headers']['status-code']);
        $this->assertFalse($fetched['body']['automatic']);
    }

    public function testListTargetsExcludesAnotherProject(): void
    {
        ['path' => $path, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $list = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertSame([], $list['body']['targets']);
    }

    /**
     * Creates a target in this project and an app with the same ID in another project.
     *
     * @return array{appId: string, path: string, targetId: string, headers: array<string, string>}
     */
    private function arrange(): array
    {
        $app = $this->createApp();
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $created = $this->createTarget($appId);
        $this->assertSame(201, $created['headers']['status-code']);

        $headers = $this->otherProjectHeaders();
        $this->mirrorApp($appId, $headers);

        return [
            'appId' => $appId,
            'path' => '/distribution/apps/' . $appId . '/targets',
            'targetId' => $created['body']['$id'],
            'headers' => $headers,
        ];
    }
}
