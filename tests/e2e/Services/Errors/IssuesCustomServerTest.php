<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Errors;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Query;

final class IssuesCustomServerTest extends Scope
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

    /**
     * Sends an event and waits for the errors worker to group it into an issue.
     *
     * @return array<string, mixed>
     */
    private function issue(string $message): array
    {
        // Remove once the errors worker lands (F2, apps/worker-errors).
        if (!\is_dir(\dirname(__DIR__, 4) . '/apps/worker-errors')) {
            $this->markTestSkipped('Needs the errors worker (F2) to group ingested events into issues.');
        }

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
}
