<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\Database\Query;

final class ReleasesCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    /**
     * @return array<string, string>
     */
    private function headers(array $scopes = ['errors.read', 'errors.write']): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey($scopes),
        ];
    }

    public function testCreateRelease(): void
    {
        $headers = $this->headers();
        $version = 'web@' . \bin2hex(\random_bytes(4));

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
            'version' => $version,
            'environment' => 'production',
            'commit' => '7c3b1f0',
            'dateReleased' => '2026-11-01T00:00:00.000+00:00',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($version, $response['body']['version']);
        $this->assertSame('active', $response['body']['status']);
        $this->assertSame(1793491200, $response['body']['ordinal']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
            'version' => $version,
            'environment' => 'staging',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
            'version' => $version,
            'environment' => 'production',
        ]);
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame('errors_release_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $this->headers(['errors.read']), [
            'releaseId' => Id::unique(),
            'version' => 'other',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

    public function testListReleases(): void
    {
        $headers = $this->headers();
        $environment = 'list-' . \bin2hex(\random_bytes(4));
        foreach (['1.0.0' => '2026-10-01T00:00:00.000+00:00', '1.1.0' => '2026-11-01T00:00:00.000+00:00'] as $version => $date) {
            $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
                'releaseId' => Id::unique(),
                'version' => $version,
                'environment' => $environment,
                'dateReleased' => $date,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
        }

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/releases', $headers, [
            'queries' => [Query::equal('environment', [$environment])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $this->assertSame('1.1.0', $response['body']['releases'][0]['version']);
        $this->assertSame('1.0.0', $response['body']['releases'][1]['version']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/releases', $headers, [
            'queries' => [Query::equal('notes', ['x'])->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateRelease(): void
    {
        $headers = $this->headers();
        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
            'version' => 'update-' . \bin2hex(\random_bytes(4)),
            'notes' => 'First',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/errors/releases/' . $id, $headers, [
            'status' => 'archived',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('archived', $response['body']['status']);
        $this->assertSame('First', $response['body']['notes']);

        $response = $this->client->call(Client::METHOD_GET, '/errors/releases/' . $id, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('archived', $response['body']['status']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/errors/releases/' . $id, $headers, [
            'status' => 'gone',
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/errors/releases/missing', $headers, [
            'status' => 'archived',
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_release_not_found', $response['body']['type']);
    }

    public function testDeleteRelease(): void
    {
        $headers = $this->headers();
        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $headers, [
            'releaseId' => Id::unique(),
            'version' => 'delete-' . \bin2hex(\random_bytes(4)),
        ]);
        $id = $response['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/errors/releases/' . $id, $headers);
        $this->assertSame(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/releases/' . $id, $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_release_not_found', $response['body']['type']);
    }
}
