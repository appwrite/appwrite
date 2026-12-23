<?php

namespace Tests\E2E\Services\Presences;

use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

trait PresencesBase
{
    private static array $presenceCache = [];
    private static array $presenceApiKeyCache = [];

    protected function getPresenceApiKey(): string
    {
        $projectId = $this->getProject()['$id'];

        if (!empty(self::$presenceApiKeyCache[$projectId])) {
            return self::$presenceApiKeyCache[$projectId];
        }

        self::$presenceApiKeyCache[$projectId] = $this->getNewKey([
            'presences.read',
            'presences.write',
        ]);

        return self::$presenceApiKeyCache[$projectId];
    }

    /**
     * Server-side helper: ensure presences requests use a presence-scoped API key.
     */
    protected function getPresenceServerHeaders(): array
    {
        $headers = $this->getHeaders();

        // Override the project API key added by `SideServer` with a presence-scoped key.
        $headers['x-appwrite-key'] = $this->getPresenceApiKey();

        return $headers;
    }

    /**
     * Presence requests go straight to Rust when the Rust endpoint is set.
     */
    private function callPresences(string $method, string $path, array $headers, array $params = []): array
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust === '') {
            return $this->client->call($method, $path, $headers, $params);
        }

        $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
        // A declined request must fail here instead of being served by the PHP fallback.
        $headers['x-appwrite-fallback'] = '1';
        $this->client->setEndpoint($rust);
        try {
            return $this->client->call($method, $path, $headers, $params);
        } finally {
            $this->client->setEndpoint($this->endpoint);
        }
    }

    protected function setupPresence(array $overrides = []): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (empty($overrides) && !empty(self::$presenceCache[$cacheKey])) {
            return self::$presenceCache[$cacheKey];
        }

        $payload = \array_merge([
            'userId' => $this->getUser()['$id'],
            'status' => 'online',
            'metadata' => [
                'device' => 'web',
                'setup' => true,
            ],
        ], $overrides);

        $response = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ],
            $payload
        );
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertArrayHasKey('userId', $response['body']);
        $this->assertArrayHasKey('status', $response['body']);
        $this->assertArrayHasKey('metadata', $response['body']);

        $this->assertEquals($payload['userId'], $response['body']['userId']);

        $canonicalPresence = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ],
            [
                'queries' => [
                    Query::equal('userId', [$payload['userId']])->toString(),
                ],
            ]
        );
        $this->assertEquals(200, $canonicalPresence['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $canonicalPresence['body']['total'] ?? 0);
        $this->assertNotEmpty($canonicalPresence['body']['presences'][0] ?? []);

        $presence = $canonicalPresence['body']['presences'][0];

        if (empty($overrides)) {
            self::$presenceCache[$cacheKey] = $presence;
        }

        return $presence;
    }

    protected function resolvePresenceForUser(string $userId, array $headers): array
    {
        $presence = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            $headers,
            [
                'queries' => [
                    Query::equal('userId', [$userId])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $presence['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $presence['body']['total'] ?? 0);
        $this->assertNotEmpty($presence['body']['presences'][0] ?? []);

        return $presence['body']['presences'][0];
    }

    public function testUpsertAndGetPresence(): void
    {
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $projectId = $this->getProject()['$id'];
            $originalUser = $this->getUser();
            // Realtime removes the presence of a closed connection's user in the background.
            $userId = $this->getUser(true)['$id'];
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders());
            self::$user[$projectId] = $originalUser;

            $presenceId = Id::unique();
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . $presenceId,
                $headers,
                [
                    'status' => 'online',
                    'metadata' => ['device' => 'web'],
                ]
            );

            $this->assertEquals(200, $upsert['headers']['status-code']);
            $this->assertNotEmpty($upsert['body']['$id']);
            $this->assertEquals($userId, $upsert['body']['userId']);

            $get = $this->callPresences(
                Client::METHOD_GET,
                '/presences/' . $upsert['body']['$id'],
                $headers
            );

            $this->assertEquals(200, $get['headers']['status-code'], "Sent {$presenceId}, stored {$upsert['body']['$id']}");
            $this->assertEquals($upsert['body']['$id'], $get['body']['$id']);
            $this->assertEquals($userId, $get['body']['userId']);
            $this->assertArrayHasKey('expiresAt', $get['body']);

            return;
        }

        $presence = $this->setupPresence();

        $get = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders())
        );

        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals($presence['$id'], $get['body']['$id']);
        $this->assertEquals($presence['userId'], $get['body']['userId']);
        $this->assertArrayHasKey('expiresAt', $get['body']);
    }

    public function testUpsertPresenceNestedMetadata(): void
    {
        $metadata = [
            'device' => 'web',
            'profile' => [
                'os' => 'linux',
                'versions' => ['stable' => 3, 'beta' => 4],
            ],
            'tags' => ['x', 'y'],
        ];

        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
        } else {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders());
        }

        $payload = ['status' => 'online', 'metadata' => $metadata];
        if ($this->getSide() === 'server') {
            $payload['userId'] = $this->getUser()['$id'];
        }

        $upsert = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            $headers,
            $payload
        );

        $this->assertEquals(200, $upsert['headers']['status-code']);
        $this->assertNotEmpty($upsert['body']['$id']);
        $this->assertEquals($metadata, $upsert['body']['metadata']);

        $get = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $upsert['body']['$id'],
            $headers
        );

        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals($metadata, $get['body']['metadata']);
    }

    public function testListPresences(): void
    {
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'online',
                    'metadata' => ['device' => 'web'],
                ]
            );

            $this->assertEquals(200, $upsert['headers']['status-code']);
            $this->assertNotEmpty($upsert['body']['$id']);
            $this->assertArrayHasKey('userId', $upsert['body']);

            $list = $this->callPresences(
                Client::METHOD_GET,
                '/presences',
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'queries' => [
                        Query::equal('userId', [$upsert['body']['userId']])->toString(),
                    ],
                ]
            );

            $this->assertEquals(200, $list['headers']['status-code']);
            $this->assertArrayHasKey('total', $list['body']);
            $this->assertArrayHasKey('presences', $list['body']);
            $this->assertIsArray($list['body']['presences']);
            $this->assertGreaterThanOrEqual(1, $list['body']['total']);

            // Client sessions must not be able to list presences belonging to a different user.
            $projectId = $this->getProject()['$id'];
            $originalUser = $this->getUser();
            $otherUser = $this->getUser(true);
            $otherUserId = $otherUser['$id'];

            // Important: don't let `getUser(true)` overwrite the cached user/session for the rest
            // of this test run.
            self::$user[$projectId] = $originalUser;

            if ($projectId === 'console') {
                // The console project has no API keys; seed via the other user's own session.
                $this->callPresences(
                    Client::METHOD_PUT,
                    '/presences/' . Id::unique(),
                    [
                        'content-type' => 'application/json',
                        'x-appwrite-project' => $projectId,
                        'cookie' => 'a_session_' . $projectId . '=' . $otherUser['session'],
                    ],
                    [
                        'status' => 'online',
                        'metadata' => ['device' => 'other-user'],
                    ]
                );
            } else {
                // Seed another presence for the other user (setup via API key, not the client session).
                $this->setupPresence([
                    'userId' => $otherUserId,
                    'status' => 'online',
                    'metadata' => ['device' => 'other-user'],
                ]);
            }

            $otherList = $this->callPresences(
                Client::METHOD_GET,
                '/presences',
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'queries' => [
                        Query::equal('userId', [$otherUserId])->toString(),
                    ],
                ]
            );

            $this->assertEquals(200, $otherList['headers']['status-code']);
            $this->assertArrayHasKey('total', $otherList['body']);
            $this->assertArrayHasKey('presences', $otherList['body']);
            $this->assertSame([], $otherList['body']['presences']);
            $this->assertEquals(0, $otherList['body']['total']);
            return;
        }

        $presence = $this->setupPresence();

        $list = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            [
                'queries' => [
                    Query::equal('userId', [$presence['userId']])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertArrayHasKey('total', $list['body']);
        $this->assertArrayHasKey('presences', $list['body']);
        $this->assertIsArray($list['body']['presences']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
    }

    public function testListCacheInvalidatedOnPermissionChange(): void
    {
        // The list cache (opt-in via ttl) keys only on roles and the exact query and returns rows
        // verbatim, so a presence whose read permission was narrowed keeps being served until the
        // cache is dropped. A permission change must purge it even without the client's purge flag.
        if ($this->getSide() !== 'server') {
            $this->markTestSkipped('Presence list cache invalidation is exercised on the server side.');
        }

        // A presence must reference a real user, so create two.
        $userOne = $this->createPresenceUser();
        $userTwo = $this->createPresenceUser();
        $presenceOne = $this->setupPresence(['userId' => $userOne, 'status' => 'online']);
        $query = [Query::equal('userId', [$userOne, $userTwo])->toString()];

        // Cache the list while only the first presence exists.
        $first = $this->listPresencesCached($query);
        $this->assertContains($presenceOne['$id'], \array_column($first['body']['presences'], '$id'));

        // A second presence created without touching permissions does not purge, so the cached
        // page is stale and still omits it — this anchors that the ttl cache is actually serving.
        $presenceTwo = $this->setupPresence(['userId' => $userTwo, 'status' => 'online']);
        $stale = $this->listPresencesCached($query);
        $this->assertNotContains($presenceTwo['$id'], \array_column($stale['body']['presences'], '$id'));

        // Changing the first presence's permissions must purge the list cache.
        $update = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presenceOne['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            ['permissions' => [Permission::read(Role::any())]]
        );
        $this->assertEquals(200, $update['headers']['status-code'], \json_encode($update['body']));

        // The cache is gone, so the fresh list now reflects the second presence too.
        $fresh = $this->listPresencesCached($query);
        $this->assertContains($presenceTwo['$id'], \array_column($fresh['body']['presences'], '$id'));
    }

    public function testListCacheInvalidatedOnUpsertPermissionChange(): void
    {
        // The upsert path (PUT) narrows permissions through the same State::setPermissions, so it
        // must drop the list cache too — not just the PATCH update path. The server key always sees
        // the row, so staleness is anchored on the cached status: an upsert that only changes status
        // keeps the same permissionsHash and must not purge, a permission change must.
        if ($this->getSide() !== 'server') {
            $this->markTestSkipped('Presence list cache invalidation is exercised on the server side.');
        }

        $userOne = $this->createPresenceUser();
        $presenceOne = $this->setupPresence(['userId' => $userOne, 'status' => 'online']);
        $query = [Query::equal('userId', [$userOne])->toString()];

        $cached = $this->listPresencesCached($query);
        $this->assertSame('online', $this->presenceStatusFor($cached, $presenceOne['$id']));

        // Re-upsert the same user with no explicit permissions: the server key re-applies the owner
        // default, so the permissionsHash is unchanged and the cache is not purged — the cached page
        // still reads 'online', anchoring that the ttl cache is serving.
        $this->upsertPresenceForUser($userOne, 'away', null);
        $stale = $this->listPresencesCached($query);
        $this->assertSame('online', $this->presenceStatusFor($stale, $presenceOne['$id']));

        // Upserting with a narrowed read role changes the permissionsHash, which must purge the
        // cache; the fresh list then reflects the latest status.
        $this->upsertPresenceForUser($userOne, 'busy', [Permission::read(Role::user($userOne))]);
        $fresh = $this->listPresencesCached($query);
        $this->assertSame('busy', $this->presenceStatusFor($fresh, $presenceOne['$id']));
    }

    /**
     * @param array<string>|null $permissions
     */
    private function upsertPresenceForUser(string $userId, string $status, ?array $permissions): void
    {
        $payload = [
            'userId' => $userId,
            'status' => $status,
        ];
        if ($permissions !== null) {
            $payload['permissions'] = $permissions;
        }

        $upsert = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            $payload
        );
        $this->assertSame(200, $upsert['headers']['status-code'], \json_encode($upsert['body']));
    }

    /**
     * @param array<string, mixed> $response
     */
    private function presenceStatusFor(array $response, string $presenceId): ?string
    {
        foreach ($response['body']['presences'] ?? [] as $presence) {
            if (($presence['$id'] ?? null) === $presenceId) {
                return $presence['status'] ?? null;
            }
        }

        return null;
    }

    private function createPresenceUser(): string
    {
        $user = $this->client->call(
            Client::METHOD_POST,
            '/users',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'email' => \uniqid() . '@example.com',
                'password' => 'password',
            ]
        );
        $this->assertSame(201, $user['headers']['status-code'], \json_encode($user['body']));

        return $user['body']['$id'];
    }

    /**
     * @param array<string> $query
     * @return array<string, mixed>
     */
    private function listPresencesCached(array $query): array
    {
        $response = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            [
                'queries' => $query,
                'ttl' => 3600,
            ]
        );
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        return $response;
    }

    public function testClientPresenceCustomPermissionsForOtherUser(): void
    {
        // Requires API key to create two concurrent presences for the same user with
        // different ACLs. Server-only — also skipped on console (which has no API keys).
        if ($this->getSide() !== 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $projectId = $this->getProject()['$id'];
        $user1 = $this->getUser(true);
        $user2 = $this->getUser(true);
        $headersUser2 = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $user2['session'],
        ];

        $permissionsForUser2 = [
            Permission::read(Role::user($user2['$id'])),
            Permission::update(Role::user($user2['$id'])),
            Permission::delete(Role::user($user2['$id'])),
            Permission::write(Role::user($user2['$id'])),
        ];

        $permissionsForUser1 = [
            Permission::read(Role::user($user1['$id'])),
            Permission::update(Role::user($user1['$id'])),
            Permission::delete(Role::user($user1['$id'])),
            Permission::write(Role::user($user1['$id'])),
        ];

        // Create a presence for user1 using a presence-scoped API key so we can set ACLs.
        $presenceAllow = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ]),
            [
                'userId' => $user1['$id'],
                'status' => 'online',
                'metadata' => ['case' => 'allow'],
                // Owner always retains full permissions; user2 additionally gets access.
                'permissions' => \array_merge($permissionsForUser1, $permissionsForUser2),
            ]
        );

        $this->assertEquals(200, $presenceAllow['headers']['status-code']);
        $presenceIdAllow = $presenceAllow['body']['$id'];

        // user2 can read
        $get = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $presenceIdAllow,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2)
        );
        $this->assertEquals(200, $get['headers']['status-code']);

        // user2 can update
        $patch = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presenceIdAllow,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2),
            [
                'status' => 'busy',
                'metadata' => ['case' => 'allow-update'],
            ]
        );
        $this->assertEquals(200, $patch['headers']['status-code']);
        $this->assertEquals('busy', $patch['body']['status']);

        // user2 can delete
        $delete = $this->callPresences(
            Client::METHOD_DELETE,
            '/presences/' . $presenceIdAllow,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2)
        );
        $this->assertEquals(204, $delete['headers']['status-code']);

        // Create another presence for user1 without granting any special permissions to user2.
        $presenceDeny = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ]),
            [
                'userId' => $user1['$id'],
                'status' => 'online',
                'metadata' => ['case' => 'deny'],
                // Only the owner has permissions; user2 should not be able to access this document.
                'permissions' => $permissionsForUser1,
            ]
        );

        $this->assertEquals(200, $presenceDeny['headers']['status-code']);
        $presenceIdDeny = $presenceDeny['body']['$id'];

        // user2 cannot read
        $getDeny = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $presenceIdDeny,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2)
        );
        // When read permission is missing, the document should be treated as not found.
        $this->assertEquals(404, $getDeny['headers']['status-code']);

        // user2 cannot update
        $patchDeny = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presenceIdDeny,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2),
            [
                'status' => 'busy',
            ]
        );
        $this->assertEquals(404, $patchDeny['headers']['status-code']);

        // user2 cannot delete
        $deleteDeny = $this->callPresences(
            Client::METHOD_DELETE,
            '/presences/' . $presenceIdDeny,
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2)
        );
        $this->assertEquals(404, $deleteDeny['headers']['status-code']);
    }

    public function testUpdatePresenceSparseFields(): void
    {
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'away',
                    'metadata' => ['source' => 'setup'],
                ]
            );

            $this->assertEquals(200, $upsert['headers']['status-code']);
            $presence = $this->resolvePresenceForUser(
                $upsert['body']['userId'],
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders())
            );
            $presenceId = $presence['$id'];

            $update = $this->callPresences(
                Client::METHOD_PATCH,
                '/presences/' . $presenceId,
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'busy',
                    'metadata' => ['source' => 'update'],
                ]
            );

            $this->assertEquals(200, $update['headers']['status-code']);
            $this->assertEquals('busy', $update['body']['status']);
            $this->assertEquals(['source' => 'update'], $update['body']['metadata']);

            return;
        }

        $presence = $this->setupPresence([
            'status' => 'away',
            'metadata' => ['source' => 'setup'],
        ]);

        $payload = [
            'status' => 'busy',
            'metadata' => ['source' => 'update'],
        ];

        if ($this->getSide() === 'server') {
            $payload['userId'] = $presence['userId'];
        }

        $update = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            $payload
        );

        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals('busy', $update['body']['status']);
        $this->assertEquals(['source' => 'update'], $update['body']['metadata']);
    }

    public function testUpdatePresenceNestedMetadata(): void
    {
        $metadata = [
            'device' => 'web',
            'profile' => [
                'os' => 'linux',
                'versions' => ['stable' => 3, 'beta' => 4],
            ],
            'tags' => ['x', 'y'],
        ];

        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());

            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                $headers,
                ['status' => 'online', 'metadata' => ['source' => 'setup']]
            );
            $this->assertEquals(200, $upsert['headers']['status-code']);
            $presenceId = $upsert['body']['$id'];
            $payload = ['metadata' => $metadata];
        } else {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders());

            $presence = $this->setupPresence(['metadata' => ['source' => 'setup']]);
            $presenceId = $presence['$id'];
            $payload = ['metadata' => $metadata, 'userId' => $presence['userId']];
        }

        $update = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presenceId,
            $headers,
            $payload
        );

        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals($metadata, $update['body']['metadata']);
    }

    public function testUpdatePresenceUserIdReassignsDefaultPermissions(): void
    {
        if ($this->getSide() !== 'server') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $projectId = $this->getProject()['$id'];
        $user1 = $this->getUser(true);
        $user2 = $this->getUser(true);

        $headersUser1 = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $user1['session'],
        ];

        $headersUser2 = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $user2['session'],
        ];

        $create = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser1),
            [
                'status' => 'online',
                'metadata' => ['owner' => 'user1'],
            ]
        );

        $this->assertEquals(200, $create['headers']['status-code']);
        $presence = $this->resolvePresenceForUser(
            $user1['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser1)
        );

        $reassign = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getPresenceServerHeaders()),
            [
                'userId' => $user2['$id'],
                'status' => 'busy',
            ]
        );

        $this->assertEquals(200, $reassign['headers']['status-code']);
        $this->assertSame($user2['$id'], $reassign['body']['userId']);

        $getOldOwner = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser1)
        );
        $this->assertEquals(404, $getOldOwner['headers']['status-code']);

        $getNewOwner = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2)
        );
        $this->assertEquals(200, $getNewOwner['headers']['status-code']);
        $this->assertSame($user2['$id'], $getNewOwner['body']['userId']);

        $patchOldOwner = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser1),
            [
                'status' => 'offline',
            ]
        );
        $this->assertEquals(404, $patchOldOwner['headers']['status-code']);

        $patchNewOwner = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $headersUser2),
            [
                'status' => 'away',
            ]
        );
        $this->assertEquals(200, $patchNewOwner['headers']['status-code']);
        $this->assertSame('away', $patchNewOwner['body']['status']);
    }

    public function testDeletePresence(): void
    {
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'temp-delete',
                    'metadata' => ['cleanup' => true],
                ]
            );

            $this->assertEquals(200, $upsert['headers']['status-code']);
            $presence = $this->resolvePresenceForUser(
                $upsert['body']['userId'],
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders())
            );
            $presenceId = $presence['$id'];

            $delete = $this->callPresences(
                Client::METHOD_DELETE,
                '/presences/' . $presenceId,
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders())
            );

            $this->assertEquals(204, $delete['headers']['status-code']);

            return;
        }

        $presence = $this->setupPresence([
            'status' => 'temp-delete',
            'metadata' => ['cleanup' => true],
        ]);

        $delete = $this->callPresences(
            Client::METHOD_DELETE,
            '/presences/' . $presence['$id'],
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders())
        );

        $this->assertEquals(204, $delete['headers']['status-code']);
    }

    public function testUpsertPresenceWithReadPermissions(): void
    {
        // A client sharing its presence with read roles alone must still heartbeat, update and delete it.
        if ($this->getSide() !== 'client') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $payload = [
            'status' => 'online',
            'permissions' => [Permission::read(Role::users())],
        ];

        $upsert = $this->callPresences(Client::METHOD_PUT, '/presences/' . ID::unique(), $headers, $payload);
        $this->assertEquals(200, $upsert['headers']['status-code']);
        $presenceId = $upsert['body']['$id'];

        $heartbeat = $this->callPresences(Client::METHOD_PUT, '/presences/' . $presenceId, $headers, $payload);
        $this->assertEquals(200, $heartbeat['headers']['status-code']);

        $update = $this->callPresences(Client::METHOD_PATCH, '/presences/' . $presenceId, $headers, [
            'status' => 'away',
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);

        $delete = $this->callPresences(Client::METHOD_DELETE, '/presences/' . $presenceId, $headers);
        $this->assertEquals(204, $delete['headers']['status-code']);
    }

    public function testUpdateUserStatusDeletesPresence(): void
    {
        // Blocking a user needs an API key with `users.write`, which only the server side has.
        if ($this->getSide() !== 'server') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => ID::unique(),
            'email' => ID::unique() . '@localhost.test',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $presence = $this->setupPresence(['userId' => $user['body']['$id']]);

        $block = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['body']['$id'] . '/status', $headers, [
            'status' => false,
        ]);
        $this->assertEquals(200, $block['headers']['status-code']);

        $read = $this->callPresences(Client::METHOD_GET, '/presences/' . $presence['$id'], \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getPresenceServerHeaders()));
        $this->assertEquals(404, $read['headers']['status-code']);
    }

    public function testDeleteUserDeletesPresence(): void
    {
        // Deleting a user needs an API key with `users.write`, which only the server side has.
        if ($this->getSide() !== 'server') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => ID::unique(),
            'email' => ID::unique() . '@localhost.test',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $presence = $this->setupPresence(['userId' => $user['body']['$id']]);

        $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['body']['$id'], $headers);
        $this->assertEquals(204, $delete['headers']['status-code']);

        $read = $this->callPresences(Client::METHOD_GET, '/presences/' . $presence['$id'], \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getPresenceServerHeaders()));
        $this->assertEquals(404, $read['headers']['status-code']);
    }

    public function testUpdatePresencePurgeListCache(): void
    {
        if ($this->getProject()['$id'] === 'console') {
            // The console project shares dbForPlatform's cache with every other request,
            // so parallel workers can wipe the list cache between calls and the hit/miss
            // assertions become flaky. Skip on console.
            $this->expectNotToPerformAssertions();
            return;
        }

        if ($this->getSide() === 'client') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'cache-update-setup',
                    'metadata' => ['cache' => 'update-setup'],
                ]
            );
            $this->assertEquals(200, $upsert['headers']['status-code']);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
            $presence = $this->resolvePresenceForUser($upsert['body']['userId'], $headers);
        } else {
            $presence = $this->setupPresence([
                'status' => 'cache-update-setup',
                'metadata' => ['cache' => 'update-setup'],
            ]);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders());
        }

        $listPayload = [
            'queries' => [
                Query::equal('userId', [$presence['userId']])->toString(),
            ],
            'ttl' => 60,
        ];

        $list1 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list1['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list1['headers']);

        $list2 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list2['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list2['headers']);
        $this->assertEquals('hit', $list2['headers']['x-appwrite-cache']);

        $updatePayload = [
            'status' => 'cache-update-applied',
            'purge' => true,
        ];

        if ($this->getSide() !== 'client') {
            $updatePayload['userId'] = $presence['userId'];
        }

        $update = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            $headers,
            $updatePayload
        );
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals('cache-update-applied', $update['body']['status']);

        $list3 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list3['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list3['headers']);
        $this->assertEquals('miss', $list3['headers']['x-appwrite-cache']);
    }

    public function testUpdatePresencePurgeOnlyListCache(): void
    {
        if ($this->getProject()['$id'] === 'console') {
            $this->expectNotToPerformAssertions();
            return;
        }

        if ($this->getSide() === 'client') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'cache-purge-only-setup',
                    'metadata' => ['cache' => 'purge-only-setup'],
                ]
            );
            $this->assertEquals(200, $upsert['headers']['status-code']);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
            $presence = $this->resolvePresenceForUser($upsert['body']['userId'], $headers);
        } else {
            $presence = $this->setupPresence([
                'status' => 'cache-purge-only-setup',
                'metadata' => ['cache' => 'purge-only-setup'],
            ]);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders());
        }

        $listPayload = [
            'queries' => [
                Query::equal('userId', [$presence['userId']])->toString(),
            ],
            'ttl' => 60,
        ];

        $list1 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list1['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list1['headers']);

        $list2 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list2['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list2['headers']);
        $this->assertEquals('hit', $list2['headers']['x-appwrite-cache']);

        $updatePayload = [
            'purge' => true,
        ];

        if ($this->getSide() !== 'client') {
            $updatePayload['userId'] = $presence['userId'];
        }

        $update = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presence['$id'],
            $headers,
            $updatePayload
        );
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals($presence['$id'], $update['body']['$id']);

        $list3 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list3['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list3['headers']);
        $this->assertEquals('miss', $list3['headers']['x-appwrite-cache']);
    }

    public function testDeletePresencePurgesListCache(): void
    {
        if ($this->getProject()['$id'] === 'console') {
            $this->expectNotToPerformAssertions();
            return;
        }

        if ($this->getSide() === 'client') {
            $upsert = $this->callPresences(
                Client::METHOD_PUT,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'cache-delete-setup',
                    'metadata' => ['cache' => 'delete-setup'],
                ]
            );
            $this->assertEquals(200, $upsert['headers']['status-code']);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
            $presence = $this->resolvePresenceForUser($upsert['body']['userId'], $headers);
        } else {
            $presence = $this->setupPresence([
                'status' => 'cache-delete-setup',
                'metadata' => ['cache' => 'delete-setup'],
            ]);
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders());
        }

        $listPayload = [
            'queries' => [
                Query::equal('userId', [$presence['userId']])->toString(),
            ],
            'ttl' => 60,
        ];

        $list1 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list1['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list1['headers']);

        $list2 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list2['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list2['headers']);
        $this->assertEquals('hit', $list2['headers']['x-appwrite-cache']);

        $delete = $this->callPresences(
            Client::METHOD_DELETE,
            '/presences/' . $presence['$id'],
            $headers
        );
        $this->assertEquals(204, $delete['headers']['status-code']);

        $list3 = $this->callPresences(Client::METHOD_GET, '/presences', $headers, $listPayload);
        $this->assertEquals(200, $list3['headers']['status-code']);
        $this->assertArrayHasKey('x-appwrite-cache', $list3['headers']);
        $this->assertEquals('miss', $list3['headers']['x-appwrite-cache']);
    }

    public function testUpdateNotFound(): void
    {
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $response = $this->callPresences(
                Client::METHOD_PATCH,
                '/presences/' . Id::unique(),
                \array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()),
                [
                    'status' => 'ghost',
                ]
            );

            $this->assertEquals(404, $response['headers']['status-code']);
            return;
        }

        $payload = [
            'status' => 'ghost',
        ];

        if ($this->getSide() === 'server') {
            $payload['userId'] = $this->getUser()['$id'];
        }

        $response = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            $payload
        );

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateWhilePresenceIsDeleted(): void
    {
        $projectId = $this->getProject()['$id'];
        $userId = $this->getUser()['$id'];

        if ($this->getSide() === 'server') {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getPresenceServerHeaders());
            $payload = ['userId' => $userId];
        } else {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders());
            $payload = [];
        }

        for ($attempt = 0; $attempt < 20; $attempt++) {
            $presence = $this->callPresences(Client::METHOD_PUT, '/presences/' . Id::unique(), $headers, $payload + [
                'status' => 'online',
            ]);
            $this->assertEquals(200, $presence['headers']['status-code']);
            $presenceId = $presence['body']['$id'];

            [$update, $delete] = $this->client->callConcurrently([
                [Client::METHOD_PATCH, '/presences/' . $presenceId, $headers, $payload + ['status' => 'away', 'purge' => true]],
                [Client::METHOD_DELETE, '/presences/' . $presenceId, $headers, []],
            ]);

            /**
             * Test for SUCCESS
             */
            $this->assertContains($update['headers']['status-code'], [200, 404], 'Update raced with delete: ' . \json_encode($update['body']));
            $this->assertContains($delete['headers']['status-code'], [204, 404], 'Delete raced with update: ' . \json_encode($delete['body']));

            $list = $this->callPresences(Client::METHOD_GET, '/presences', $headers, [
                'queries' => [Query::equal('userId', [$userId])->toString()],
            ]);
            $this->assertEquals(200, $list['headers']['status-code']);
            $this->assertNotContains($presenceId, \array_column($list['body']['presences'], '$id'));

            /**
             * Test for FAILURE
             */
            if ($update['headers']['status-code'] === 404) {
                $this->assertEquals('presence_not_found', $update['body']['type']);
            }
        }
    }

    public function testClientCannotPassUserId(): void
    {
        if ($this->getSide() === 'server') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $response = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'userId' => Id::unique(),
                'status' => 'online',
            ]
        );

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testServerRequiresUserId(): void
    {
        // Server-only behavior — also skipped on console (no API keys for the console project).
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $response = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getPresenceServerHeaders()),
            [
                'status' => 'online',
            ]
        );

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpsertSameUserMaintainsSinglePresence(): void
    {
        // Server-only behavior — also skipped on console (no API keys for the console project).
        if ($this->getSide() === 'client' || $this->getSide() === 'console') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $projectId = $this->getProject()['$id'];
        $userId = $this->getUser()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getPresenceServerHeaders());

        $firstUpsert = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            $headers,
            [
                'userId' => $userId,
                'status' => 'online',
                'metadata' => ['source' => 'first-upsert'],
            ]
        );
        $this->assertEquals(200, $firstUpsert['headers']['status-code']);

        $secondUpsert = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            $headers,
            [
                'userId' => $userId,
                'status' => 'away',
                'metadata' => ['source' => 'second-upsert'],
            ]
        );
        $this->assertEquals(200, $secondUpsert['headers']['status-code']);

        $this->assertEquals('away', $secondUpsert['body']['status']);
        $this->assertEquals(['source' => 'second-upsert'], $secondUpsert['body']['metadata']);

        $list = $this->callPresences(
            Client::METHOD_GET,
            '/presences',
            $headers,
            [
                'queries' => [
                    Query::equal('userId', [$userId])->toString(),
                ],
            ]
        );

        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertEquals(1, $list['body']['total']);
        $this->assertCount(1, $list['body']['presences']);
        $this->assertEquals($userId, $list['body']['presences'][0]['userId']);
        $this->assertEquals('away', $list['body']['presences'][0]['status']);
    }

    /**
     * Regression test for cross-user overwrite on the native-upsert path.
     *
     * Scenario:
     *   - User A has a presence row with $id = $sharedPresenceId.
     *   - User B (different userInternalId, no existing presence) issues an upsert that
     *     re-uses $sharedPresenceId.
     *
     * Without the ownership guard in State::upsertForUser, the second call would silently
     * UPDATE A's row (because upsertDocument matches on the primary key) leaving B's data
     * under A's $id. With the guard, the second call must fail with PRESENCE_ALREADY_EXISTS
     * and A's row must be untouched.
     */
    public function testCrossUserUpsertDoesNotOverwriteForeignPresence(): void
    {
        if ($this->getSide() !== 'client' && $this->getSide() !== 'console') {
            $this->expectNotToPerformAssertions();
            return;
        }

        $projectId = $this->getProject()['$id'];
        $originalUser = $this->getUser();

        $user1 = $this->getUser(true);
        $user2 = $this->getUser(true);

        // Preserve the cached session for the rest of the test run.
        self::$user[$projectId] = $originalUser;

        $headersUser1 = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $user1['session'],
        ];
        $headersUser2 = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $user2['session'],
        ];

        $sharedPresenceId = Id::unique();

        $victim = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . $sharedPresenceId,
            $headersUser1,
            [
                'status' => 'online',
                'metadata' => ['owner' => 'user1'],
            ]
        );
        $this->assertEquals(200, $victim['headers']['status-code']);
        $this->assertEquals($sharedPresenceId, $victim['body']['$id']);
        $this->assertEquals($user1['$id'], $victim['body']['userId']);

        $attack = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . $sharedPresenceId,
            $headersUser2,
            [
                'status' => 'online',
                'metadata' => ['owner' => 'user2'],
            ]
        );
        $this->assertNotEquals(
            200,
            $attack['headers']['status-code'],
            'Cross-user upsert must not succeed silently. Got body: ' . \json_encode($attack['body'] ?? [])
        );

        // Verify User1's row is intact. Read via a presence-scoped API key to bypass
        // any read-permission ambiguity and inspect the persisted state directly.
        // The console project has no API keys, so fall back to user1's own session —
        // if the bug ever resurfaces and user2 overwrote the row, user1 would lose
        // read permission and this GET would return 404, still surfacing the failure.
        $checkHeaders = $projectId === 'console'
            ? $headersUser1
            : [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ];
        $check = $this->callPresences(
            Client::METHOD_GET,
            '/presences/' . $sharedPresenceId,
            $checkHeaders
        );
        $this->assertEquals(200, $check['headers']['status-code']);
        $this->assertEquals($user1['$id'], $check['body']['userId']);
        $this->assertEquals(['owner' => 'user1'], $check['body']['metadata']);
    }
}
