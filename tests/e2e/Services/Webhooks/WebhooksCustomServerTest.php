<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Webhooks;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\System\System;

final class WebhooksCustomServerTest extends Scope
{
    use WebhooksBase;
    use ProjectCustom;
    use SideServer;

    public function testReadOnlyKeyCannotRecoverAuthPassword(): void
    {
        $webhook = $this->createWebhook(
            Id::unique(),
            'Read Scope Password Test',
            ['users.*.create'],
            null,
            'https://appwrite.io',
            null,
            'hook-user',
            'hook-password'
        );
        $this->assertSame(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['webhooks.read']),
        ];

        $client = $this->clientWithoutHandover();
        $get = $client->call(Client::METHOD_GET, '/webhooks/' . $webhookId, $headers);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('hook-user', $get['body']['authUsername']);
        $this->assertSame('', $get['body']['authPassword']);
        $this->assertSame('', $get['body']['secret']);

        $list = $client->call(Client::METHOD_GET, '/webhooks', $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotEmpty($list['body']['webhooks']);
        foreach ($list['body']['webhooks'] as $item) {
            $this->assertSame('', $item['authPassword']);
            $this->assertSame('', $item['secret']);
        }

        $this->deleteWebhook($webhookId);
    }

    public function testWebhookSignIns(): void
    {
        $projectId = $this->getProject()['$id'];
        $user = $this->getUser();
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $session = $headers + ['cookie' => 'a_session_' . $projectId . '=' . $user['session']];
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', $session);
        $this->assertSame(201, $jwt['headers']['status-code']);
        $console = $headers + ['cookie' => 'a_session_console=' . $this->getRoot()['session']];
        $scope = 'general_unauthorized_scope';

        $signIns = [
            'key' => [$headers + ['x-appwrite-key' => $this->getNewKey(['webhooks.read', 'webhooks.write'])], null, null],
            'read key' => [$headers + ['x-appwrite-key' => $this->getNewKey(['webhooks.read'])], null, $scope],
            'key without the scope' => [$headers + ['x-appwrite-key' => $this->getNewKey(['locale.read'])], $scope, $scope],
            'admin' => [$console + ['x-appwrite-mode' => 'admin'], null, null],
            'console session without admin mode' => [$console, $scope, $scope],
            'session' => [$session, $scope, $scope],
            'jwt' => [$headers + ['x-appwrite-jwt' => $jwt['body']['jwt']], $scope, $scope],
            'guest' => [$headers, $scope, $scope],
        ];

        $client = $this->clientWithoutHandover();
        foreach ($signIns as $name => [$signIn, $readError, $writeError]) {
            $webhook = $this->createWebhook(Id::unique(), 'Sign in', ['users.*.create'], null, 'https://appwrite.io', true, null, null);
            $this->assertSame(201, $webhook['headers']['status-code'], $name);
            $webhookId = $webhook['body']['$id'];

            foreach (['/webhooks', '/webhooks/' . $webhookId] as $path) {
                $read = $client->call(Client::METHOD_GET, $path, $signIn);
                $this->assertSame($readError === null ? 200 : 401, $read['headers']['status-code'], $name . ' ' . $path);
                $this->assertSame($readError, $read['body']['type'] ?? null, $name . ' ' . $path);
            }

            $delete = $client->call(Client::METHOD_DELETE, '/webhooks/' . $webhookId, $signIn);
            $this->assertSame($writeError === null ? 204 : 401, $delete['headers']['status-code'], $name);
            $this->assertSame($writeError, $delete['body']['type'] ?? null, $name);

            $left = $this->getWebhook($webhookId);
            $this->assertSame($writeError === null ? 404 : 200, $left['headers']['status-code'], $name);
            if ($writeError !== null) {
                $this->deleteWebhook($webhookId);
            }
        }
    }

    public function testDeliveryToAPrivateAddressIsRefusedBeforeConnecting(): void
    {
        // Test for FAILURE: a public name resolving to a private address is refused on the
        // address it resolved to, before any connection, so the log says nothing about the port.
        $userId = Id::unique();
        $webhook = $this->createWebhook(Id::unique(), 'Private', ["users.{$userId}.create"], true, 'http://webhook-' . \uniqid() . '.127.0.0.2.nip.io:6379/', false, null, null);
        $this->assertSame(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        try {
            $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'userId' => $userId,
                'email' => $userId . '@localhost.test',
                'password' => 'password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            $this->assertEventually(function () use ($webhookId) {
                $webhook = $this->getWebhook($webhookId)['body'];
                $this->assertSame(1, $webhook['attempts']);

                $logs = (string) $webhook['logs'];
                $this->assertStringContainsString('resolves to private or reserved address 127.0.0.2', $logs);
                $this->assertStringNotContainsString('not an allowed destination', $logs);
                $this->assertStringNotContainsString('connect', \strtolower($logs));
            }, 15000, 500);
        } finally {
            $this->deleteWebhook($webhookId);
        }
    }

    /**
     * @return array<string, array{string, string}>
     */
    public static function provideWebhookNames(): array
    {
        return [
            'line breaks are left out' => ["Line\r\nBreak\tName", 'LineBreakName'],
            'accented' => ['Café señal', 'Café señal'],
            'japanese' => ['注文の通知', '注文の通知'],
            'emoji' => ['Orders 🚀', 'Orders 🚀'],
            'non-ASCII with line breaks' => ["Zażółć\r\nGęślą 日本語", 'ZażółćGęślą 日本語'],
        ];
    }

    #[DataProvider('provideWebhookNames')]
    public function testWebhookNameIsDelivered(string $name, string $expected): void
    {
        // Test for SUCCESS: any name is accepted, and delivered in its header as UTF-8.
        $userId = Id::unique();
        $webhook = $this->createWebhook(Id::unique(), $name, ["users.{$userId}.create"], true, 'http://request-catcher-webhook:5000/', false, null, null);
        $this->assertSame(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        try {
            $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'userId' => $userId,
                'email' => $userId . '@localhost.test',
                'password' => 'password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            $this->assertEventually(function () use ($webhookId) {
                $this->assertCount(1, $this->webhookDeliveries($webhookId));
            }, 15000, 500);

            $delivery = $this->webhookDeliveries($webhookId)[0];
            // The request catcher shows each byte of a header as one ISO-8859-1 character.
            $received = \mb_convert_encoding($delivery['headers']['X-Appwrite-Webhook-Name'] ?? '', 'ISO-8859-1', 'UTF-8');
            $this->assertSame($expected, $received);
            $this->assertSame(0, $this->getWebhook($webhookId)['body']['attempts']);
        } finally {
            $this->deleteWebhook($webhookId);
        }
    }

    #[Group('queueRetry')]
    public function testRetriedEventIsNotDeliveredToRecreatedProject(): void
    {
        // Test for SUCCESS: an event retried after its project was deleted and a new project
        // was created under the same ID is dropped, not sent to the new project's webhooks.
        $projectId = Id::unique();
        $userId = Id::unique();
        $event = "users.{$userId}.create";

        $this->createProjectWithId($projectId);
        $headers = $this->getProjectAdminHeaders($projectId);

        // Nothing listens on this port, so the delivery fails and the broker parks the event.
        $failing = $this->client->call(Client::METHOD_POST, '/webhooks', $headers, [
            'webhookId' => Id::unique(),
            'name' => 'Failing',
            'events' => [$event],
            'url' => 'http://request-catcher-webhook:5001/',
            'tls' => false,
        ]);
        $this->assertSame(201, $failing['headers']['status-code']);
        $failingId = $failing['body']['$id'];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => 'deleted-' . $userId . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $this->assertEventually(function () use ($headers, $failingId) {
            $webhook = $this->client->call(Client::METHOD_GET, '/webhooks/' . $failingId, $headers);
            $this->assertSame(1, $webhook['body']['attempts']);
        }, 15000, 500);

        $delete = $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, $this->getConsoleSessionHeaders());
        $this->assertSame(204, $delete['headers']['status-code']);

        $this->createProjectWithId($projectId);

        $recreatedUserId = Id::unique();
        $webhook = $this->client->call(Client::METHOD_POST, '/webhooks', $headers, [
            'webhookId' => Id::unique(),
            'name' => 'Recreated',
            'events' => [$event, "users.{$recreatedUserId}.create"],
            'url' => 'http://request-catcher-webhook:5000/',
            'tls' => false,
        ]);
        $this->assertSame(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        // Only the retried event matches this one, and a delivery to it would fail and be recorded on the webhook.
        $stale = $this->client->call(Client::METHOD_POST, '/webhooks', $headers, [
            'webhookId' => Id::unique(),
            'name' => 'Stale',
            'events' => [$event],
            'url' => 'http://request-catcher-webhook:5001/',
            'tls' => false,
        ]);
        $this->assertSame(201, $stale['headers']['status-code']);
        $staleId = $stale['body']['$id'];

        try {
            $this->retryFailedWebhooks();

            // An event of the new project itself, queued after the retried one, is delivered.
            $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
                'userId' => $recreatedUserId,
                'email' => 'recreated-' . $recreatedUserId . '@localhost.test',
                'password' => 'password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            $this->assertEventually(function () use ($webhookId) {
                $this->assertNotEmpty($this->webhookDeliveries($webhookId));
            }, 15000, 500);

            $settled = \microtime(true) + 10;
            while (\microtime(true) < $settled) {
                $this->assertSame(
                    ['recreated-' . $recreatedUserId . '@localhost.test'],
                    \array_map(fn (array $delivery) => $delivery['data']['email'] ?? null, $this->webhookDeliveries($webhookId)),
                    'The event of the deleted project was delivered to the project created under its ID',
                );

                $staleWebhook = $this->client->call(Client::METHOD_GET, '/webhooks/' . $staleId, $headers);
                $this->assertSame(200, $staleWebhook['headers']['status-code']);
                $this->assertSame(0, $staleWebhook['body']['attempts'], 'The event of the deleted project was processed for the project created under its ID');
                $this->assertSame('', $staleWebhook['body']['logs']);
                \usleep(1000000);
            }
        } finally {
            $this->client->call(Client::METHOD_DELETE, '/projects/' . $projectId, $this->getConsoleSessionHeaders());
        }
    }

    private function createProjectWithId(string $projectId): void
    {
        $team = $this->createTeamFixture($this->getConsoleSessionHeaders(), [
            'teamId' => Id::unique(),
            'name' => 'Recreated Project Team',
        ]);
        $this->assertSame(200, $team['headers']['status-code']);

        $project = $this->client->call(Client::METHOD_POST, '/projects', $this->getConsoleSessionHeaders(), [
            'projectId' => $projectId,
            'region' => System::getEnv('_APP_REGION', 'default'),
            'name' => 'Recreated Project',
            'teamId' => $team['body']['$id'],
        ]);
        $this->assertSame(201, $project['headers']['status-code']);
    }

    private function getConsoleSessionHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
    }

    private function getProjectAdminHeaders(string $projectId): array
    {
        return \array_merge($this->getConsoleSessionHeaders(), [
            'x-appwrite-project' => $projectId,
            'x-appwrite-mode' => 'admin',
        ]);
    }

    public function testDeleteUserSessionEventHasCountryName(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $webhook = $this->createWebhook(
            Id::unique(),
            'User session delete events',
            ['users.*.sessions.*.delete'],
            true,
            'http://request-catcher-webhook:5000/',
            false,
            null,
            null
        );
        $this->assertEquals(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'name' => 'Session Country',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionId = $session['body']['$id'];
        $this->assertNotEmpty($session['body']['countryName']);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $sessionId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);

        // The event carries the session's country name, as every other session response does
        $this->assertEventually(function () use ($userId, $sessionId, $session) {
            $delivery = $this->getLastRequest(function (array $request) use ($userId, $sessionId) {
                $this->assertStringContainsString(
                    "users.{$userId}.sessions.{$sessionId}.delete",
                    (string) ($request['headers']['X-Appwrite-Webhook-Events'] ?? '')
                );
            });

            $this->assertEquals($sessionId, $delivery['data']['$id']);
            $this->assertEquals($session['body']['countryName'], $delivery['data']['countryName']);
        }, 15000, 500);

        $this->deleteWebhook($webhookId);
    }

    public function testDeleteDeviceFiresSessionDeleteEvents(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;

        $webhook = $this->createWebhook(
            Id::unique(),
            'Device sign-out events',
            ['users.*.sessions.*.delete'],
            true,
            'http://request-catcher-webhook:5000/',
            false,
            null,
            null
        );
        $this->assertEquals(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        $password = 'password';
        $sessions = [];

        // A device holding two accounts, created through the client-side endpoints
        $device = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(201, $device['headers']['status-code']);
        $deviceCookie = $device['cookies'][$deviceKey];

        foreach (['one', 'two'] as $suffix) {
            $email = \uniqid() . 'device-' . $suffix . '@localhost.test';

            $user = $this->client->call(Client::METHOD_POST, '/users', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()), [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => $password,
                'name' => 'Device ' . $suffix,
            ]);
            $this->assertEquals(201, $user['headers']['status-code']);

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'cookie' => $deviceKey . '=' . $deviceCookie,
                'x-appwrite-project' => $projectId,
            ], [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertEquals(201, $session['headers']['status-code']);

            // Joining a session rotates the device secret, so carry the re-issued cookie on
            $deviceCookie = $session['cookies'][$deviceKey];

            $sessions[$session['body']['$id']] = $user['body']['$id'];
        }

        $this->assertCount(2, $sessions);

        // Signing out of the whole device fires a session delete event for every account, not just the active one
        $response = $this->client->call(Client::METHOD_DELETE, '/account/devices/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        foreach ($sessions as $sessionId => $userId) {
            $this->assertEventually(function () use ($userId, $sessionId) {
                $delivery = $this->getLastRequest(function (array $request) use ($userId, $sessionId) {
                    $this->assertStringContainsString(
                        "users.{$userId}.sessions.{$sessionId}.delete",
                        (string) ($request['headers']['X-Appwrite-Webhook-Events'] ?? '')
                    );
                });

                $this->assertNotEmpty($delivery);
                $this->assertEquals($sessionId, $delivery['data']['$id']);
                $this->assertEquals($userId, $delivery['data']['userId']);
            }, 15000, 500);
        }

        $this->deleteWebhook($webhookId);
    }
}
