<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Presences;

use Appwrite\Tests\Async\Exceptions\Critical;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Traits\Impersonation;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use WebSocket\Client as WebSocketClient;
use WebSocket\TimeoutException;

final class PresencesCustomClientTest extends Scope
{
    use Impersonation;
    use PresencesBase;
    use ProjectCustom;
    use SideClient;

    private const int HANDSHAKE_TIMEOUT_MS = 5000;

    private static array $presenceApiKeyCache = [];

    /** The project later tests share, kept while a test uses one of its own. */
    private ?array $shared = null;

    protected function tearDown(): void
    {
        // Realtime removes the presence of a closed connection's user in the background, so no later test may use that user.
        if ($this->shared !== null) {
            self::$project = $this->shared;
        }

        parent::tearDown();
    }

    private function bootstrapIsolatedProject(): array
    {
        $this->shared = self::$project;
        $project = $this->getProject(true);
        self::$project = $project;

        $user = $this->getUser(true);
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $project['$id'] . '=' . $user['session'],
        ];

        return [$project, $user, $headers];
    }

    private function getServerHeaders(array $project): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $this->getProjectPresenceApiKey($project),
        ];
    }

    private function getProjectPresenceApiKey(array $project): string
    {
        $projectId = $project['$id'];

        if (!empty(self::$presenceApiKeyCache[$projectId])) {
            return self::$presenceApiKeyCache[$projectId];
        }

        // Realtime tests validate HTTP reads of presences; those endpoints require `presences.read`.
        self::$presenceApiKeyCache[$projectId] = $this->getNewKey([
            'presences.read',
            'presences.write',
        ]);

        return self::$presenceApiKeyCache[$projectId];
    }

    private function connectRealtimeAndSubscribe(
        array $project,
        array $headers,
        array $channels = [],
        int $timeout = 1
    ): WebSocketClient {
        $queryString = \http_build_query([
            'project' => $project['$id'],
        ]);

        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => $timeout,
            ]
        );

        $this->receiveConnected($client, \max(self::HANDSHAKE_TIMEOUT_MS, $timeout * 1000));

        if (empty($channels)) {
            return $client;
        }

        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => [[
                'channels' => $channels,
            ]],
        ]));

        $subscribeResponse = \json_decode($client->receive(), true);
        $this->assertSame('response', $subscribeResponse['type'] ?? null);
        $this->assertSame('subscribe', $subscribeResponse['data']['to'] ?? null);
        $this->assertTrue($subscribeResponse['data']['success'] ?? false);
        $this->assertNotEmpty($subscribeResponse['data']['subscriptions'] ?? []);

        return $client;
    }

    private function receiveConnected(WebSocketClient $client, int $timeoutMs = self::HANDSHAKE_TIMEOUT_MS): void
    {
        $deadline = \microtime(true) + ($timeoutMs / 1000);

        while (\microtime(true) < $deadline) {
            try {
                $message = \json_decode($client->receive(), true);
            } catch (TimeoutException) {
                continue;
            }

            if (!\is_array($message)) {
                continue;
            }

            $this->assertSame(
                'connected',
                $message['type'] ?? null,
                'First realtime frame must be the handshake, got: ' . \json_encode($message)
            );
            return;
        }

        $this->fail('Timed out waiting for connected websocket handshake.');
    }

    private function receiveUntil(
        WebSocketClient $client,
        callable $match,
        int $timeoutMs = 800,
        int $pollMs = 50
    ): array {
        $deadline = \microtime(true) + ($timeoutMs / 1000);
        $lastMessage = [];

        while (\microtime(true) < $deadline) {
            try {
                $message = \json_decode($client->receive(), true);
            } catch (TimeoutException) {
                \usleep($pollMs * 1000);
                continue;
            }

            if (!\is_array($message)) {
                continue;
            }

            $lastMessage = $message;
            if ($match($message)) {
                return $message;
            }
        }

        $this->fail('Timed out waiting for expected websocket frame. Last frame: ' . \json_encode($lastMessage));
    }

    private function assertQuietFor(WebSocketClient $client, callable $forbidden, int $timeoutMs = 150): void
    {
        $deadline = \microtime(true) + ($timeoutMs / 1000);
        while (\microtime(true) < $deadline) {
            try {
                $message = \json_decode($client->receive(), true);
            } catch (TimeoutException) {
                continue;
            }

            if (!\is_array($message)) {
                continue;
            }

            if ($forbidden($message)) {
                $this->fail('Received forbidden websocket frame: ' . \json_encode($message));
            }
        }
    }

    private function assertPresenceRealtimeEvent(
        array $event,
        string $presenceId,
        string $action,
        string $status,
        array $metadata,
        string $expectedUserId
    ): void {
        $this->assertSame('event', $event['type'] ?? null);
        $this->assertContains('presences', $event['data']['channels'] ?? []);
        $this->assertContains('presences.' . $presenceId, $event['data']['channels'] ?? []);
        $this->assertContains('presences.' . $presenceId . '.' . $action, $event['data']['events'] ?? []);
        $this->assertSame($presenceId, $event['data']['payload']['$id'] ?? null);
        $this->assertSame($status, $event['data']['payload']['status'] ?? null);
        $this->assertSame($metadata, $event['data']['payload']['metadata'] ?? []);
        $this->assertSame($expectedUserId, $event['data']['payload']['userId'] ?? null);
    }

    private function receivePresenceEvent(
        WebSocketClient $client,
        string $presenceId,
        string $action,
        string $status,
        array $metadata,
        string $expectedUserId,
        int $timeoutMs = 10_000
    ): array {
        $event = $this->receiveUntil(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && ($message['data']['payload']['$id'] ?? null) === $presenceId
                && \in_array('presences.' . $presenceId . '.' . $action, $message['data']['events'] ?? [], true),
            $timeoutMs
        );

        $this->assertPresenceRealtimeEvent($event, $presenceId, $action, $status, $metadata, $expectedUserId);
        return $event;
    }

    private function collectPresenceOutcome(
        WebSocketClient $client,
        string $presenceId,
        string $expectedStatus,
        array $expectedMetadata,
        string $expectedUserId
    ): void {
        $response = null;
        $event = null;

        $this->receiveUntil($client, function (array $message) use (
            &$response,
            &$event,
            $presenceId,
            $expectedStatus,
            $expectedMetadata,
            $expectedUserId
        ): bool {
            $type = $message['type'] ?? null;
            if ($type === 'response' && ($message['data']['to'] ?? null) === 'presence') {
                if (($message['data']['presence']['$id'] ?? null) !== $presenceId) {
                    return false;
                }
                $this->assertSame($expectedStatus, $message['data']['presence']['status'] ?? null);
                $this->assertSame($expectedMetadata, $message['data']['presence']['metadata'] ?? null);
                $response = $message;
            }

            if ($type === 'event' && ($message['data']['payload']['$id'] ?? null) === $presenceId) {
                if (!\in_array('presences.' . $presenceId . '.upsert', $message['data']['events'] ?? [], true)) {
                    return false;
                }
                $this->assertPresenceRealtimeEvent($message, $presenceId, 'upsert', $expectedStatus, $expectedMetadata, $expectedUserId);
                $event = $message;
            }

            return $response !== null && $event !== null;
        }, 10_000);
    }

    private function receiveErrorMessage(WebSocketClient $client): array
    {
        $error = $this->receiveUntil(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'error',
            3000
        );
        $this->assertSame('error', $error['type'] ?? null);
        return $error;
    }

    private function sendPresenceMessage(
        WebSocketClient $client,
        string $presenceId,
        string $status,
        array $metadata,
        array $permissions
    ): void {
        $client->send(\json_encode([
            'type' => 'presence',
            'data' => [
                'presenceId' => $presenceId,
                'status' => $status,
                'metadata' => $metadata,
                'permissions' => $permissions,
            ],
        ]));
    }

    private function getPresencePermissions(string|Role $readRole): array
    {
        return [
            Permission::read($readRole),
            Permission::update(Role::any()),
            Permission::delete(Role::any()),
        ];
    }

    /**
     * @param array<string, string> $headers
     * @param array<string> $query
     * @return array<string, mixed>
     */
    private function listPresencesCachedWithHeaders(array $headers, array $query): array
    {
        $response = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            $headers,
            [
                'queries' => $query,
                'ttl' => 3600,
            ]
        );
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        return $response;
    }

    public function testRealtimePermissionChangeInvalidatesListCache(): void
    {
        // A realtime upsert narrows permissions through the same State::setPermissions as the REST
        // paths, so it must purge the list cache too. The server key always sees the row (API keys
        // bypass document permissions), so staleness is anchored on the cached status: a heartbeat
        // that only changes status must not purge, a permission change must.
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $metadata = ['case' => 'cache-invalidation'];
        $serverHeaders = $this->getServerHeaders($project);
        $query = [Query::equal('userId', [$user['$id']])->toString()];

        $publisher = $this->connectRealtimeAndSubscribe(
            $project,
            $headers,
            ['presences', 'presences.' . $presenceId],
            timeout: 2
        );

        try {
            $this->sendPresenceMessage($publisher, $presenceId, 'online', $metadata, $this->getPresencePermissions(Role::any()));
            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $user['$id']);

            $cached = $this->listPresencesCachedWithHeaders($serverHeaders, $query);
            $this->assertSame('online', $this->presenceStatusFor($cached, $presenceId));

            // Status-only heartbeat keeps the same permissions, so the hash is unchanged and the
            // cache is not purged: the cached page still reads 'online', proving it is serving.
            $this->sendPresenceMessage($publisher, $presenceId, 'away', $metadata, $this->getPresencePermissions(Role::any()));
            $this->collectPresenceOutcome($publisher, $presenceId, 'away', $metadata, $user['$id']);
            $stale = $this->listPresencesCachedWithHeaders($serverHeaders, $query);
            $this->assertSame('online', $this->presenceStatusFor($stale, $presenceId));

            // Narrowing the read role changes the permissionsHash, which must purge the cache; the
            // fresh list then reflects the latest status.
            $this->sendPresenceMessage($publisher, $presenceId, 'busy', $metadata, $this->getPresencePermissions(Role::user($user['$id'])));
            $this->collectPresenceOutcome($publisher, $presenceId, 'busy', $metadata, $user['$id']);
            $fresh = $this->listPresencesCachedWithHeaders($serverHeaders, $query);
            $this->assertSame('busy', $this->presenceStatusFor($fresh, $presenceId));
        } finally {
            $publisher->close();
        }
    }

    public function testPresenceUpsertSenderGetsResponseAndEvent(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $metadata = ['testRunId' => Id::unique(), 'case' => 'upsert-basic'];

        $publisher = $this->connectRealtimeAndSubscribe(
            $project,
            $headers,
            ['presences', 'presences.' . $presenceId],
            timeout: 2
        );

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                $metadata,
                $this->getPresencePermissions(Role::any())
            );

            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $user['$id']);

            $read = $this->callPresences(
                Client::METHOD_GET,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project)
            );

            $this->assertSame(200, $read['headers']['status-code']);
            $this->assertSame($presenceId, $read['body']['$id']);
            $this->assertSame($user['$id'], $read['body']['userId']);
            $this->assertSame('online', $read['body']['status']);
            $this->assertSame($metadata, $read['body']['metadata']);
        } finally {
            $publisher->close();
        }
    }

    public function testPresenceUpsertSameUserUpdatesSingleRecord(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $firstPresenceId = Id::unique();
        $secondPresenceId = Id::unique();
        $marker = Id::unique();

        $publisher = $this->connectRealtimeAndSubscribe(
            $project,
            $headers,
            ['presences', 'presences.' . $firstPresenceId, 'presences.' . $secondPresenceId],
            timeout: 2
        );

        try {
            $firstMetadata = ['testRunId' => $marker, 'step' => 'first'];
            $secondMetadata = ['testRunId' => $marker, 'step' => 'second'];

            $this->sendPresenceMessage(
                $publisher,
                $firstPresenceId,
                'away',
                $firstMetadata,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $firstPresenceId, 'away', $firstMetadata, $user['$id']);

            $this->sendPresenceMessage(
                $publisher,
                $secondPresenceId,
                'busy',
                $secondMetadata,
                $this->getPresencePermissions(Role::any())
            );
            // The server keeps one row per user keyed by userInternalId and anchors $id to the
            // first claim, so the second upsert's response/event come back under $firstPresenceId.
            $this->collectPresenceOutcome($publisher, $firstPresenceId, 'busy', $secondMetadata, $user['$id']);

            $list = $this->callPresences(
                Client::METHOD_GET,
                '/presences',
                $this->getServerHeaders($project),
                [
                    'queries' => [
                        Query::equal('userId', [$user['$id']])->toString(),
                    ],
                ]
            );

            $this->assertSame(200, $list['headers']['status-code']);
            $this->assertSame(1, $list['body']['total']);
            $this->assertSame($user['$id'], $list['body']['presences'][0]['userId']);
            $this->assertSame('busy', $list['body']['presences'][0]['status']);
            $this->assertSame($secondMetadata, $list['body']['presences'][0]['metadata']);
        } finally {
            $publisher->close();
        }
    }

    public function testPresenceValidationErrorsReturnErrorOnly(): void
    {
        [$project, , $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $client = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 2);

        try {
            $client->send(\json_encode([
                'type' => 'presence',
                'data' => [
                    'presenceId' => $presenceId,
                    'metadata' => [
                        'testRunId' => Id::unique(),
                    ],
                ],
            ]));
            $missingStatus = $this->receiveErrorMessage($client);
            $this->assertStringContainsString('Payload is not valid. Status is required', (string) ($missingStatus['data']['message'] ?? ''));
            $this->assertQuietFor(
                $client,
                fn (array $frame): bool => ($frame['type'] ?? null) === 'event'
                    && ($frame['data']['payload']['$id'] ?? null) === $presenceId
            );

            $client->send(\json_encode([
                'type' => 'presence',
                'data' => [
                    'presenceId' => $presenceId,
                    'status' => 'online',
                    'permissions' => 'invalid',
                ],
            ]));
            $invalidPermissions = $this->receiveErrorMessage($client);
            $this->assertStringContainsString('permissions: Permissions must be an array of strings', (string) ($invalidPermissions['data']['message'] ?? ''));
            $this->assertQuietFor(
                $client,
                fn (array $frame): bool => ($frame['type'] ?? null) === 'event'
                    && ($frame['data']['payload']['$id'] ?? null) === $presenceId
            );

            $client->send(\json_encode([
                'type' => 'presence',
                'data' => [
                    'presenceId' => 'invalid id!',
                    'status' => 'online',
                ],
            ]));
            $invalidId = $this->receiveErrorMessage($client);
            $this->assertStringContainsString('presenceId: ', (string) ($invalidId['data']['message'] ?? ''));

            $client->send(\json_encode([
                'type' => 'presence',
                'data' => [
                    'presenceId' => $presenceId,
                    'status' => 'online',
                    'metadata' => ['not', 'an', 'object'],
                ],
            ]));
            $invalidMetadata = $this->receiveErrorMessage($client);
            $this->assertStringContainsString('metadata: Value must be a valid JSON object', (string) ($invalidMetadata['data']['message'] ?? ''));
            $this->assertQuietFor(
                $client,
                fn (array $frame): bool => ($frame['type'] ?? null) === 'event'
                    && ($frame['data']['payload']['$id'] ?? null) === $presenceId
            );
        } finally {
            $client->close();
        }
    }

    public function testPresenceUnauthenticatedUserGetsAuthorizationError(): void
    {
        $project = $this->getProject(true);
        self::$project = $project;

        $presenceId = Id::unique();
        $client = $this->connectRealtimeAndSubscribe(
            $project,
            ['origin' => 'http://localhost'],
            ['presences', 'presences.' . $presenceId],
            timeout: 2
        );

        try {
            $client->send(\json_encode([
                'type' => 'presence',
                'data' => [
                    'presenceId' => $presenceId,
                    'status' => 'online',
                    'metadata' => ['testRunId' => Id::unique()],
                ],
            ]));

            $error = $this->receiveErrorMessage($client);
            $this->assertSame(401, $error['data']['code'] ?? null);
            $this->assertSame('User must be authorized', $error['data']['message'] ?? null);

            $this->assertQuietFor(
                $client,
                fn (array $frame): bool => ($frame['type'] ?? null) === 'event'
                    && ($frame['data']['payload']['$id'] ?? null) === $presenceId
            );
        } finally {
            $client->close();
        }
    }

    public function testChannelParsingChannelsAndEvents(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $listener = $this->connectRealtimeAndSubscribe(
            $project,
            $headers,
            ['presences', 'presences.' . $presenceId],
            timeout: 2
        );

        try {
            $createMetadata = ['testRunId' => Id::unique(), 'source' => 'channel-create'];
            $updateMetadata = ['testRunId' => $createMetadata['testRunId'], 'source' => 'channel-update'];

            $create = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project),
                [
                    'userId' => $user['$id'],
                    'status' => 'online',
                    'metadata' => $createMetadata,
                    'permissions' => $this->getPresencePermissions(Role::any()),
                ]
            );
            $this->assertSame(200, $create['headers']['status-code']);
            $this->receivePresenceEvent($listener, $presenceId, 'upsert', 'online', $createMetadata, $user['$id']);

            $update = $this->callPresences(
                Client::METHOD_PATCH,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project),
                [
                    'status' => 'away',
                    'metadata' => $updateMetadata,
                ]
            );
            $this->assertSame(200, $update['headers']['status-code']);
            $this->receivePresenceEvent($listener, $presenceId, 'update', 'away', $updateMetadata, $user['$id']);

            $delete = $this->callPresences(
                Client::METHOD_DELETE,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project)
            );
            $this->assertSame(204, $delete['headers']['status-code']);
            $this->receivePresenceEvent($listener, $presenceId, 'delete', 'away', $updateMetadata, $user['$id']);
        } finally {
            $listener->close();
        }
    }

    public function testPresencePermissionsReceiverRouting(): void
    {
        [$project, $user1, $user1Headers] = $this->bootstrapIsolatedProject();
        $user2 = $this->getUser(true);

        $user2Headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $project['$id'] . '=' . $user2['session'],
        ];

        $presenceIdAny = Id::unique();
        $presenceIdOwner = Id::unique();

        $channels = [
            'presences',
            'presences.' . $presenceIdAny,
            'presences.' . $presenceIdOwner,
        ];

        $publisher = $this->connectRealtimeAndSubscribe($project, $user1Headers, ['presences'], timeout: 1);
        $listener1 = $this->connectRealtimeAndSubscribe($project, $user1Headers, $channels, timeout: 1);
        $listener2 = $this->connectRealtimeAndSubscribe($project, $user2Headers, $channels, timeout: 1);

        try {
            $metadataAny = ['testRunId' => Id::unique(), 'visibility' => 'any'];
            $this->sendPresenceMessage(
                $publisher,
                $presenceIdAny,
                'online',
                $metadataAny,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $presenceIdAny, 'online', $metadataAny, $user1['$id']);
            $this->receivePresenceEvent($listener1, $presenceIdAny, 'upsert', 'online', $metadataAny, $user1['$id']);
            $this->receivePresenceEvent($listener2, $presenceIdAny, 'upsert', 'online', $metadataAny, $user1['$id']);

            $metadataOwner = ['testRunId' => Id::unique(), 'visibility' => 'owner'];
            $this->sendPresenceMessage(
                $publisher,
                $presenceIdOwner,
                'busy',
                $metadataOwner,
                $this->getPresencePermissions(Role::user($user1['$id']))
            );
            // Same user, so the server reuses the original record's $id ($presenceIdAny);
            // only permissions/status/metadata change — which is what permission routing should filter on.
            $this->collectPresenceOutcome($publisher, $presenceIdAny, 'busy', $metadataOwner, $user1['$id']);
            $this->receivePresenceEvent($listener1, $presenceIdAny, 'upsert', 'busy', $metadataOwner, $user1['$id']);
            $this->assertQuietFor(
                $listener2,
                fn (array $frame): bool => ($frame['type'] ?? null) === 'event'
                    && ($frame['data']['payload']['$id'] ?? null) === $presenceIdAny
                    && ($frame['data']['payload']['metadata']['visibility'] ?? null) === 'owner'
            );
        } finally {
            $publisher->close();
            $listener1->close();
            $listener2->close();
        }
    }

    public function testPresenceCloseEmitsDeleteEvent(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $metadata = ['testRunId' => Id::unique(), 'source' => 'close-delete'];

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);
        $listener = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                $metadata,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $user['$id']);
            $this->receivePresenceEvent($listener, $presenceId, 'upsert', 'online', $metadata, $user['$id']);

            $publisher->close();

            $this->receivePresenceEvent($listener, $presenceId, 'delete', 'online', $metadata, $user['$id'], timeoutMs: 3000);
        } finally {
            $listener->close();
        }
    }

    public function testPresenceCloseWithNumericIdEmitsDeleteEvent(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();

        // A purely numeric id is a valid presence $id (UID allows digits), but when stored as
        // an array key in the realtime worker's in-memory connection map it is coerced to an int
        // by PHP. onClose must still delete it — regression for the coerced-key $id cleanup query.
        $presenceId = (string) \random_int(10_000_000, 99_999_999);
        $metadata = ['testRunId' => Id::unique(), 'source' => 'close-delete-numeric'];

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);
        $listener = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                $metadata,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $user['$id']);
            $this->receivePresenceEvent($listener, $presenceId, 'upsert', 'online', $metadata, $user['$id']);

            $publisher->close();

            $this->receivePresenceEvent($listener, $presenceId, 'delete', 'online', $metadata, $user['$id'], timeoutMs: 3000);

            // The row must actually be gone, not just the event fired.
            $read = $this->callPresences(
                Client::METHOD_GET,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project)
            );
            $this->assertSame(404, $read['headers']['status-code']);
        } finally {
            // Publisher is closed mid-body to trigger onClose; guard against a double close
            // and still tear it down if an earlier assertion threw first.
            try {
                $publisher->close();
            } catch (\Throwable) {
                // Already closed.
            }
            $listener->close();
        }
    }

    public function testPresenceReauthToDifferentUserRemovesPreviousRow(): void
    {
        [$project, $userA, $headers] = $this->bootstrapIsolatedProject();
        $userB = $this->getUser(true);

        $presenceId = Id::unique();
        $metadata = ['testRunId' => Id::unique(), 'source' => 'reauth-switch'];
        $channels = ['presences', 'presences.' . $presenceId];

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, $channels, timeout: 1);
        $listener = $this->connectRealtimeAndSubscribe($project, $headers, $channels, timeout: 1);

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                $metadata,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $userA['$id']);
            $this->receivePresenceEvent($listener, $presenceId, 'upsert', 'online', $metadata, $userA['$id']);

            // Re-authenticate the connection as a different user: its hold on the previous user
            // must be released and that row deleted with an offline event.
            $publisher->send(\json_encode([
                'type' => 'authentication',
                'data' => ['session' => $userB['session']],
            ]));
            $auth = \json_decode($publisher->receive(), true);
            $this->assertEquals('authentication', $auth['data']['to']);
            $this->assertTrue($auth['data']['success']);
            $this->assertEquals($userB['$id'], $auth['data']['user']['$id']);

            $this->receivePresenceEvent($listener, $presenceId, 'delete', 'online', $metadata, $userA['$id'], timeoutMs: 5000);

            $read = $this->callPresences(
                Client::METHOD_GET,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project)
            );
            $this->assertSame(404, $read['headers']['status-code']);
        } finally {
            try {
                $publisher->close();
            } catch (\Throwable) {
                // Already closed.
            }
            $listener->close();
        }
    }

    public function testHttpDeleteThenCloseDoesNotDuplicateDeleteEvent(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();
        $metadata = ['testRunId' => Id::unique(), 'source' => 'http-delete-then-close'];

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);
        $listener = $this->connectRealtimeAndSubscribe($project, $headers, ['presences', 'presences.' . $presenceId], timeout: 1);

        try {
            // Publish a presence over WebSocket so the realtime worker tracks it in
            // its in-memory connection map under the publisher connection.
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                $metadata,
                $this->getPresencePermissions(Role::any())
            );
            $this->collectPresenceOutcome($publisher, $presenceId, 'online', $metadata, $user['$id']);
            $this->receivePresenceEvent($listener, $presenceId, 'upsert', 'online', $metadata, $user['$id']);

            // HTTP DELETE removes the row from the DB and emits the delete event via pubsub.
            // The realtime worker is expected to strip the presence from the publisher's
            // in-memory connection state when it processes the pubsub message.
            $delete = $this->callPresences(
                Client::METHOD_DELETE,
                '/presences/' . $presenceId,
                $this->getServerHeaders($project)
            );
            $this->assertSame(204, $delete['headers']['status-code']);

            // Synchronization point: wait for the listener to receive the legitimate
            // delete event before closing the publisher. Redis pubsub broadcasts to
            // every realtime worker simultaneously, so the listener's worker observing
            // the event implies the publisher's worker has also processed it (and run
            // the in-memory cleanup) by the time onClose fires.
            $deleteEvents = [];
            $deleteEvents[] = $this->receivePresenceEvent($listener, $presenceId, 'delete', 'online', $metadata, $user['$id']);

            $publisher->close();

            // Watch for any additional presences.{id}.delete frame. A second one would
            // be the regression: onClose re-firing the event for a presence already
            // removed via HTTP DELETE.
            $deadline = \microtime(true) + 2.0;

            $this->assertEventually(
                function () use ($listener, $presenceId, $deadline, &$deleteEvents): void {
                    try {
                        $raw = $listener->receive();
                        $frame = \json_decode($raw, true);
                        if (
                            \is_array($frame)
                            && ($frame['type'] ?? null) === 'event'
                            && ($frame['data']['payload']['$id'] ?? null) === $presenceId
                            && \in_array('presences.' . $presenceId . '.delete', $frame['data']['events'] ?? [], true)
                        ) {
                            $deleteEvents[] = $frame;
                            if (\count($deleteEvents) > 1) {
                                throw new Critical(
                                    'Duplicate presence delete event after HTTP DELETE + WebSocket close: '
                                    . \json_encode($frame)
                                );
                            }
                        }
                    } catch (TimeoutException) {
                        // No frame this poll; fall through to deadline check.
                    }

                    if (\microtime(true) < $deadline) {
                        // Throw a non-Critical exception so assertEventually retries.
                        throw new \RuntimeException('still watching for duplicate delete event');
                    }
                },
                timeoutMs: 3000,
                waitMs: 0
            );

            $this->assertCount(
                1,
                $deleteEvents,
                'Expected exactly one presences.' . $presenceId . '.delete event; got ' . \count($deleteEvents)
            );
            $this->assertPresenceRealtimeEvent($deleteEvents[0], $presenceId, 'delete', 'online', $metadata, $user['$id']);
        } finally {
            $listener->close();
        }
    }

    public function testPresenceSetOverRealtimeIsListedToItsOwner(): void
    {
        [$project, $user, $headers] = $this->bootstrapIsolatedProject();
        $presenceId = Id::unique();

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, timeout: 2);

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'online',
                ['testRunId' => Id::unique(), 'case' => 'owner-list'],
                $this->getPresencePermissions(Role::user($user['$id']))
            );
            $this->receivePresenceResponse($publisher, $presenceId, 'online');

            $this->assertSame(
                [$presenceId],
                $this->listPresenceIds($project, $user, $user['$id']),
                'The owner of a presence set over realtime must find it when listing presences with their session'
            );
        } finally {
            $publisher->close();
        }
    }

    public function testPresenceMadePrivateOverRealtimeIsNoLongerListedToOtherUsers(): void
    {
        [$project, $owner, $headers] = $this->bootstrapIsolatedProject();
        $other = $this->getUser(true);
        $presenceId = Id::unique();

        $create = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . $presenceId,
            $this->getServerHeaders($project),
            [
                'userId' => $owner['$id'],
                'status' => 'online',
                'permissions' => $this->getPresencePermissions(Role::any()),
            ]
        );
        $this->assertSame(200, $create['headers']['status-code']);
        $this->assertSame([$presenceId], $this->listPresenceIds($project, $other, $owner['$id']));

        $publisher = $this->connectRealtimeAndSubscribe($project, $headers, timeout: 2);

        try {
            $this->sendPresenceMessage(
                $publisher,
                $presenceId,
                'busy',
                ['testRunId' => Id::unique(), 'case' => 'made-private'],
                $this->getPresencePermissions(Role::user($owner['$id']))
            );
            $this->receivePresenceResponse($publisher, $presenceId, 'busy');

            $this->assertSame(
                [],
                $this->listPresenceIds($project, $other, $owner['$id']),
                'A presence its owner made private over realtime must no longer be listed to other users'
            );
        } finally {
            $publisher->close();
        }
    }

    private function receivePresenceResponse(WebSocketClient $client, string $presenceId, string $status): void
    {
        $this->receiveUntil(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'response'
                && ($message['data']['to'] ?? null) === 'presence'
                && ($message['data']['presence']['$id'] ?? null) === $presenceId
                && ($message['data']['presence']['status'] ?? null) === $status,
            10_000
        );
    }

    public function testImpersonatedPresenceBelongsToTheImpersonatedUser(): void
    {
        $this->bootstrapIsolatedProject();
        ['headers' => $headers, 'userId' => $userId] = $this->impersonate();

        $presence = $this->callPresences(Client::METHOD_PUT, '/presences/' . Id::unique(), $headers, ['status' => 'online']);
        $this->assertSame(200, $presence['headers']['status-code']);
        $this->assertSame($userId, $presence['body']['userId']);
        $this->assertContains(Permission::update(Role::user($userId)), $presence['body']['$permissions']);

        $updated = $this->callPresences(Client::METHOD_PATCH, '/presences/' . $presence['body']['$id'], $headers, [
            'status' => 'away',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('away', $updated['body']['status']);
        $this->assertEqualsCanonicalizing(
            [Permission::read(Role::any()), Permission::update(Role::user($userId)), Permission::delete(Role::user($userId))],
            $updated['body']['$permissions']
        );
    }

    /**
     * @return list<string>
     */
    private function listPresenceIds(array $project, array $user, string $ownerId): array
    {
        $list = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            [
                'content-type' => 'application/json',
                'origin' => 'http://localhost',
                'x-appwrite-project' => $project['$id'],
                'cookie' => 'a_session_' . $project['$id'] . '=' . $user['session'],
            ],
            [
                'queries' => [
                    Query::equal('userId', [$ownerId])->toString(),
                ],
            ]
        );

        $this->assertSame(200, $list['headers']['status-code']);

        return \array_column($list['body']['presences'], '$id');
    }
}
