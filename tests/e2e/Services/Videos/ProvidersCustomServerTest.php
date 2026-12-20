<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class ProvidersCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;
    use ProvidersBase;

    public function testAKeyWithoutTheProviderScopesIsRefused(): void
    {
        // getNewKey() works on the cached project, so it has to exist first.
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['videos.read', 'videos.write']),
        ];

        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $headers);
        $this->assertSame(401, $list['headers']['status-code']);

        $create = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $headers, [
            'providerId' => 'unique()',
            'name' => 'Clear Key',
        ]);
        $this->assertSame(401, $create['headers']['status-code']);

        $reader = $this->getNewKey(['project.videos.drm.providers.read']);
        $read = $this->client->call(Client::METHOD_GET, '/project/videos/providers', \array_merge($headers, ['x-appwrite-key' => $reader]));
        $this->assertSame(200, $read['headers']['status-code']);

        $write = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', \array_merge($headers, ['x-appwrite-key' => $reader]), [
            'providerId' => 'unique()',
            'name' => 'Clear Key',
        ]);
        $this->assertSame(401, $write['headers']['status-code']);
    }
}
