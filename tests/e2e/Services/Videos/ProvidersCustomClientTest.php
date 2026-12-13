<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;

/**
 * DRM accounts are the project's: no session and no guest reaches them.
 */
final class ProvidersCustomClientTest extends Scope
{
    use ProjectCustom;
    use SideClient;

    /**
     * @return \Iterator<string, array{string, string}>
     */
    public static function routes(): \Iterator
    {
        yield 'list' => [Client::METHOD_GET, '/project/videos/providers'];
        yield 'get' => [Client::METHOD_GET, '/project/videos/providers/any'];
        yield 'delete' => [Client::METHOD_DELETE, '/project/videos/providers/any'];
        yield 'create widevine' => [Client::METHOD_POST, '/project/videos/providers/widevine'];
        yield 'update widevine' => [Client::METHOD_PATCH, '/project/videos/providers/widevine/any'];
        yield 'create playready' => [Client::METHOD_POST, '/project/videos/providers/playready'];
        yield 'update playready' => [Client::METHOD_PATCH, '/project/videos/providers/playready/any'];
        yield 'create fairplay' => [Client::METHOD_POST, '/project/videos/providers/fairplay'];
        yield 'update fairplay' => [Client::METHOD_PATCH, '/project/videos/providers/fairplay/any'];
        yield 'create clearkey' => [Client::METHOD_POST, '/project/videos/providers/clearkey'];
        yield 'update clearkey' => [Client::METHOD_PATCH, '/project/videos/providers/clearkey/any'];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('routes')]
    public function testASessionIsRefused(string $method, string $path): void
    {
        $response = $this->client->call($method, $path, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['providerId' => 'unique()', 'name' => 'x']);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('routes')]
    public function testAGuestIsRefused(string $method, string $path): void
    {
        $response = $this->client->call($method, $path, [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['providerId' => 'unique()', 'name' => 'x']);

        $this->assertSame(401, $response['headers']['status-code']);
    }
}
