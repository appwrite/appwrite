<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\Database\Query;

final class ErrorsCustomServerTest extends Scope
{
    use ErrorsBase;
    use ProjectCustom;
    use SideServer;

    public function getHeaders(): array
    {
        return ['x-appwrite-key' => $this->getNewKey(['errors.write'])];
    }

    public function testCreateEventWithoutScope(): void
    {
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['errors.read']),
        ], [
            'message' => 'a',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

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

    /**
     * Sends an event and waits for the errors worker to group it into an issue.
     *
     * @return array<string, mixed>
     */
    private function issue(string $message): array
    {
        $headers = $this->headers();
        $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
            'message' => $message,
            'environment' => 'production',
            'release' => '1.0.0',
            'tags' => ['runtime' => 'node-22'],
            'exception' => ['values' => [['type' => 'TypeError', 'value' => $message]]],
        ]);
        $this->assertSame(202, $response['headers']['status-code']);

        $issue = [];
        $this->assertEventually(function () use ($headers, $message, &$issue) {
            $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $headers, [
                'queries' => [Query::search('search', $message)->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(1, $response['body']['total']);
            // Counted once its event is stored, so the issue no longer changes under the caller.
            $this->assertSame(1, $response['body']['issues'][0]['count']);
            $issue = $response['body']['issues'][0];
        });

        return $issue;
    }

    public function testListIssues(): void
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $this->headers(), [
            'queries' => [Query::equal('status', ['unresolved'])->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $this->headers(), [
            'queries' => [Query::equal('notes', ['x'])->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $this->headers(['errors.write']));
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);
    }

    public function testGetIssue(): void
    {
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/issues/missing', $this->headers());
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_issue_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/errors/issues/missing', $this->headers(), [
            'status' => 'muted',
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
    }

    public function testUpdateIssue(): void
    {
        $headers = $this->headers();
        $issue = $this->issue('update ' . \bin2hex(\random_bytes(4)));
        $path = '/errors/issues/' . $issue['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'status' => 'resolved',
            'resolvedInRelease' => '1.0.1',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('resolved', $response['body']['status']);
        $this->assertSame('1.0.1', $response['body']['resolvedInRelease']);
        $this->assertNotNull($response['body']['resolvedAt']);

        $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'status' => 'ignored',
            'ignoreCount' => 10,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($issue['count'] + 10, $response['body']['ignoreCount']);
        $this->assertNull($response['body']['resolvedAt']);

        $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'assigneeId' => 'u1',
            'notes' => 'Looking',
        ]);
        $this->assertSame('ignored', $response['body']['status']);
        $this->assertSame('u1', $response['body']['assigneeId']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'status' => 'muted',
            'ignoreCount' => 10,
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testListIssueEvents(): void
    {
        $headers = $this->headers();
        $issue = $this->issue('events ' . \bin2hex(\random_bytes(4)));
        $path = '/errors/issues/' . $issue['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, $path . '/events', $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $event = $response['body']['events'][0];
        $this->assertSame('TypeError', $event['type']);

        $response = $this->client->call(Client::METHOD_GET, $path . '/events/' . $event['$id'], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('production', $response['body']['environment']);

        $response = $this->client->call(Client::METHOD_GET, $path . '/tags', $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertContains('runtime', \array_column($response['body']['tags'], 'key'));

        $response = $this->client->call(Client::METHOD_GET, $path . '/tags/runtime', $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('node-22', $response['body']['values'][0]['value']);
        $this->assertSame(1, $response['body']['values'][0]['count']);

        $response = $this->client->call(Client::METHOD_GET, '/errors/usage', $headers, [
            'issueId' => $issue['$id'],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertCount(24, $response['body']['series']);

        $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $headers, [
            'environment' => 'production',
        ]);
        $this->assertContains($issue['$id'], \array_column($response['body']['issues'], '$id'));

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, $path . '/events/' . \str_repeat('0', 32), $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_event_not_found', $response['body']['type']);
    }

    public function testDeleteIssue(): void
    {
        $headers = $this->headers();
        $issue = $this->issue('delete ' . \bin2hex(\random_bytes(4)));

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/errors/issues/' . $issue['$id'], $headers);
        $this->assertSame(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/errors/issues/' . $issue['$id'], $headers);
        $this->assertSame(404, $response['headers']['status-code']);
    }

    /**
     * Creates a release and returns its ID.
     */
    private function release(string $version): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/errors/releases', $this->headers(), [
            'releaseId' => Id::unique(),
            'version' => $version,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    /**
     * @return array<string, mixed>
     */
    private function upload(string $releaseId, string $name, string $contents, array $scopes = ['errors.read', 'errors.write']): array
    {
        return $this->client->call(Client::METHOD_POST, '/errors/releases/' . $releaseId . '/artifacts', \array_merge($this->headers($scopes), [
            'content-type' => 'multipart/form-data',
        ]), [
            'name' => $name,
            'file' => new \CURLFile('data://application/json;base64,' . \base64_encode($contents), 'application/json', 'app.js.map'),
        ]);
    }

    private function sourceMap(): string
    {
        return (string) \file_get_contents(__DIR__ . '/../../../resources/errors/main-vRHGFB4m.js.map');
    }

    public function testCreateArtifact(): void
    {
        $headers = $this->headers();
        $releaseId = $this->release('web@' . \bin2hex(\random_bytes(4)));
        $path = '/errors/releases/' . $releaseId . '/artifacts';
        $name = '~/assets/main-vRHGFB4m.js.map';

        /**
         * Test for SUCCESS
         */
        $response = $this->upload($releaseId, $name, $this->sourceMap());
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($releaseId, $response['body']['releaseId']);
        $this->assertSame('sourcemap', $response['body']['type']);
        $this->assertSame($name, $response['body']['name']);
        $this->assertSame(\strlen($this->sourceMap()), $response['body']['size']);
        $this->assertSame(\hash('sha256', $this->sourceMap()), $response['body']['checksum']);
        $artifactId = $response['body']['$id'];

        $response = $this->upload($releaseId, $name, $this->sourceMap());
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($artifactId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertSame($artifactId, $response['body']['artifacts'][0]['$id']);

        $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::equal('name', [$name])->toString()],
        ]);
        $this->assertSame(1, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, $path . '/' . $artifactId, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($name, $response['body']['name']);

        $response = $this->client->call(Client::METHOD_DELETE, $path . '/' . $artifactId, $headers);
        $this->assertSame(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, $path . '/' . $artifactId, $headers);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_artifact_not_found', $response['body']['type']);

        $response = $this->upload($releaseId, $name, 'console.log(1);');
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('errors_artifact_invalid', $response['body']['type']);

        $response = $this->upload('missing', $name, $this->sourceMap());
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('errors_release_not_found', $response['body']['type']);

        $response = $this->upload($releaseId, $name, $this->sourceMap(), ['errors.read']);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, $path, $this->headers(['errors.write']));
        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testSourceMaps(): void
    {
        $headers = $this->headers();
        $version = 'web@' . \bin2hex(\random_bytes(4));
        $releaseId = $this->release($version);
        $response = $this->upload($releaseId, '~/assets/main-vRHGFB4m.js.map', $this->sourceMap());
        $this->assertSame(201, $response['headers']['status-code']);

        // Letters only, so grouping does not collapse it into every other run's.
        $marker = \substr(\str_shuffle('abcdefghijklmnopqrstuvwxyz'), 0, 12);
        $value = "Cannot read properties of undefined (reading 'toFixed') " . $marker;
        $url = 'https://shop.example.com/assets/main-vRHGFB4m.js';
        $dev = 'http://localhost:5173';
        $frames = [
            'minified' => [
                ['abs_path' => $url, 'filename' => '/assets/main-vRHGFB4m.js', 'function' => '', 'lineno' => 2, 'colno' => 66],
                ['abs_path' => $url, 'filename' => '/assets/main-vRHGFB4m.js', 'function' => 'globalThis.renderCart', 'lineno' => 1, 'colno' => 132],
                ['abs_path' => $url, 'filename' => '/assets/main-vRHGFB4m.js', 'function' => 'e', 'lineno' => 1, 'colno' => 29],
            ],
            // What a dev server's build of the same code sends.
            'mapped' => [
                ['abs_path' => $dev . '/src/main.js', 'filename' => '/src/main.js', 'function' => '', 'lineno' => 14, 'colno' => 19],
                ['abs_path' => $dev . '/src/main.js', 'filename' => '/src/main.js', 'function' => 'globalThis.renderCart', 'lineno' => 6, 'colno' => 16],
                ['abs_path' => $dev . '/src/util/format.js', 'filename' => '/src/util/format.js', 'function' => 'formatPrice', 'lineno' => 2, 'colno' => 29],
            ],
        ];
        $ids = [];
        foreach ($frames as $kind => $stack) {
            $response = $this->client->call(Client::METHOD_POST, '/errors/events', $headers, [
                'release' => $version,
                'platform' => 'javascript',
                'exception' => ['values' => [[
                    'type' => 'TypeError',
                    'value' => $value,
                    'stacktrace' => ['frames' => $stack],
                ]]],
            ]);
            $this->assertSame(202, $response['headers']['status-code']);
            $ids[$kind] = $response['body']['$id'];
        }

        /**
         * Test for SUCCESS
         */
        $issue = [];
        $this->assertEventually(function () use ($headers, $marker, &$issue) {
            $response = $this->client->call(Client::METHOD_GET, '/errors/issues', $headers, [
                'queries' => [Query::search('search', $marker)->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(1, $response['body']['total']);
            $issue = $response['body']['issues'][0];
            // The issue's counts trail by up to a minute; its events do not.
            $response = $this->client->call(Client::METHOD_GET, '/errors/issues/' . $issue['$id'] . '/events', $headers);
            $this->assertSame(2, $response['body']['total']);
        });

        $response = $this->client->call(Client::METHOD_GET, '/errors/issues/' . $issue['$id'] . '/events/' . $ids['minified'], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $exception = $response['body']['exception'][0];
        $innermost = $exception['stacktrace']['frames'][2];
        $this->assertSame('src/util/format.js', $innermost['filename']);
        $this->assertSame(2, $innermost['lineno']);
        $this->assertSame('formatPrice', $innermost['function']);
        $this->assertSame('  const amount = item.price.toFixed(2);', $innermost['context_line']);
        $this->assertSame('src/main.js', $exception['stacktrace']['frames'][1]['filename']);
        $this->assertSame(6, $exception['stacktrace']['frames'][1]['lineno']);
        $this->assertSame($url, $exception['raw_stacktrace']['frames'][2]['abs_path']);
        $this->assertSame(29, $exception['raw_stacktrace']['frames'][2]['colno']);

        $response = $this->client->call(Client::METHOD_GET, '/errors/issues/' . $issue['$id'] . '/events/' . $ids['mapped'], $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayNotHasKey('raw_stacktrace', $response['body']['exception'][0]);
    }
}
