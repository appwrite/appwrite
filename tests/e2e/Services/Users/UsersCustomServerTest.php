<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Users;

use Ahc\Jwt\JWT;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\System\System;

final class UsersCustomServerTest extends Scope
{
    use UsersBase;
    use ProjectCustom;
    use SideServer;

    public function testUserJWTIsBoundToItsProject(): void
    {
        $victimProject = $this->getProject();
        $attackerProject = $this->getProject(true);

        $victimId = Id::unique();
        $victim = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $victimProject['$id'],
            'x-appwrite-key' => $victimProject['apiKey'],
        ], [
            'userId' => $victimId,
            'email' => 'victim-' . $victimId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $victim['headers']['status-code']);

        // The attacker's own project holds users with the victim's ID and the console root's ID.
        $jwts = [];
        foreach ([$victimId, $this->getRoot()['$id']] as $userId) {
            $user = $this->client->call(Client::METHOD_POST, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $attackerProject['$id'],
                'x-appwrite-key' => $attackerProject['apiKey'],
            ], [
                'userId' => $userId,
                'email' => 'attacker-' . Id::unique() . '@appwrite.io',
                'password' => 'password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            // No sessions, so the JWT carries no session to check.
            $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $attackerProject['$id'],
                'x-appwrite-key' => $attackerProject['apiKey'],
            ]);
            $this->assertSame(201, $jwt['headers']['status-code']);
            $jwts[$userId] = $jwt['body']['jwt'];
        }

        $account = fn (string $projectId, string $jwt) => $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-jwt' => $jwt,
        ]);

        // Still good where it was minted.
        $own = $account($attackerProject['$id'], $jwts[$victimId]);
        $this->assertSame(200, $own['headers']['status-code']);
        $this->assertSame($victimId, $own['body']['$id']);

        $crossProject = $account($victimProject['$id'], $jwts[$victimId]);
        $this->assertSame(401, $crossProject['headers']['status-code']);
        $this->assertArrayNotHasKey('email', $crossProject['body']);

        $console = $account('console', $jwts[$this->getRoot()['$id']]);
        $this->assertSame(401, $console['headers']['status-code']);
        $this->assertArrayNotHasKey('email', $console['body']);
    }

    /**
     * JWTs minted before the projectId claim existed are still in flight at deploy. They are
     * accepted only when they name a session, and only while that session lives in the project.
     */
    public function testLegacyJWTWithoutProjectClaimIsBoundBySession(): void
    {
        $project = $this->getProject();
        $otherProject = $this->getProject(true);
        $userId = Id::unique();

        foreach ([$project, $otherProject] as $p) {
            $user = $this->client->call(Client::METHOD_POST, '/users', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $p['$id'],
                'x-appwrite-key' => $p['apiKey'],
            ], [
                'userId' => $userId,
                'email' => 'legacy-' . Id::unique() . '@appwrite.io',
                'password' => 'password',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);
        }

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $sessionId = $session['body']['$id'];

        // The payload shape every minter produced before this change.
        $encoder = new JWT(System::getEnv('_APP_OPENSSL_KEY_V1'), 'HS256', 900, 0);
        $withSession = $encoder->encode(['userId' => $userId, 'sessionId' => $sessionId]);
        $withoutSession = $encoder->encode(['userId' => $userId, 'sessionId' => '']);

        $account = fn (string $projectId, string $jwt) => $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-jwt' => $jwt,
        ]);

        $own = $account($project['$id'], $withSession);
        $this->assertSame(200, $own['headers']['status-code']);
        $this->assertSame($userId, $own['body']['$id']);

        // The other project's user has the same ID but not the session.
        $this->assertSame(401, $account($otherProject['$id'], $withSession)['headers']['status-code']);

        // Without a session nothing ties it to a project.
        $this->assertSame(401, $account($project['$id'], $withoutSession)['headers']['status-code']);
        $this->assertSame(401, $account($otherProject['$id'], $withoutSession)['headers']['status-code']);

        $deleted = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $sessionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ]);
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertSame(401, $account($project['$id'], $withSession)['headers']['status-code']);
    }

    /**
     * In admin mode the caller holds a console session, so a JWT created there belongs to the
     * console and authenticates admin-mode requests for any project the console user manages.
     */
    public function testAdminModeJWTIsBoundToConsole(): void
    {
        $project = $this->getProject();
        $admin = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-mode' => 'admin',
        ];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge($admin, [
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));
        $this->assertSame(201, $jwt['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge($admin, [
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]));
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($this->getRoot()['$id'], $account['body']['$id']);

        // Outside admin mode the same token would resolve the console user's ID in the project's own users.
        $client = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]);
        $this->assertSame(401, $client['headers']['status-code']);
    }

    /**
     * As on the account JWT route, a JWT cannot mint a user's JWT, so it cannot
     * outlive itself through the next one.
     */
    public function testCreateUserJWTRefusesJWTCallers(): void
    {
        $project = $this->getProject();
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'jwt-caller-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $admin = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-mode' => 'admin',
        ];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', array_merge($admin, [
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));
        $this->assertSame(201, $jwt['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $minted = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/jwts', array_merge($admin, [
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));
        $this->assertSame(201, $minted['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $refused = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/jwts', array_merge($admin, [
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]));
        $this->assertSame(403, $refused['headers']['status-code']);
        $this->assertSame('user_jwt_creation_denied', $refused['body']['type']);
        $this->assertArrayNotHasKey('jwt', $refused['body']);
    }

    /**
     * A browser Origin that is not one of the project's platforms is refused
     * with general_unknown_origin, unless a valid API key authenticates the
     * request (general.php's CSRF check, Rust's security hook). Users on Rust
     * runs this suite against both, so they must agree on each case.
     */
    public function testCreateUserJWTFromAnUnregisteredOrigin(): void
    {
        $project = $this->getProject();
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'jwt-origin-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $path = '/users/' . $user['body']['$id'] . '/jwts';
        $unregistered = [
            'origin' => 'https://unregistered.example',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ];

        /**
         * Test for SUCCESS
         */
        // A key skips the origin check.
        $minted = $this->client->call(Client::METHOD_POST, $path, array_merge($unregistered, [
            'x-appwrite-key' => $project['apiKey'],
        ]));
        $this->assertSame(201, $minted['headers']['status-code']);
        $this->assertNotEmpty($minted['body']['jwt']);

        /**
         * Test for FAILURE
         */
        // No credentials: the origin is refused before the missing scope.
        $guest = $this->client->call(Client::METHOD_POST, $path, $unregistered);
        $this->assertSame(403, $guest['headers']['status-code']);
        $this->assertSame('general_unknown_origin', $guest['body']['type']);
        $this->assertArrayNotHasKey('jwt', $guest['body']);

        // A console session in admin mode is not a key, so its origin is checked too.
        $admin = $this->client->call(Client::METHOD_POST, $path, array_merge($unregistered, [
            'x-appwrite-mode' => 'admin',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]));
        $this->assertSame(403, $admin['headers']['status-code']);
        $this->assertSame('general_unknown_origin', $admin['body']['type']);
        $this->assertArrayNotHasKey('jwt', $admin['body']);
    }

    /**
     * Minting credentials for an existing user takes users.write; a key scoped
     * to sessions.write cannot reach those routes.
     */
    public function testCreateTokenWithSessionsKey(): void
    {
        $projectId = $this->getProject()['$id'];
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'sessions-key-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $sessionsHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['sessions.write']),
        ];
        $usersHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['users.write']),
        ];

        /**
         * Test for SUCCESS
         */
        $token = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/tokens', $usersHeaders);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertNotEmpty($token['body']['secret']);

        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $usersHeaders);
        $this->assertSame(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        /**
         * Test for FAILURE
         */
        $requests = [
            [Client::METHOD_POST, '/users/' . $userId . '/tokens', []],
            [Client::METHOD_POST, '/users/' . $userId . '/jwts', []],
            [Client::METHOD_PATCH, '/users/' . $userId . '/password', ['password' => 'new-password']],
            [Client::METHOD_PATCH, '/users/' . $userId . '/email', ['email' => 'changed-' . Id::unique() . '@appwrite.io']],
            [Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', []],
            [Client::METHOD_GET, '/account', []],
            [Client::METHOD_POST, '/account/jwts', []],
            [Client::METHOD_GET, '/account/sessions', []],
        ];

        foreach ($requests as [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $sessionsHeaders, $params);
            $this->assertSame(401, $response['headers']['status-code'], "{$method} {$path} should need more than sessions.write");
            $this->assertArrayNotHasKey('secret', $response['body']);
            $this->assertArrayNotHasKey('jwt', $response['body']);
        }

        $recoveryCodes = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/recovery-codes', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['users.read']),
        ]);
        $this->assertSame(401, $recoveryCodes['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/users/' . $userId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['body']['email'], $account['body']['email']);
    }

    /**
     * Listing sessions does not hand back a secret that signs in as the user.
     */
    public function testListSessionsWithoutSecret(): void
    {
        $projectId = $this->getProject()['$id'];
        $user = $this->client->call(Client::METHOD_POST, '/users', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'userId' => Id::unique(),
            'email' => 'list-sessions-' . Id::unique() . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertSame(201, $session['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ]);
        $this->assertSame(200, $account['headers']['status-code']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['sessions.read']),
        ]);
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertSame(1, $sessions['body']['total']);
        $this->assertSame($session['body']['$id'], $sessions['body']['sessions'][0]['$id']);

        /**
         * Test for FAILURE
         */
        $listed = $sessions['body']['sessions'][0]['secret'] ?? '';
        $this->assertNotSame($session['body']['secret'], $listed);

        $replays = [
            $listed,
            \base64_encode(\json_encode(['id' => $userId, 'secret' => $listed])),
        ];
        foreach ($replays as $replay) {
            $account = $this->client->call(Client::METHOD_GET, '/account', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-session' => $replay,
            ]);
            $this->assertSame(401, $account['headers']['status-code']);
        }
    }

    private Client $php;

    private Client $rust;

    private array $headers;

    private function setUpSerializerRust(): void
    {
        $endpoint = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($endpoint === '') {
            $this->markTestSkipped('Requires the Rust API');
        }

        $this->php = (new Client())->setEndpoint('http://appwrite/v1');
        $this->rust = (new Client())->setEndpoint($endpoint);
        $this->headers = [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    private function compare(array $headers, string $route, array $params = []): mixed
    {
        // Compare before decoding so key order, number spelling and escaping stay observable.
        $reference = $this->php->call(Client::METHOD_GET, $route, $headers, $params, decode: false, followRedirects: false);
        $actual = $this->rust->call(Client::METHOD_GET, $route, $headers + ['x-appwrite-fallback' => '1'], $params, decode: false, followRedirects: false);
        $this->assertSame(200, $reference['headers']['status-code'], $route);
        $this->assertSame(200, $actual['headers']['status-code'], $route);
        $this->assertSame(0, \strcmp($reference['body'], $actual['body']), "Response bytes differ for $route");

        return \json_decode($reference['body'], flags: JSON_THROW_ON_ERROR);
    }

    public static function models(): \Generator
    {
        yield 'team' => ['teams', 'teamId', Client::METHOD_PUT];
        yield 'user' => ['users', 'userId', Client::METHOD_PATCH];
    }

    #[DataProvider('models')]
    #[Group('rustReads')]
    public function testModelBytes(string $collection, string $key, string $update): void
    {
        $this->setUpSerializerRust();

        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $path = "/$collection/$id";
        $create = $this->php->call(Client::METHOD_POST, "/$collection", $headers, [$key => $id, 'name' => 'Café / "test"']);
        $this->assertSame(201, $create['headers']['status-code']);

        $empty = $this->compare($headers, "$path/prefs");
        $this->assertTrue($empty instanceof \stdClass && (array) $empty === []);
        $prefs = ['z' => 7, 'a' => 1.25, 'missing' => null, 'items' => [], 'text' => "Café / \"test\"\\\n"];
        $write = $this->php->call($update, "$path/prefs", $headers, ['prefs' => $prefs]);
        $this->assertSame(200, $write['headers']['status-code']);
        $stored = $this->compare($headers, "$path/prefs");
        foreach ($prefs as $name => $value) {
            $this->assertTrue(\property_exists($stored, $name) && $stored->{$name} === $value, "Fixture changed at $name");
        }
        $this->assertSame($id, $this->compare($headers, $path)->{'$id'});
        $list = $this->compare($headers, "/$collection", ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->{$collection}, '$id'));
    }

    #[Group('rustReads')]
    public function testAccountBytes(): void
    {
        $this->setUpSerializerRust();

        $user = $this->getUser(true);
        $project = $this->headers['x-appwrite-project'];
        $headers = $this->headers + ['cookie' => "a_session_$project=" . $user['session']];

        $this->assertSame($user['$id'], $this->compare($headers, '/account')->{'$id'});
        $this->assertInstanceOf(\stdClass::class, $this->compare($headers, '/account/prefs'));
        $current = $this->compare($headers, '/account/sessions/current');
        $this->assertSame($user['sessionId'], $current->{'$id'});
        $sessions = $this->compare($headers, '/account/sessions');
        $this->assertSame([$user['sessionId']], \array_column($sessions->sessions, '$id'));
    }

    #[Group('rustReads')]
    public function testMembershipBytes(): void
    {
        $this->setUpSerializerRust();

        $headers = $this->headers + $this->getHeaders();
        $teamId = Id::unique();
        $team = $this->php->call(Client::METHOD_POST, '/teams', $headers, [
            'teamId' => $teamId,
            'name' => 'Member fixtures',
        ]);
        $this->assertSame(201, $team['headers']['status-code']);
        $path = "/teams/$teamId/memberships";
        $member = $this->php->call(Client::METHOD_POST, $path, $headers, [
            'email' => Id::unique() . '@localhost.test',
            'roles' => ['admin', 'editor'],
        ]);
        $this->assertSame(201, $member['headers']['status-code']);
        $id = $member['body']['$id'];
        $userId = $member['body']['userId'];
        $this->assertSame($id, $this->compare($headers, "$path/$id")->{'$id'});
        foreach ([$path, "/users/$userId/memberships"] as $route) {
            $list = $this->compare($headers, $route);
            $this->assertSame([$id], \array_column($list->memberships, '$id'));
        }
    }

    #[Group('rustReads')]
    public function testTopicBytes(): void
    {
        $this->setUpSerializerRust();

        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $create = $this->php->call(Client::METHOD_POST, '/messaging/topics', $headers, [
            'topicId' => $id,
            'name' => 'Café / "test"',
        ]);
        $this->assertSame(201, $create['headers']['status-code']);
        $this->assertSame($id, $this->compare($headers, "/messaging/topics/$id")->{'$id'});
        $list = $this->compare($headers, '/messaging/topics', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->topics, '$id'));
        $subscribers = $this->compare($headers, "/messaging/topics/$id/subscribers");
        $this->assertSame([], $subscribers->subscribers);

        [$userId, $targetId] = $this->emailTarget($headers);
        $this->assertSame($targetId, $this->compare($headers, "/users/$userId/targets/$targetId")->{'$id'});
        $targets = $this->compare($headers, "/users/$userId/targets");
        $this->assertSame([$targetId], \array_column($targets->targets, '$id'));

        $subscriberId = Id::unique();
        $path = "/messaging/topics/$id/subscribers";
        $subscriber = $this->php->call(Client::METHOD_POST, $path, $headers, [
            'subscriberId' => $subscriberId,
            'targetId' => $targetId,
        ]);
        $this->assertSame(201, $subscriber['headers']['status-code']);
        $this->assertSame($subscriberId, $this->compare($headers, "$path/$subscriberId")->{'$id'});
        $populated = $this->compare($headers, $path);
        $this->assertSame([$subscriberId], \array_column($populated->subscribers, '$id'));
    }

    #[Group('rustReads')]
    public function testDraftBytes(): void
    {
        $this->setUpSerializerRust();

        $headers = $this->headers + $this->getHeaders();
        [, $targetId] = $this->emailTarget($headers);
        $id = Id::unique();
        $draft = $this->php->call(Client::METHOD_POST, '/messaging/messages/email', $headers, [
            'messageId' => $id,
            'targets' => [$targetId],
            'subject' => 'Draft "example"',
            'content' => "Café / draft\n",
            'draft' => true,
        ]);
        $this->assertSame(201, $draft['headers']['status-code']);
        $this->assertSame('draft', $this->compare($headers, "/messaging/messages/$id")->status);
        $list = $this->compare($headers, '/messaging/messages', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->messages, '$id'));
        $targets = $this->compare($headers, "/messaging/messages/$id/targets");
        $this->assertSame([$targetId], \array_column($targets->targets, '$id'));
    }

    #[Group('rustReads')]
    public function testProviderBytes(): void
    {
        $this->setUpSerializerRust();

        $headers = $this->headers + $this->getHeaders();
        $id = Id::unique();
        $provider = $this->php->call(Client::METHOD_POST, '/messaging/providers/smtp', $headers, [
            'providerId' => $id,
            'name' => 'Disabled fixture',
            'host' => 'smtp.example.invalid',
            'port' => 587,
            'fromEmail' => 'sender@example.com',
            'enabled' => false,
        ]);
        $this->assertSame(201, $provider['headers']['status-code']);
        $this->assertFalse($this->compare($headers, "/messaging/providers/$id")->enabled);
        $list = $this->compare($headers, '/messaging/providers', ['queries' => [Query::equal('$id', [$id])->toString()]]);
        $this->assertSame([$id], \array_column($list->providers, '$id'));
    }

    /** @return array{string, string} */
    private function emailTarget(array $headers): array
    {
        $userId = Id::unique();
        $user = $this->php->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => $userId,
            'email' => $userId . '@localhost.test',
            'name' => 'Topic subscriber',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $targetId = $user['body']['targets'][0]['$id'];

        return [$userId, $targetId];
    }
}
