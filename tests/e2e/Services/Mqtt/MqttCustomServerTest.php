<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Mqtt;

use Appwrite\Messaging\Status as MessageStatus;
use PHPUnit\Framework\Attributes\Group;
use Swoole\Coroutine\Http\Client as WebSocketClient;
use Swoole\WebSocket\Frame;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Support\Mqtt\MqttSubscriber;
use Utopia\Database\Id;
use Utopia\Mqtt\Packet;
use Utopia\Mqtt\Packet\Connack;
use Utopia\Mqtt\Packet\Disconnect;
use Utopia\Mqtt\Packet\Specs\V5;
use Utopia\Mqtt\Properties;
use Utopia\Mqtt\Property;
use Utopia\System\System;

use function Swoole\Coroutine\run;

/**
 * End-to-end tests for the MQTT push broker (src/Appwrite/Mqtt). Publishing is a server
 * privilege driven entirely through the Messaging HTTP campaign path (there is no
 * outside MQTT publish); the subscriber side is a self-contained MqttSubscriber over
 * TCP. Exercises enhanced-auth CONNECT against the project/user graph, campaign
 * fan-out to a live subscriber, and offline QoS 1 session replay from the ledger.
 *
 * Blocked/unauthenticated accounts are refused at CONNECT (CONNACK reason 0x87), and an open
 * connection of an account that is blocked or deleted is ended (DISCONNECT reason 0x87).
 *
 * Grouped `mqtt` because it needs the broker container (appwrite-mqtt:1883): the
 * standard e2e stacks exclude this group, and a dedicated lane that runs the broker
 * selects it with --group mqtt.
 */
#[Group('mqtt')]
final class MqttCustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    private const BROKER_HOST = 'appwrite-mqtt';
    private const BROKER_PORT = 1883;
    private const BROKER_WS_PORT = 8083;
    private const REPLAY_DEPTH = 5; // must match _APP_MQTT_REPLAY_DEPTH on appwrite-mqtt

    /** Well under the 90s keep-alive reap of a 60s keep-alive, so only a revoke can end the connection in time. */
    private const REVOKE_TIMEOUT = 15.0;

    /**
     * Create a user and mint a session-less JWT for it. The broker's JWT path skips
     * the session check when the payload carries no sessionId, so the user resolves
     * as long as it exists in the project.
     *
     * @param  array<string, mixed>|null  $project defaults to the shared test project
     * @return array{userId: string, jwt: string}
     */
    private function createUser(?array $project = null): array
    {
        $project ??= $this->getProject();
        $userId = Id::unique();
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $userId,
            'email' => 'mqtt-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server, []);
        $this->assertEquals(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        return ['userId' => $userId, 'jwt' => $jwt['body']['jwt']];
    }

    /**
     * Create a server-side session for a user and return its credential — the base64({id,
     * secret}) store blob the broker's appwrite-session auth decodes (the same value a client
     * holds as its session cookie).
     */
    private function createSession(string $userId): string
    {
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertNotEmpty($session['body']['secret']);

        return $session['body']['secret'];
    }

    public function testUnauthorizedConnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];

        // Test for FAILURE: a bogus credential is refused at CONNECT with reason 0x87
        // (not authorized).
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, 'not.a.valid.jwt', 'e2e-reject', cleanStart: true));
        // The CONNACK carries a human-readable reason so clients learn why they were refused.
        $this->assertNotEmpty($subscriber->connackReason());
        // A refusal must still echo the enhanced-auth method (MQTT 5.0 §3.2.2.3.10).
        $this->assertSame('appwrite-jwt', $subscriber->connackAuthMethod());
        $subscriber->disconnect();
    }

    public function testBlockedUserConnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        // Block the account.
        $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), ['status' => false]);
        $this->assertEquals(200, $status['headers']['status-code']);

        // Test for FAILURE: a blocked account is refused at CONNECT with reason 0x87.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, $jwt, 'e2e-blocked', cleanStart: true));
        $this->assertNotEmpty($subscriber->connackReason());
        $subscriber->disconnect();
    }

    public function testJwtFromAnotherProjectConnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();

        // Another project holds a user with the same ID and mints a session-less JWT for it.
        $otherProject = $this->getProject(true);
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $otherProject['$id'],
            'x-appwrite-key' => $otherProject['apiKey'],
        ], [
            'userId' => $userId,
            'email' => 'mqtt-other-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $otherProject['$id'],
            'x-appwrite-key' => $otherProject['apiKey'],
        ]);
        $this->assertEquals(201, $jwt['headers']['status-code']);

        // Still good where it was minted.
        $own = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $own->connect($otherProject['$id'], $jwt['body']['jwt'], 'e2e-jwt-own-' . $userId, cleanStart: true));
        $own->disconnect();

        // Test for FAILURE: replayed against this project, it must not authenticate as this project's user.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, $jwt['body']['jwt'], 'e2e-jwt-cross-' . $userId, cleanStart: true));
        $subscriber->disconnect();
    }

    public function testSessionAuthConnect(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $credential = $this->createSession($userId);

        // Test for SUCCESS: a valid session credential authenticates via appwrite-session,
        // the session-based analogue of the JWT auth method.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $credential, 'e2e-session-' . $userId, cleanStart: true, authMethod: 'appwrite-session'));
        $subscriber->disconnect();
    }

    public function testConnackEchoesAuthMethod(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        // MQTT 5.0 (§3.2.2.3.10): a CONNECT that carries an Authentication Method uses enhanced
        // auth, and the CONNACK MUST echo that method back — strict clients (e.g. HiveMQ) reject
        // the connection otherwise. Lenient clients (mqtt.js) don't, which is why this regressed
        // only for native background delivery.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-connack-auth-' . $userId, cleanStart: true, authMethod: 'appwrite-jwt'));
        $this->assertSame('appwrite-jwt', $subscriber->connackAuthMethod());
        $subscriber->disconnect();
    }

    public function testSessionAuthWithInvalidSecretRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();

        // Test for FAILURE: a well-formed store blob with a wrong secret is refused at CONNECT
        // with reason 0x87 (the session does not verify).
        $credential = base64_encode((string) json_encode(['id' => $userId, 'secret' => 'not-a-real-secret']));
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, $credential, 'e2e-badsession-' . $userId, cleanStart: true, authMethod: 'appwrite-session'));
        $subscriber->disconnect();
    }

    public function testSessionMissingFactorConnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $server, ['emailVerification' => true]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa', $server, ['mfa' => true]);
        $this->assertSame(200, $mfa['headers']['status-code']);

        // A password session still owes its second factor.
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => 'mqtt-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $credential = $session['cookies']['a_session_' . $projectId];

        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server, ['sessionId' => $session['body']['$id']]);
        $this->assertSame(201, $jwt['headers']['status-code']);

        // Test for FAILURE: neither the session nor a token bound to it connects.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, $credential, 'e2e-factors-session-' . $userId, cleanStart: true, authMethod: 'appwrite-session'));
        $subscriber->disconnect();

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0x87, $subscriber->connect($projectId, $jwt['body']['jwt'], 'e2e-factors-jwt-' . $userId, cleanStart: true));
        $subscriber->disconnect();
    }

    public function testBlockedUserReconnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        $clientId = 'e2e-reblocked-' . $userId;

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, $clientId, cleanStart: true));
        $subscriber->disconnect();

        $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), ['status' => false]);
        $this->assertSame(200, $status['headers']['status-code']);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(
            0x87,
            $subscriber->connect($projectId, $jwt, $clientId, cleanStart: true),
            'A user blocked after connecting must be refused at the next CONNECT'
        );
        $subscriber->disconnect();
    }

    public function testDeletedSessionReconnectRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $clientId = 'e2e-resession-' . $userId;
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
        $this->assertSame(201, $session['headers']['status-code']);
        $credential = $session['body']['secret'];

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $credential, $clientId, cleanStart: true, authMethod: 'appwrite-session'));
        $subscriber->disconnect();

        $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $session['body']['$id'], $headers);
        $this->assertSame(204, $delete['headers']['status-code']);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(
            0x87,
            $subscriber->connect($projectId, $credential, $clientId, cleanStart: true, authMethod: 'appwrite-session'),
            'A session deleted after connecting must be refused at the next CONNECT'
        );
        $subscriber->disconnect();
    }

    public function testSubscribeToUnknownTopicIsRefused(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-unknown-' . $userId, cleanStart: true));

        try {
            // Test for FAILURE: an ordinary topic is gated by its subscriber list, so a name that maps
            // to no topic (and thus no subscriber) is refused rather than granted live-only.
            $codes = $subscriber->subscribe(['does-not-exist-' . $userId]);
            $this->assertSame([0x80], $codes);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testSubscriptionRequiresMembership(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $memberId, 'jwt' => $memberJwt] = $this->createUser();
        ['userId' => $otherId, 'jwt' => $otherJwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // A topic the member is subscribed to (setupPushTopic subscribes the user's push target); the
        // other user is never entered on it.
        ['id' => $topicId] = $this->setupPushTopic($server, $memberId, 'mqtt-members-' . $memberId);

        // Test for FAILURE: a user who is not a subscriber of the topic is refused, even though the
        // topic id is known and they are a valid project user.
        $other = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $other->connect($projectId, $otherJwt, 'e2e-nonmember-' . $otherId, cleanStart: true));
        try {
            $this->assertSame([0x80], $other->subscribe([$topicId]));
        } finally {
            $other->disconnect();
        }

        // Test for SUCCESS: the entered subscriber is granted.
        $member = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $member->connect($projectId, $memberJwt, 'e2e-member-' . $memberId, cleanStart: true));
        try {
            $this->assertSame([1], $member->subscribe([$topicId]));
        } finally {
            $member->disconnect();
        }
    }

    public function testWildcardTopicsRejected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Test for FAILURE: MQTT wildcard characters can't enter a topic id, so a wildcard-shaped
        // topic (which a wildcard filter could then match) is unrepresentable. The topicId validator
        // allows only [A-Za-z0-9_-.], rejecting + and # (and /).
        foreach (['apps/#', 'apps/+', '#', '+'] as $topicId) {
            $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $server, [
                'topicId' => $topicId,
                'name' => 'wildcard-' . $userId,
                'qos' => 1,
            ]);
            $this->assertEquals(400, $topic['headers']['status-code'], "Topic id '$topicId' must be rejected");
        }

        // A real topic the user is a subscriber of: a wildcard filter below would match it if the
        // broker honoured wildcards for ordinary topics.
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'mqtt-wildcard-' . $userId);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-wildcard-' . $userId, cleanStart: true));
        try {
            // Test for FAILURE: wildcard filters are refused outright (SUBACK 0x80), independent of
            // the subscriber list — even '#', which would otherwise match the owned topic above.
            $this->assertSame([0x80, 0x80, 0x80], $subscriber->subscribe(['#', 'apps/#', 'apps/+']));
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testBlockedUserOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $jwt, 'e2e-revoke-block-');

        try {
            $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()), ['status' => false]);
            $this->assertSame(200, $status['headers']['status-code']);

            $this->assertConnectionRevoked($subscriber, $projectId, $userId, $jwt);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testDeletedUserOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $jwt, 'e2e-revoke-delete-');

        try {
            $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()));
            $this->assertSame(204, $delete['headers']['status-code']);

            $this->assertConnectionRevoked($subscriber, $projectId, $userId, $jwt);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testAccountStatusOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        $session = $this->createSession($userId);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $jwt, 'e2e-revoke-account-status-');

        try {
            $status = $this->client->call(Client::METHOD_PATCH, '/account/status', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ]);
            $this->assertSame(200, $status['headers']['status-code']);

            $this->assertConnectionRevoked($subscriber, $projectId, $userId, $jwt);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testAccountDeleteOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        $session = $this->createSession($userId);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $jwt, 'e2e-revoke-account-delete-');

        try {
            $delete = $this->client->call(Client::METHOD_DELETE, '/account', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ]);
            $this->assertSame(204, $delete['headers']['status-code']);

            $this->assertConnectionRevoked($subscriber, $projectId, $userId, $jwt);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testDeletedSessionOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $ended = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $headers);
        $this->assertSame(201, $ended['headers']['status-code']);
        $kept = $this->createSession($userId);

        $endedSubscriber = $this->subscribeToUserTopic($projectId, $userId, $ended['body']['secret'], 'e2e-revoke-session-ended-', 'appwrite-session');
        $keptSubscriber = $this->subscribeToUserTopic($projectId, $userId, $kept, 'e2e-revoke-session-kept-', 'appwrite-session');

        try {
            $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $ended['body']['$id'], $headers);
            $this->assertSame(204, $delete['headers']['status-code']);

            // Test for SUCCESS: the connection opened with the deleted session is ended.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $endedSubscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a connection whose session was deleted');

            // Test for SUCCESS: a connection on another session of the user stays open.
            $this->assertTrue($keptSubscriber->ping(), 'a connection on a session still active was disconnected');
        } finally {
            $endedSubscriber->disconnect();
            $keptSubscriber->disconnect();
        }
    }

    public function testReplacedDeviceSessionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;
        ['userId' => $userId] = $this->createUser();
        $client = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        // An account switching device holds one session per user: signing in again replaces the held one
        $device = $this->client->call(Client::METHOD_POST, '/account/devices', $client);
        $this->assertSame(201, $device['headers']['status-code']);
        $deviceCookie = $device['cookies'][$deviceKey];

        // Joining a session rotates the device secret, so each sign-in carries the cookie the last one issued
        $signIn = function () use ($client, $deviceKey, &$deviceCookie, $userId): array {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge($client, [
                'cookie' => $deviceKey . '=' . $deviceCookie,
            ]), [
                'email' => 'mqtt-' . $userId . '@appwrite.io',
                'password' => 'password',
            ]);

            $deviceCookie = $response['cookies'][$deviceKey] ?? $deviceCookie;

            return $response;
        };

        $replaced = $signIn();
        $this->assertSame(201, $replaced['headers']['status-code']);
        $kept = $this->createSession($userId);

        $replacedSubscriber = $this->subscribeToUserTopic($projectId, $userId, $replaced['cookies'][$sessionKey], 'e2e-revoke-device-replaced-', 'appwrite-session');
        $keptSubscriber = $this->subscribeToUserTopic($projectId, $userId, $kept, 'e2e-revoke-device-kept-', 'appwrite-session');

        try {
            $again = $signIn();
            $this->assertSame(201, $again['headers']['status-code']);
            $this->assertNotSame($replaced['body']['$id'], $again['body']['$id']);

            // Test for SUCCESS: the connection opened with the replaced session is ended.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $replacedSubscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a connection whose session was replaced on its device');

            // Test for SUCCESS: a connection on another session of the user, not on the device, stays open.
            $this->assertTrue($keptSubscriber->ping(), 'a connection on a session still active was disconnected');
        } finally {
            $replacedSubscriber->disconnect();
            $keptSubscriber->disconnect();
        }
    }

    public function testEnablingMfaDisconnectsSessionMissingFactor(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $server, ['emailVerification' => true]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $session = $this->createSession($userId);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $session, 'e2e-revoke-mfa-', 'appwrite-session');

        try {
            $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa', $server, ['mfa' => true]);
            $this->assertSame(200, $mfa['headers']['status-code']);

            // Test for SUCCESS: the single-factor session no longer authorizes, so its connection is ended.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $subscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a session left short of factors');
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testIdTokenSignInReplacingSessionDisconnects(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $session = $this->createSession($userId);
        $console = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ];

        $provider = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', $console, [
            'provider' => 'mock',
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertSame(200, $provider['headers']['status-code']);
        $native = $this->client->call(Client::METHOD_PATCH, '/mock/tests/general/oauth2/native', $console, [
            'projectId' => $projectId,
            'provider' => 'mock',
            'enabled' => true,
            'clientIds' => [],
        ]);
        $this->assertSame(204, $native['headers']['status-code']);

        $token = $this->client->call(Client::METHOD_GET, '/mock/tests/general/oauth2/id-token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'claims' => \json_encode([
                'iss' => 'https://localhost/v1/mock',
                'aud' => '1',
                'iat' => \time(),
                'exp' => \time() + 3600,
                'sub' => 'mqtt-' . $userId,
                'email' => 'mqtt-idtoken-' . $userId . '@appwrite.io',
                'email_verified' => true,
            ]),
            'header' => '',
        ]);
        $this->assertSame(200, $token['headers']['status-code']);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $session, 'e2e-revoke-id-token-', 'appwrite-session');

        try {
            // Signing in while logged in links the provider and replaces the current session.
            $signIn = $this->client->call(Client::METHOD_POST, '/account/sessions/id-token', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ], [
                'provider' => 'mock',
                'idToken' => $token['body']['token'],
            ]);
            $this->assertSame(201, $signIn['headers']['status-code']);
            $this->assertSame($userId, $signIn['body']['userId']);

            // Test for SUCCESS: the connection on the replaced session is ended.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $subscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a session replaced by sign-in');
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testAccountLogoutOpenConnectionIsDisconnected(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $session = $this->createSession($userId);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $session, 'e2e-revoke-logout-', 'appwrite-session');

        try {
            $delete = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ]);
            $this->assertSame(204, $delete['headers']['status-code']);

            // Test for SUCCESS: signing out ends the connection opened with that session.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $subscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a signed out session');
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testSessionJwtOpenConnectionIsDisconnectedWithSessions(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId] = $this->createUser();
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        $this->createSession($userId);

        // Minted after the session exists, so the token runs on it.
        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $headers);
        $this->assertSame(201, $jwt['headers']['status-code']);

        $subscriber = $this->subscribeToUserTopic($projectId, $userId, $jwt['body']['jwt'], 'e2e-revoke-session-jwt-');

        try {
            $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions', $headers);
            $this->assertSame(204, $delete['headers']['status-code']);

            // Test for SUCCESS: deleting the session ends the connection opened with a token bound to it.
            $this->assertSame(Disconnect::NOT_AUTHORIZED, $subscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a token whose session was deleted');

            // Test for FAILURE: the token no longer connects.
            $reconnect = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
            try {
                $this->assertSame(Connack::NOT_AUTHORIZED, $reconnect->connect($projectId, $jwt['body']['jwt'], 'e2e-revoke-session-jwt-reconnect-' . $userId, cleanStart: true));
            } finally {
                $reconnect->disconnect();
            }
        } finally {
            $subscriber->disconnect();
        }
    }

    /** Connect as the user and subscribe to their reserved users/<userId> topic. */
    private function subscribeToUserTopic(string $projectId, string $userId, string $credential, string $clientPrefix, string $authMethod = 'appwrite-jwt'): MqttSubscriber
    {
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(Connack::SUCCESS, $subscriber->connect($projectId, $credential, $clientPrefix . $userId, cleanStart: true, authMethod: $authMethod));
        $this->assertSame([Packet::QOS_1], $subscriber->subscribe(['users/' . $userId]));

        return $subscriber;
    }

    /** A user who lost access keeps no open connection, and cannot open a new one. */
    private function assertConnectionRevoked(MqttSubscriber $subscriber, string $projectId, string $userId, string $jwt): void
    {
        // Test for SUCCESS: the broker ends the open connection within the deadline.
        $this->assertSame(Disconnect::NOT_AUTHORIZED, $subscriber->awaitDisconnect(self::REVOKE_TIMEOUT), 'the broker did not disconnect a revoked user with 0x87');

        // Test for FAILURE: the user cannot reconnect.
        $reconnect = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        try {
            $this->assertSame(Connack::NOT_AUTHORIZED, $reconnect->connect($projectId, $jwt, 'e2e-revoke-reconnect-' . $userId, cleanStart: true));
        } finally {
            $reconnect->disconnect();
        }
    }

    public function testUserTopicOwnershipOnSubscribe(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        ['userId' => $otherId] = $this->createUser();

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-usertopic-' . $userId, cleanStart: true));

        try {
            // Test for SUCCESS: the caller's own reserved topic is granted (live-only until a publish
            // provisions its row).
            $this->assertSame([1], $subscriber->subscribe(['users/' . $userId]));

            // Test for FAILURE: another user's topic, and any wildcard in the users/ namespace, are
            // refused (0x80) so a client can never reach another user's pushes.
            $this->assertSame([0x80], $subscriber->subscribe(['users/' . $otherId]));
            $this->assertSame([0x80], $subscriber->subscribe(['users/#']));
            $this->assertSame([0x80], $subscriber->subscribe(['users/+']));

            // Test for FAILURE: a wildcard first level matches users/<id> like any other first level,
            // so it is refused too — including + followed by another user's id.
            $this->assertSame([0x80], $subscriber->subscribe(['#']));
            $this->assertSame([0x80], $subscriber->subscribe(['+']));
            $this->assertSame([0x80], $subscriber->subscribe(['+/+']));
            $this->assertSame([0x80], $subscriber->subscribe(['+/#']));
            $this->assertSame([0x80], $subscriber->subscribe(['+/' . $otherId]));
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testUserTopicReceivesUserTargetedPush(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Only an enabled Appwrite push provider exists — the user registers NO push target. The
        // broker subscription (session-owned) is the whole delivery path.
        $this->setupAppwriteProvider($server);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-usertopic-recv-' . $userId, cleanStart: true));
        $this->assertSame([1], $subscriber->subscribe(['users/' . $userId]));

        try {
            $this->publishToUser($server, $userId, 'Ping', 'you have mail', ['k' => 'v']);
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: a users[]-addressed campaign reached the owner on users/<userId> without
        // any push target being registered — the campaign auto-provisioned the topic and fanned out.
        $this->assertCount(1, $received, 'the user did not receive the user-targeted push');
        $this->assertSame('users/' . $userId, $received[0]['topic']);
        $payload = \json_decode($received[0]['payload'], true);
        $this->assertSame('you have mail', $payload['notification']['body']);
    }

    /**
     * A user with no push target is reached on users/<userId> through the enabled Appwrite provider
     * even when another push provider is the default. A fresh project makes FCM the first enabled
     * push provider; the user holds no FCM token, so FCM is never called.
     */
    public function testUserTopicReceivesPushWhenAnotherProviderIsDefault(): void
    {
        $project = $this->getProject(true);
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser($project);

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
        $this->createFcmProvider($server);
        $this->setupAppwriteProvider($server);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($project['$id'], $jwt, 'e2e-usertopic-default-' . $userId, cleanStart: true));
        $this->assertSame([1], $subscriber->subscribe(['users/' . $userId]));

        try {
            $status = $this->publishToUser($server, $userId, 'Ping', 'not the default');
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: the message is SENT and delivered on the user's reserved topic.
        $this->assertSame(MessageStatus::SENT, $status);
        $this->assertCount(1, $received, 'the targetless user did not receive the push');
        $this->assertSame('users/' . $userId, $received[0]['topic']);
    }

    /**
     * The targetless fallback needs an enabled Appwrite provider: with it disabled and FCM enabled, a
     * user holding no push target is not reachable and the message fails.
     */
    public function testUserPushWithoutEnabledAppwriteProviderFails(): void
    {
        $project = $this->getProject(true);
        ['userId' => $userId] = $this->createUser($project);

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
        $this->createFcmProvider($server);
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', $server, [
            'providerId' => Id::unique(),
            'name' => 'appwrite-disabled',
            'enabled' => false,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        // Test for FAILURE: no recipient resolves, so nothing is sent.
        $this->assertSame(MessageStatus::FAILED, $this->publishToUser($server, $userId, 'Ping', 'nobody home'));
    }

    /**
     * A users[]-addressed push reaches only its user, whatever another user of the project subscribed
     * to. The other user's SUBACKs are deliberately not asserted here (testUserTopicOwnershipOnSubscribe
     * does that): this pins the outcome, so it also holds on the delivery path alone.
     */
    public function testUserTargetedPushReachesOnlyItsUser(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();
        ['userId' => $otherId, 'jwt' => $otherJwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $this->setupAppwriteProvider($server);

        $owner = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $owner->connect($projectId, $jwt, 'e2e-usertopic-owner-' . $userId, cleanStart: true));
        $this->assertSame([1], $owner->subscribe(['users/' . $userId]));

        // Another user of the same project tries every first-level wildcard that matches users/<id>.
        $other = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $other->connect($projectId, $otherJwt, 'e2e-usertopic-other-' . $otherId, cleanStart: true));
        $other->subscribe(['#', '+/+', '+/#', '+/' . $userId]);

        try {
            $this->publishToUser($server, $userId, 'Private', 'only for ' . $userId);
            $ownerReceived = $owner->consume(limit: 1, timeout: 20.0);
            $otherReceived = $other->consume(limit: 1, timeout: 5.0);
        } finally {
            $owner->disconnect();
            $other->disconnect();
        }

        // Test for SUCCESS: the push was fanned out, and its user received it.
        $this->assertCount(1, $ownerReceived, 'the user did not receive their own push');
        $this->assertSame('users/' . $userId, $ownerReceived[0]['topic']);

        // Test for FAILURE: nobody else in the project received it.
        $this->assertSame([], $otherReceived, 'another user received a push addressed to ' . $userId);
    }

    public function testKeepAliveReapsSilentClient(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        // Connect with a 1s keep-alive (reap deadline 1.5s) and then stay silent. The reaper
        // must close the socket. Its tick period bounds detection, so allow generous slack.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-keepalive-' . $userId, cleanStart: true, keepAlive: 1));

        try {
            $this->assertTrue($subscriber->awaitClose(40.0), 'broker did not reap a silent client past its keep-alive');
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testKeepAlivePingKeepsClientAlive(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        // 1s keep-alive (reap deadline 1.5s). Ping steadily across a full reaper interval: each
        // PINGREQ must draw a PINGRESP and push the deadline forward, so the client is never reaped.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-ping-' . $userId, cleanStart: true, keepAlive: 1));

        try {
            $deadline = microtime(true) + 25; // span at least one reaper tick (broker interval is 20s)
            while (microtime(true) < $deadline) {
                $this->assertTrue($subscriber->ping(2.0), 'broker did not answer PINGRESP');
                usleep(800_000); // < the 1.5s deadline, so activity stays ahead of the reaper
            }

            // Still connected: an immediate close-await times out rather than seeing an EOF.
            $this->assertFalse($subscriber->awaitClose(0.5), 'an actively pinging client was reaped');
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testGrantedQosIsCappedByTopicConfig(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $topicQos1 = $this->setupPushTopic($server, $userId, 'mqtt-qos1', qos: 1)['id'];
        $topicQos0 = $this->setupPushTopic($server, $userId, 'mqtt-qos0', qos: 0)['id'];

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-qos-' . $userId, cleanStart: true));

        try {
            // The client requests QoS 1 for both: the qos-1 topic grants 1, the qos-0 topic
            // caps the grant to 0 (the topic's configured QoS wins from the DB).
            $this->assertSame([1], $subscriber->subscribe([$topicQos1], 1));
            $this->assertSame([0], $subscriber->subscribe([$topicQos0], 1));
        } finally {
            $subscriber->disconnect();
        }
    }

    /**
     * The messaging graph for the built-in Appwrite push provider: a provider, a topic, a user with a
     * push target, and a subscription. Returns the topic id and name; the wire topic both publishers
     * and subscribers address is the id (the name is a display label), whatever the target's identifier.
     *
     * @param  array<string, string>  $server server-key headers
     * @return array{id: string, name: string}
     */
    private function setupPushTopic(array $server, string $userId, string $name, int $qos = 1): array
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', $server, [
            'providerId' => Id::unique(),
            'name' => $name,
            'enabled' => true,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $server, [
            'topicId' => Id::unique(),
            'name' => $name,
            'qos' => $qos,
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);
        $topicId = $topic['body']['$id'];

        $targetId = $this->createAppwriteTarget($server, $userId, $provider['body']['$id']);
        $this->createSubscriber($server, $topicId, $targetId);

        return ['id' => $topicId, 'name' => $name];
    }

    /**
     * A push target on an Appwrite provider. The identifier is a placeholder device handle: a topic
     * campaign is delivered on the topic id, so the identifier is never a wire topic.
     *
     * @param  array<string, string>  $server
     * @return string the target id
     */
    private function createAppwriteTarget(array $server, string $userId, string $providerId): string
    {
        $target = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/targets', $server, [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'providerId' => $providerId,
            'identifier' => Id::unique(),
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        return $target['body']['$id'];
    }

    /** @param  array<string, string>  $server */
    private function createTopic(array $server, string $name): string
    {
        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $server, [
            'topicId' => Id::unique(),
            'name' => $name,
            'qos' => 1,
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);

        return $topic['body']['$id'];
    }

    /** @param  array<string, string>  $server */
    private function createSubscriber(array $server, string $topicId, string $targetId): void
    {
        $subscriber = $this->client->call(Client::METHOD_POST, '/messaging/topics/' . $topicId . '/subscribers', $server, [
            'subscriberId' => Id::unique(),
            'targetId' => $targetId,
        ]);
        $this->assertEquals(201, $subscriber['headers']['status-code']);
    }

    /**
     * Publish a push campaign to a topic and block until the worker marks it terminal
     * (SENT persists it to the ledger and fans it into the broker).
     *
     * @param  array<string, string>  $server
     * @param  array<string, mixed>  $data
     */
    private function publishCampaign(array $server, string $topicId, string $title, string $body, array $data = [], array $extra = []): string
    {
        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $server, \array_merge([
            'messageId' => Id::unique(),
            'topics' => [$topicId],
            'title' => $title,
            'body' => $body,
            'data' => $data,
        ], $extra));
        $this->assertEquals(201, $push['headers']['status-code']);
        $messageId = $push['body']['$id'];

        $this->assertEventually(function () use ($server, $messageId) {
            $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $server);
            $this->assertContains($message['body']['status'], [MessageStatus::SENT, MessageStatus::FAILED]);
        }, 30000, 500);

        return $messageId;
    }

    /**
     * An appwrite push provider and a push target for the user — the recipient graph a user-targeted
     * campaign resolves through. The target's identifier is a placeholder device handle, not the
     * topic: the broker fans out on users/<userId>, derived from the target's user.
     *
     * @param  array<string, string>  $server server-key headers
     * @param  int|null  $expiry offline retention in seconds that null-expiry topics inherit
     * @return string the provider id
     */
    private function setupAppwriteProvider(array $server, ?int $expiry = null): string
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', $server, [
            'providerId' => Id::unique(),
            'name' => 'appwrite-user-push',
            'enabled' => true,
            'expiry' => $expiry,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        return $provider['body']['$id'];
    }

    /**
     * An enabled FCM provider with placeholder credentials. Only valid for sends that reach no FCM
     * target, so the worker never calls Google.
     *
     * @param  array<string, string>  $server
     */
    private function createFcmProvider(array $server): void
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/fcm', $server, [
            'providerId' => Id::unique(),
            'name' => 'fcm-default',
            'serviceAccountJSON' => [
                'type' => 'service_account',
                'project_id' => 'test-project',
                'private_key_id' => 'test-private-key-id',
                'private_key' => "-----BEGIN PRIVATE KEY-----\ntest\n-----END PRIVATE KEY-----\n",
                'client_email' => 'test@appwrite.iam.gserviceaccount.com',
                'token_uri' => 'https://oauth2.googleapis.com/token',
            ],
            'enabled' => true,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);
        $this->assertTrue($provider['body']['enabled']);
    }

    /**
     * Publish a push campaign to a user and block until the worker marks it terminal. The appwrite
     * provider resolves the user's targets to the reserved users/<userId> topic and fans out there.
     *
     * @param  array<string, string>  $server
     * @param  array<string, mixed>  $data
     * @return string the message's terminal status
     */
    private function publishToUser(array $server, string $userId, string $title, string $body, array $data = []): string
    {
        $push = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $server, [
            'messageId' => Id::unique(),
            'users' => [$userId],
            'title' => $title,
            'body' => $body,
            'data' => $data,
        ]);
        $this->assertEquals(201, $push['headers']['status-code']);
        $messageId = $push['body']['$id'];

        $status = '';
        $this->assertEventually(function () use ($server, $messageId, &$status) {
            $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $server);
            $status = $message['body']['status'];
            $this->assertContains($status, [MessageStatus::SENT, MessageStatus::FAILED]);
        }, 30000, 500);

        return $status;
    }

    /**
     * Full flow: a Messaging push campaign fans out through the worker and the built-in
     * Appwrite provider into the broker, and a live MQTT subscriber on the topic name
     * receives it. The subscriber is our own MqttSubscriber (no messaging
     * adapter): connect + subscribe, publish the campaign, then read the live delivery.
     */
    public function testCampaignFansOutToMqttSubscriber(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-flow');

        // Subscribe first (the fan-out only reaches connected subscribers), then publish,
        // then read the delivery that lands on the still-open socket.
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-flow-' . $userId, cleanStart: true));
        $subscriber->subscribe([$topicId]);

        try {
            $messageId = $this->publishCampaign($server, $topicId, 'Match update', 'India needs 12 off 6', ['matchId' => '42']);
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: the campaign reached the live subscriber through the broker, delivered
        // on the topic id the publisher addressed it by.
        $this->assertCount(1, $received, 'subscriber did not receive the campaign');
        $this->assertSame($topicId, $received[0]['topic']);

        $payload = \json_decode($received[0]['payload'], true);
        $this->assertEquals('Match update', $payload['notification']['title']);
        $this->assertEquals('India needs 12 off 6', $payload['notification']['body']);
        $this->assertEquals(['matchId' => '42'], $payload['data']);
        $this->assertSame($messageId, $payload['messageId']);
    }

    /**
     * One Appwrite target subscribed to several topics reaches all of them: the campaign is delivered
     * on each topic's id, so a single target (with any identifier) covers every topic it is entered in.
     */
    public function testCampaignReachesEveryTopicOfOneTarget(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $targetId = $this->createAppwriteTarget($server, $userId, $this->setupAppwriteProvider($server));
        $news = $this->createTopic($server, 'appwrite-mqtt-news');
        $sports = $this->createTopic($server, 'appwrite-mqtt-sports');
        $this->createSubscriber($server, $news, $targetId);
        $this->createSubscriber($server, $sports, $targetId);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-topics-' . $userId, cleanStart: true));
        $this->assertSame([1, 1], $subscriber->subscribe([$news, $sports]));

        try {
            $messageId = $this->publishCampaign($server, $news, 'Headlines', 'Both topics', extra: ['topics' => [$news, $sports]]);
            // Ask for one more than expected so a duplicate delivery would show up.
            $received = $subscriber->consume(limit: 3, timeout: 10.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: the message is SENT and arrives once on each topic id.
        $message = $this->client->call(Client::METHOD_GET, '/messaging/messages/' . $messageId, $server);
        $this->assertSame(MessageStatus::SENT, $message['body']['status']);

        $topics = \array_column($received, 'topic');
        \sort($topics);
        $expected = [$news, $sports];
        \sort($expected);
        $this->assertSame($expected, $topics);
    }

    /**
     * A topic is published once per campaign, however many Appwrite targets and providers its
     * subscribers hold: two users on different Appwrite providers each receive the message exactly once.
     */
    public function testCampaignPublishesTopicOncePerMessage(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $firstId, 'jwt' => $firstJwt] = $this->createUser();
        ['userId' => $secondId, 'jwt' => $secondJwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $topicId = $this->createTopic($server, 'appwrite-mqtt-once');
        $this->createSubscriber($server, $topicId, $this->createAppwriteTarget($server, $firstId, $this->setupAppwriteProvider($server)));
        $this->createSubscriber($server, $topicId, $this->createAppwriteTarget($server, $secondId, $this->setupAppwriteProvider($server)));

        $first = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $second = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $first->connect($projectId, $firstJwt, 'e2e-once-' . $firstId, cleanStart: true));
        $this->assertSame(0, $second->connect($projectId, $secondJwt, 'e2e-once-' . $secondId, cleanStart: true));
        $this->assertSame([1], $first->subscribe([$topicId]));
        $this->assertSame([1], $second->subscribe([$topicId]));

        try {
            $this->publishCampaign($server, $topicId, 'Once', 'Not twice');
            $firstReceived = $first->consume(limit: 2, timeout: 10.0);
            $secondReceived = $second->consume(limit: 2, timeout: 5.0);
        } finally {
            $first->disconnect();
            $second->disconnect();
        }

        // Test for SUCCESS: each subscriber gets the campaign once, on the topic id.
        $this->assertCount(1, $firstReceived);
        $this->assertCount(1, $secondReceived);
        $this->assertSame($topicId, $firstReceived[0]['topic']);
        $this->assertSame($topicId, $secondReceived[0]['topic']);
    }

    /**
     * A target's identifier is never a wire topic: a client subscribed to the identifier of its own
     * Appwrite target receives nothing, while the topic id receives the campaign.
     */
    public function testCampaignIsNotDeliveredOnTargetIdentifier(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $targetId = $this->createAppwriteTarget($server, $userId, $this->setupAppwriteProvider($server));
        $identifier = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets/' . $targetId, $server)['body']['identifier'];
        $topicId = $this->createTopic($server, 'appwrite-mqtt-identifier');
        $this->createSubscriber($server, $topicId, $targetId);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-identifier-' . $userId, cleanStart: true));

        try {
            // Test for FAILURE: the identifier names no topic the user is a subscriber of, so it is refused.
            $this->assertSame([0x80], $subscriber->subscribe([$identifier]));
            $this->assertSame([1], $subscriber->subscribe([$topicId]));

            $this->publishCampaign($server, $topicId, 'Routed', 'By topic id');
            $received = $subscriber->consume(limit: 2, timeout: 10.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: the only delivery is on the topic id.
        $this->assertSame([$topicId], \array_column($received, 'topic'));
    }

    public function testCampaignCarriesChannelIdToSubscriber(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-channel');

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-channel-' . $userId, cleanStart: true));
        $subscriber->subscribe([$topicId]);

        try {
            $this->publishCampaign($server, $topicId, 'Reminder', 'Stand-up in 5', extra: ['channelId' => 'reminders']);
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        $this->assertCount(1, $received, 'subscriber did not receive the campaign');
        $payload = \json_decode($received[0]['payload'], true);
        $this->assertSame('reminders', $payload['notification']['channelId']);
    }

    public function testClearedChannelIdIsNotDelivered(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-channel-clear');

        $draft = $this->client->call(Client::METHOD_POST, '/messaging/messages/push', $server, [
            'messageId' => Id::unique(),
            'topics' => [$topicId],
            'title' => 'Reminder',
            'body' => 'Stand-up in 5',
            'draft' => true,
            'channelId' => 'reminders',
        ]);
        $this->assertEquals(201, $draft['headers']['status-code']);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-channel-clear-' . $userId, cleanStart: true));
        $subscriber->subscribe([$topicId]);

        try {
            // Sending the draft while clearing the channel returns it to the app's default channel.
            $sent = $this->client->call(Client::METHOD_PATCH, '/messaging/messages/push/' . $draft['body']['$id'], $server, [
                'draft' => false,
                'channelId' => '',
            ]);
            $this->assertEquals(200, $sent['headers']['status-code']);
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        $this->assertCount(1, $received, 'subscriber did not receive the campaign');
        $payload = \json_decode($received[0]['payload'], true);
        $this->assertArrayNotHasKey('channelId', $payload['notification']);
    }

    /**
     * Ordinary wildcard subscriptions are refused: a filter like scores/+/live cannot be matched
     * against a single topic's subscriber list, so the broker denies it rather than fan an authorised
     * campaign out to an unbounded set of names. (First-level and users/ wildcards are refused
     * separately by the reserved-namespace gate.)
     */
    public function testWildcardSubscriptionIsRefused(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        // A topic the user is subscribed to; the exact id is granted, a wildcard filter is not.
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'scores/' . $userId . '/live');

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-wild-' . $userId, cleanStart: true));

        try {
            // Test for FAILURE: a single-level (+) wildcard cannot be matched against a subscriber list and is denied.
            $this->assertSame([0x80], $subscriber->subscribe(['scores/+/live'], Packet::QOS_1));
            // Test for SUCCESS: the exact subscribed topic id is still granted.
            $this->assertSame([Packet::QOS_1], $subscriber->subscribe([$topicId], Packet::QOS_1));
        } finally {
            $subscriber->disconnect();
        }
    }

    /**
     * QoS 0 is fire-and-forget and must stay segregated from QoS 1: a subscription to a
     * QoS-0 topic is delivered at QoS 0, so the PUBLISH carries no packet id and the client
     * sends no PUBACK (the broker tracks nothing and advances no replay cursor). The client
     * requests QoS 1 but the topic caps the grant to 0.
     */
    public function testQos0DeliveryHasNoPuback(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-qos0', qos: 0);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-qos0-' . $userId, cleanStart: true));
        $this->assertSame([0], $subscriber->subscribe([$topicId], Packet::QOS_1), 'the QoS-0 topic must cap the grant to 0');

        try {
            $this->publishCampaign($server, $topicId, 'No ack', 'delivered at qos 0', ['k' => 'v']);
            $received = $subscriber->consume(limit: 1, timeout: 20.0);
        } finally {
            $subscriber->disconnect();
        }

        // Test for SUCCESS: delivered once, at QoS 0 (no packet id, so the client never PUBACKs).
        $this->assertCount(1, $received, 'qos 0 subscriber did not receive the campaign');
        $this->assertSame($topicId, $received[0]['topic']);
        $this->assertSame(0, $received[0]['qos'], 'delivery to a QoS-0 subscription must be QoS 0');
        $this->assertFalse($received[0]['dup'], 'a QoS-0 delivery is never marked DUP');
    }

    /**
     * MQTT over WebSocket: browser clients reach the broker through its WebSocket listener
     * (appwrite-mqtt:8083, exposed as wss://<host>:8084 on its own TLS port) instead of raw TCP. The same
     * enhanced-auth CONNECT and SUBSCRIBE exchange must work with each MQTT packet carried in
     * a WebSocket binary frame, exercising the broker's WebSocket transport, packet reassembly
     * and framed send in both directions.
     */
    public function testWebSocketConnectAndSubscribe(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $topicId = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-ws')['id'];

        $connackReason = null;
        $codes = [];

        run(function () use ($projectId, $jwt, $userId, $topicId, &$connackReason, &$codes) {
            $client = new WebSocketClient(self::BROKER_HOST, self::BROKER_WS_PORT);
            $client->set(['timeout' => 10]);
            $this->assertTrue($client->upgrade('/'), 'websocket upgrade failed');

            $properties = (new Properties())
                ->add(new Property(Property::AUTHENTICATION_METHOD, 'appwrite-jwt'))
                ->add(new Property(Property::AUTHENTICATION_DATA, $jwt))
                ->add(new Property(Property::USER, ['projectId' => $projectId]));

            $buffer = '';

            $client->push(V5::connect('e2e-ws-' . $userId, 60, true, $properties), WEBSOCKET_OPCODE_BINARY);
            $connack = $this->wsReceive($client, $buffer);
            $connackReason = \ord($connack->body[1] ?? "\x80");

            $client->push(V5::subscribe(1, [$topicId], 1), WEBSOCKET_OPCODE_BINARY);
            $suback = $this->wsReceive($client, $buffer);
            // SUBACK body: [packetId:2][properties][one reason code per filter].
            $offset = Properties::skip($suback->body, 2);
            for ($i = $offset; $i < \strlen($suback->body); $i++) {
                $codes[] = \ord($suback->body[$i]);
            }

            $client->close();
        });

        // Test for SUCCESS: the WebSocket carrier authenticated the CONNECT and granted the
        // subscription at the topic's QoS, proving browser clients can consume the broker.
        $this->assertSame(0, $connackReason, 'CONNACK over WebSocket was not success');
        $this->assertSame([1], $codes, 'SUBACK over WebSocket did not grant QoS 1');
    }

    /** Read WebSocket frames until one whole MQTT packet reassembles out of their payloads. */
    private function wsReceive(WebSocketClient $client, string &$buffer): Packet
    {
        while (true) {
            [$packets, $buffer] = Packet::frames($buffer);
            if ($packets !== []) {
                return Packet::parse($packets[0]);
            }

            $frame = $client->recv(10);
            $this->assertInstanceOf(Frame::class, $frame, 'websocket receive failed');
            $buffer .= (string) $frame->data;
        }
    }

    /**
     * Offline QoS 1 session replay: a persistent-session subscriber (cleanStart = false,
     * stable client id) subscribes once to register its cursor, disconnects, and while it
     * is offline two campaigns are published. On reconnect the broker replays the missed
     * messages from the ledger, in order, and PUBACK advances the cursor.
     */
    public function testSessionReplaysOfflineMessages(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-replay');

        $clientId = 'e2e-replay-' . $userId;

        // 1) Persistent session seeds its cursor at the current tail; a new topic does not
        // replay, so it receives nothing.
        $seed = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $seed->connect($projectId, $jwt, $clientId, cleanStart: false));
        $seed->subscribe([$topicId]);
        $this->assertCount(0, $seed->consume(limit: 1, timeout: 2.0));
        $seed->disconnect();

        // 2) Two campaigns are published while that subscriber is offline.
        $bodies = ['first offline message', 'second offline message'];
        foreach ($bodies as $index => $body) {
            $this->publishCampaign($server, $topicId, 'Update ' . $index, $body, ['n' => (string) $index]);
        }

        // 3) The same persistent session reconnects and the broker replays both, in order.
        $resume = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $resume->connect($projectId, $jwt, $clientId, cleanStart: false));
        $resume->subscribe([$topicId]);
        $received = $resume->consume(limit: 2, timeout: 10.0);
        $resume->disconnect();

        // Test for SUCCESS: both offline messages replayed, in sequence order.
        $this->assertCount(2, $received, 'offline messages were not replayed');
        foreach ($received as $message) {
            $this->assertSame($topicId, $message['topic']);
            $this->assertTrue($message['dup'], 'replayed messages carry the DUP flag');
        }
        $replayedBodies = \array_map(
            fn (array $message): string => \json_decode($message['payload'], true)['notification']['body'],
            $received,
        );
        $this->assertSame($bodies, $replayedBodies);

        // 4) The PUBACKs advanced the cursor past the earlier message, so a third connect
        // never re-delivers it. (Acks run in per-packet coroutines, so under QoS 1 the tail
        // may be re-delivered; the cursor never rewinds below the first ack.)
        \usleep(1000000);
        $again = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $again->connect($projectId, $jwt, $clientId, cleanStart: false));
        $again->subscribe([$topicId]);
        $leftover = $again->consume(limit: 2, timeout: 3.0);
        $again->disconnect();

        $leftoverBodies = \array_map(
            fn (array $message): string => \json_decode($message['payload'], true)['notification']['body'],
            $leftover,
        );
        $this->assertNotContains($bodies[0], $leftoverBodies, 'an already-acked message was re-delivered');
    }

    public function testRecreatedTopicDoesNotReplayDeletedTopicMessages(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $previousUserId] = $this->createUser();
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $providerId = $this->setupAppwriteProvider($server);
        $topicId = Id::unique();

        $topic = $this->client->call(Client::METHOD_POST, '/messaging/topics', $server, [
            'topicId' => $topicId,
            'name' => 'appwrite-mqtt-deleted',
            'qos' => 1,
        ]);
        $this->assertEquals(201, $topic['headers']['status-code']);
        $this->createSubscriber($server, $topicId, $this->createAppwriteTarget($server, $previousUserId, $providerId));
        $this->publishCampaign($server, $topicId, 'Deleted', 'deleted topic message');

        $deleted = $this->client->call(Client::METHOD_DELETE, '/messaging/topics/' . $topicId, $server);
        $this->assertEquals(204, $deleted['headers']['status-code']);

        $recreated = $this->client->call(Client::METHOD_POST, '/messaging/topics', $server, [
            'topicId' => $topicId,
            'name' => 'appwrite-mqtt-recreated',
            'qos' => 1,
        ]);
        $this->assertEquals(201, $recreated['headers']['status-code']);
        $this->createSubscriber($server, $topicId, $this->createAppwriteTarget($server, $userId, $providerId));

        $clientId = 'e2e-recreated-' . $userId;
        $seed = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $seed->connect($projectId, $jwt, $clientId, cleanStart: false));
        $this->assertSame([1], $seed->subscribe([$topicId]));
        $this->assertCount(0, $seed->consume(limit: 1, timeout: 2.0));
        $seed->disconnect();

        $this->publishCampaign($server, $topicId, 'Recreated', 'recreated topic message');

        $resume = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        try {
            $this->assertSame(0, $resume->connect($projectId, $jwt, $clientId, cleanStart: false));
            $this->assertSame([1], $resume->subscribe([$topicId]));
            $received = $resume->consume(limit: 3, timeout: 5.0);
        } finally {
            $resume->disconnect();
        }

        $bodies = \array_map(
            fn (array $message): string => \json_decode($message['payload'], true)['notification']['body'],
            $received,
        );

        // Test for SUCCESS: the recreated topic's own message is replayed.
        $this->assertContains('recreated topic message', $bodies);

        // Test for FAILURE: nothing published to the deleted topic reaches the new subscriber.
        $this->assertNotContains('deleted topic message', $bodies, 'a recreated topic replayed a message of the deleted topic');
        $this->assertSame(['recreated topic message'], $bodies);
    }

    /**
     * Non-contiguous acks must not drop the gap. A persistent session replays three
     * messages and acks the first and third but not the middle; the cursor advances only
     * to the highest contiguous ack, so on reconnect the broker re-delivers the unacked
     * middle message rather than skipping past it.
     */
    public function testNonContiguousAckDoesNotDropMessages(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-gap');
        $clientId = 'e2e-gap-' . $userId;

        // Seed the persistent session, then publish three messages while offline.
        $seed = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $seed->connect($projectId, $jwt, $clientId, cleanStart: false));
        $seed->subscribe([$topicId]);
        $this->assertCount(0, $seed->consume(limit: 1, timeout: 2.0));
        $seed->disconnect();

        foreach (['first', 'second', 'third'] as $index => $body) {
            $this->publishCampaign($server, $topicId, 'Update ' . $index, $body, ['n' => (string) $index]);
        }

        // Replay all three, but ack only the first and third — leave the middle unacked.
        $resume = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $resume->connect($projectId, $jwt, $clientId, cleanStart: false));
        $resume->subscribe([$topicId]);
        $received = $resume->consume(limit: 3, timeout: 10.0, shouldAck: fn (int $i): bool => $i !== 1);
        $resume->disconnect();
        $this->assertCount(3, $received);

        // On reconnect the unacked middle message is re-delivered, not skipped.
        \usleep(1000000);
        $again = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $again->connect($projectId, $jwt, $clientId, cleanStart: false));
        $again->subscribe([$topicId]);
        $redelivered = $again->consume(limit: 3, timeout: 5.0);
        $again->disconnect();

        $redeliveredBodies = \array_map(
            fn (array $message): string => \json_decode($message['payload'], true)['notification']['body'],
            $redelivered,
        );
        $this->assertContains('second', $redeliveredBodies, 'the unacked middle message was dropped');
    }

    /**
     * Replay is bounded by the broker's max depth: when more messages accumulate offline
     * than the cap, only the most recent REPLAY_DEPTH are replayed and the older ones are
     * dropped. The cursor anchors just below the replayed window and advances as the
     * acknowledgements arrive, so reconnecting eventually replays nothing and the
     * capped-out messages are never delivered.
     */
    public function testReplayIsBoundedByMaxDepth(): void
    {
        $overflow = self::REPLAY_DEPTH + 2;

        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-depth');
        $clientId = 'e2e-depth-' . $userId;
        $bodiesOf = fn (array $messages): array => \array_map(
            fn (array $message): string => \json_decode($message['payload'], true)['notification']['body'],
            $messages,
        );

        $seed = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $seed->connect($projectId, $jwt, $clientId, cleanStart: false));
        $seed->subscribe([$topicId]);
        $this->assertCount(0, $seed->consume(limit: 1, timeout: 2.0));
        $seed->disconnect();

        $bodies = [];
        for ($i = 0; $i < $overflow; $i++) {
            $body = 'offline message ' . $i;
            $bodies[] = $body;
            $this->publishCampaign($server, $topicId, 'Update ' . $i, $body, ['n' => (string) $i]);
        }
        $replayWindow = \array_slice($bodies, -self::REPLAY_DEPTH);
        $cappedOut = \array_slice($bodies, 0, $overflow - self::REPLAY_DEPTH);

        $resume = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $resume->connect($projectId, $jwt, $clientId, cleanStart: false));
        $resume->subscribe([$topicId]);
        $received = $resume->consume(limit: $overflow, timeout: 10.0);
        $resume->disconnect();

        $this->assertCount(self::REPLAY_DEPTH, $received, 'replay was not capped at max depth');
        $this->assertSame($replayWindow, $bodiesOf($received));

        $redelivered = [];
        $this->assertEventually(function () use ($projectId, $jwt, $clientId, $topicId, $overflow, $bodiesOf, &$redelivered): void {
            $again = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
            try {
                $this->assertSame(0, $again->connect($projectId, $jwt, $clientId, cleanStart: false));
                $again->subscribe([$topicId]);
                $leftover = $again->consume(limit: $overflow, timeout: 1.0);
            } finally {
                $again->disconnect();
            }

            \array_push($redelivered, ...$bodiesOf($leftover));
            $this->assertCount(0, $leftover, 'the replay cursor never advanced past the replayed window');
        }, 15000, 500);

        foreach ($cappedOut as $droppedBody) {
            $this->assertNotContains($droppedBody, $redelivered, 'a capped-out message was re-delivered');
        }
    }

    /**
     * A clean-start reconnect discards the persisted session: the cursor is purged and the
     * client re-seeds at the current tail, so an offline backlog is NOT replayed.
     */
    public function testCleanStartDiscardsSession(): void
    {
        $projectId = $this->getProject()['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser();

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        ['id' => $topicId] = $this->setupPushTopic($server, $userId, 'appwrite-mqtt-clean');
        $clientId = 'e2e-clean-' . $userId;

        // Establish a persistent session, then go offline.
        $seed = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $seed->connect($projectId, $jwt, $clientId, cleanStart: false));
        $seed->subscribe([$topicId]);
        $this->assertCount(0, $seed->consume(limit: 1, timeout: 2.0));
        $seed->disconnect();

        // A message accumulates while offline.
        $this->publishCampaign($server, $topicId, 'Update', 'while offline', ['n' => '0']);

        // Reconnect with cleanStart = true: the session is discarded, so nothing replays.
        $fresh = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $fresh->connect($projectId, $jwt, $clientId, cleanStart: true));
        $fresh->subscribe([$topicId]);
        $this->assertCount(0, $fresh->consume(limit: 1, timeout: 3.0), 'clean-start session should not replay a backlog');
        $fresh->disconnect();
    }

    /** A user topic's null expiry inherits the provider's; a fresh project keeps other tests' providers out. */
    public function testProviderExpiryAppliesToUserTopic(): void
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];
        ['userId' => $userId, 'jwt' => $jwt] = $this->createUser($project);

        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];
        $providerId = $this->setupAppwriteProvider($server, expiry: 0);

        $topicName = 'users/' . $userId;
        $clientId = 'e2e-provider-expiry-' . $userId;

        // The first push creates the user topic, so the persistent session below stores a cursor.
        $this->assertSame(MessageStatus::SENT, $this->publishToUser($server, $userId, 'Provision', 'provisions the user topic'));
        $this->assertSame([], $this->resumeSession($projectId, $jwt, $clientId, $topicName, timeout: 2.0));

        // Test for FAILURE: with provider expiry 0, a push sent while offline is not replayed.
        $this->assertSame(MessageStatus::SENT, $this->publishToUser($server, $userId, 'Expired', 'expired before reconnect'), 'the push must be sent, or the replay check below passes vacuously');
        $expired = $this->resumeSession($projectId, $jwt, $clientId, $topicName, timeout: 3.0);
        $this->assertSame([], $expired, 'a push was replayed past the provider expiry');

        // Test for SUCCESS: once the provider retains messages, an offline push is replayed.
        $update = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/appwrite/' . $providerId, $server, [
            'expiry' => 3600,
        ]);
        $this->assertSame(200, $update['headers']['status-code']);

        $this->assertSame(MessageStatus::SENT, $this->publishToUser($server, $userId, 'Retained', 'retained until reconnect'));
        $retained = $this->resumeSession($projectId, $jwt, $clientId, $topicName, timeout: 10.0);

        $this->assertCount(1, $retained, 'the retained push was not replayed');
        $this->assertSame($topicName, $retained[0]['topic']);
        $this->assertTrue($retained[0]['dup'], 'replayed messages carry the DUP flag');
        $this->assertSame('retained until reconnect', \json_decode($retained[0]['payload'], true)['notification']['body']);
    }

    /**
     * Reconnect a persistent session (cleanStart = false), subscribe to one topic and collect
     * what the broker replays, at most one message within $timeout seconds.
     *
     * @return array<int, array{topic: string, payload: string, dup: bool, qos: int}>
     */
    private function resumeSession(string $projectId, string $jwt, string $clientId, string $topic, float $timeout): array
    {
        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        try {
            $this->assertSame(0, $subscriber->connect($projectId, $jwt, $clientId, cleanStart: false));
            $this->assertSame([1], $subscriber->subscribe([$topic]));

            return $subscriber->consume(limit: 1, timeout: $timeout);
        } finally {
            $subscriber->disconnect();
        }
    }

    public function testDeliveryCountsTowardProjectUsage(): void
    {
        $this->skipIfUsageUnavailable();

        // A fresh project with no prior MQTT traffic: a non-zero usage series can then only come from
        // this test's own connection and delivery, so earlier tests cannot satisfy the assertion and a
        // removed accounting call in deliver()/replay leaves it at zero.
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $userId = Id::unique();
        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $userId,
            'email' => 'mqtt-usage-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $jwtResponse = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server, []);
        $this->assertEquals(201, $jwtResponse['headers']['status-code']);
        $jwt = $jwtResponse['body']['jwt'];

        $this->setupAppwriteProvider($server);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwt, 'e2e-usage-' . $userId, cleanStart: true));
        $this->assertSame([1], $subscriber->subscribe(['users/' . $userId]));

        try {
            $this->publishToUser($server, $userId, 'Ping', 'count me', ['k' => 'v']);
            $this->assertCount(1, $subscriber->consume(limit: 1, timeout: 20.0));
        } finally {
            $subscriber->disconnect();
        }

        $usageKey = $this->mintProjectKey($projectId, ['usage.read']);

        // The broker flushes accumulated usage every 60s and the stats worker then aggregates it, so
        // allow for a full flush interval plus aggregation before giving up.
        $this->assertEventually(function () use ($projectId, $usageKey): void {
            $this->assertGreaterThan(0, $this->usageSeriesTotal($projectId, $usageKey, 'mqtt.messages.delivered'), 'delivery usage was not recorded');
            $this->assertGreaterThan(0, $this->usageSeriesTotal($projectId, $usageKey, 'mqtt.connections'), 'connection usage was not recorded');
        }, 180_000, 3_000);
    }

    public function testAcknowledgedDeliveryCountsTowardProjectUsage(): void
    {
        $this->skipIfUsageUnavailable();

        [$projectId, $usageKey] = $this->deliverToFreshProject(acknowledge: true);

        $this->assertEventually(function () use ($projectId, $usageKey): void {
            $this->assertGreaterThan(0, $this->usageSeriesTotal($projectId, $usageKey, 'mqtt.messages.acked'), 'acknowledged delivery was not recorded');
        }, 180_000, 3_000);
    }

    public function testUnacknowledgedDeliveryIsNotCountedAsAcked(): void
    {
        $this->skipIfUsageUnavailable();

        [$projectId, $usageKey] = $this->deliverToFreshProject(acknowledge: false);

        // Deliveries and acks flush together, so once the delivery shows up the ack count is final.
        $this->assertEventually(function () use ($projectId, $usageKey): void {
            $this->assertGreaterThan(0, $this->usageSeriesTotal($projectId, $usageKey, 'mqtt.messages.delivered'), 'delivery usage was not recorded');
        }, 180_000, 3_000);

        $this->assertSame(0, $this->usageSeriesTotal($projectId, $usageKey, 'mqtt.messages.acked'));
    }

    /**
     * Push one QoS 1 message to a connected user of a fresh project, acknowledging it or not.
     *
     * @return array{0: string, 1: string} the project ID and a key that can read its usage
     */
    private function deliverToFreshProject(bool $acknowledge): array
    {
        $project = $this->getProject(fresh: true);
        $projectId = $project['$id'];
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $userId = Id::unique();
        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $userId,
            'email' => 'mqtt-ack-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $jwtResponse = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server, []);
        $this->assertEquals(201, $jwtResponse['headers']['status-code']);

        $this->setupAppwriteProvider($server);

        $subscriber = new MqttSubscriber(self::BROKER_HOST, self::BROKER_PORT);
        $this->assertSame(0, $subscriber->connect($projectId, $jwtResponse['body']['jwt'], 'e2e-ack-' . $userId, cleanStart: true));
        $this->assertSame([1], $subscriber->subscribe(['users/' . $userId]));

        try {
            $this->publishToUser($server, $userId, 'Ping', 'ack me');
            $received = $subscriber->consume(limit: 1, timeout: 20.0, shouldAck: fn () => $acknowledge);
            $this->assertCount(1, $received);
            $this->assertSame(1, $received[0]['qos']);
        } finally {
            $subscriber->disconnect();
        }

        return [$projectId, $this->mintProjectKey($projectId, ['usage.read'])];
    }

    /** Skip when the stack has no usage pipeline (the dedicated MQTT lane may omit it). */
    private function skipIfUsageUnavailable(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        $response = $this->client->call(Client::METHOD_GET, '/health/usage', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['health.read']),
        ]);

        if (($response['headers']['status-code'] ?? 0) !== 200) {
            $this->markTestSkipped('Usage storage is not available on this stack');
        }
    }

    /** Mint an API key with the given scopes for a specific project (console-scoped). */
    private function mintProjectKey(string $projectId, array $scopes): string
    {
        $key = $this->client->call(Client::METHOD_POST, '/projects/' . $projectId . '/keys', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'keyId' => Id::unique(),
            'name' => 'MQTT usage key',
            'scopes' => $scopes,
        ]);
        $this->assertEquals(201, $key['headers']['status-code']);

        return $key['body']['secret'];
    }

    /** Sum the points of a cumulative usage metric series for a project. */
    private function usageSeriesTotal(string $projectId, string $key, string $metric): int
    {
        $response = $this->client->call(Client::METHOD_GET, '/usage/events', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $key,
        ], [
            'metrics' => [$metric],
            'interval' => '1h',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $total = 0;
        foreach ($response['body']['metrics'][0]['points'] ?? [] as $point) {
            $total += (int) ($point['value'] ?? 0);
        }

        return $total;
    }
}
