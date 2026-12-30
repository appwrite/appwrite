<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Project;

use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;

/**
 * Project settings are for keys and the Console: no session and no guest reaches them.
 */
final class ProjectCustomClientTest extends Scope
{
    use ProjectCustom;
    use SideClient;

    /**
     * @return \Iterator<string, array{string, string}>
     */
    public static function videoDrmProviderRoutes(): \Iterator
    {
        yield 'list' => [Client::METHOD_GET, '/project/videos/providers'];
        yield 'get' => [Client::METHOD_GET, '/project/videos/providers/any'];
        yield 'delete' => [Client::METHOD_DELETE, '/project/videos/providers/any'];
        yield 'create axinom' => [Client::METHOD_POST, '/project/videos/providers/axinom'];
        yield 'update axinom' => [Client::METHOD_PATCH, '/project/videos/providers/axinom/any'];
        yield 'create clearkey' => [Client::METHOD_POST, '/project/videos/providers/clearkey'];
        yield 'update clearkey' => [Client::METHOD_PATCH, '/project/videos/providers/clearkey/any'];
    }

    /**
     * What a refused request left behind, as the project's own key sees it.
     */
    private function countVideoDrmProviders(): int
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertSame(200, $list['headers']['status-code']);

        return $list['body']['total'];
    }

    #[DataProvider('videoDrmProviderRoutes')]
    public function testVideoDrmProvidersSessionRefused(string $method, string $path): void
    {
        $response = $this->client->call($method, $path, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['providerId' => 'unique()', 'name' => 'x']);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(0, $this->countVideoDrmProviders());
    }

    #[DataProvider('videoDrmProviderRoutes')]
    public function testVideoDrmProvidersGuestRefused(string $method, string $path): void
    {
        $response = $this->client->call($method, $path, [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], ['providerId' => 'unique()', 'name' => 'x']);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame(0, $this->countVideoDrmProviders());
    }
}
