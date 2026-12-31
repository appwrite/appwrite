<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Realtime;

use CURLFile;
use Exception;
use PHPUnit\Framework\Attributes\DataProvider;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Services\Functions\FunctionsBase;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;
use WebSocket\Client as WebSocketClient;
use WebSocket\ConnectionException;
use WebSocket\TimeoutException;

final class RealtimeCustomClientTest extends Scope
{
    use FunctionsBase;
    use RealtimeBase;
    use ProjectCustom;
    use SideClient;

    /**
     * Helper to create a team for membership tests.
     */
    protected function createTeam(): array
    {
        $projectId = $this->getProject()['$id'];

        $team = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Test Team ' . uniqid()
        ]);

        return ['teamId' => $team['body']['$id']];
    }

    public function testChannelParsing()
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session
        ];

        $client = $this->getWebsocket(['documents'], $headers);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        $client->close();

        $client = $this->getWebsocket(['account'], $headers);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        $client->close();

        $client = $this->getWebsocket(['account', 'documents', 'account.123'], $headers);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertCount(3, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        $client->close();

        $client = $this->getWebsocket([
            'account',
            'files',
            'files.1',
            'collections',
            'tables',
            'collections.1.documents',
            'collections.2.documents',
            'tables.1.rows',
            'tables.2.rows',
            'documents',
            'rows',
            'collections.1.documents.1',
            'collections.2.documents.2',
            'tables.1.rows.1',
            'tables.2.rows.2',
        ], $headers);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertIsList($response['data']['channels']);
        $this->assertTrue(array_is_list($response['data']['channels']));
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);
        $this->assertContains('files.1', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertContains('tables', $response['data']['channels']);
        $this->assertContains('collections.1.documents', $response['data']['channels']);
        $this->assertContains('collections.2.documents', $response['data']['channels']);
        $this->assertContains('tables.1.rows', $response['data']['channels']);
        $this->assertContains('tables.2.rows', $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections.1.documents.1', $response['data']['channels']);
        $this->assertContains('collections.2.documents.2', $response['data']['channels']);
        $this->assertContains('tables.1.rows.1', $response['data']['channels']);
        $this->assertContains('tables.2.rows.2', $response['data']['channels']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        $client->close();
    }

    public function testPingPong()
    {
        $client = $this->getWebsocket(['files'], [
            'origin' => 'http://localhost'
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);

        $client->send(\json_encode([
            'type' => 'ping'
        ]));

        $response = json_decode($client->receive(), true);
        $this->assertEquals('pong', $response['type']);

        $client->close();
    }

    public function testManualAuthentication()
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';

        /**
         * Test for SUCCESS
         */
        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost'
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('account', $response['data']['channels']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => [
                'session' => $session
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('response', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals('authentication', $response['data']['to']);
        $this->assertTrue($response['data']['success']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        /**
         * Test for FAILURE
         */
        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => [
                'session' => 'invalid_session'
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Session is not valid.', $response['data']['message']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => []
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Payload is not valid. Session is required', $response['data']['message']);

        $client->send(\json_encode([
            'type' => 'unknown',
            'data' => [
                'session' => 'invalid_session'
            ]
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Message type is not valid.', $response['data']['message']);

        $client->send(\json_encode([
            'test' => '123',
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertEquals(1003, $response['data']['code']);
        $this->assertEquals('Message format is not valid.', $response['data']['message']);


        $client->close();
    }

    public function testConnectionJWT()
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Mint a JWT for the authenticated user.
        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt = $response['body']['jwt'];

        /**
         * Test for SUCCESS - JWT via x-appwrite-jwt header
         */
        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $jwt,
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($userId, $response['data']['user']['$id']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);

        $client->close();

        /**
         * Test for SUCCESS - JWT via ?jwt= query string
         */
        $client = $this->getWebsocketWithCustomQuery([
            'project' => $projectId,
            'channels' => ['account'],
            'jwt' => $jwt,
        ], [
            'origin' => 'http://localhost',
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($userId, $response['data']['user']['$id']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);

        $client->close();

        /**
         * Test for FAILURE - invalid JWT via query string
         */
        $client = $this->getWebsocketWithCustomQuery([
            'project' => $projectId,
            'channels' => ['account'],
            'jwt' => 'invalid-token',
        ], [
            'origin' => 'http://localhost',
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('error', $response['type']);
        $this->assertEquals(401, $response['data']['code']); // USER_JWT_INVALID

        \usleep(250000); // 250ms
        $this->expectException(ConnectionException::class); // server should disconnect
        $client->close();
    }

    public function testConnectionPlatform()
    {
        /**
         * Test for FAILURE
         */
        $client = $this->getWebsocket(['documents'], ['origin' => 'http://appwrite.unknown']);
        $payload = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $payload);
        $this->assertArrayHasKey('data', $payload);
        $this->assertEquals('error', $payload['type']);
        $this->assertEquals(1008, $payload['data']['code']);
        $this->assertEquals('Invalid Origin. Register your new client (appwrite.unknown) as a new Web platform on your project console dashboard', $payload['data']['message']);
        // The server closes the socket after the error frame, with a close frame since 1008 can carry one.
        $this->receiveUntilClosed($client);
    }

    public function testChannelAccount()
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        /**
         * Test Account Name Event
         */
        $name = "Torsten Dittmann";

        $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'name' => $name
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertContains('account.update', $response['data']['channels']);
        $this->assertContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.update.name", $response['data']['events']);
        $this->assertContains("users.{$userId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.update.name", $response['data']['events']);
        $this->assertContains("users.*.update", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals($name, $response['data']['payload']['name']);

        /**
         * Test Account Password Event
         */
        $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'password' => 'new-password',
            'oldPassword' => 'password',
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertContains('account.update', $response['data']['channels']);
        $this->assertContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.update.password", $response['data']['events']);
        $this->assertContains("users.{$userId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.update.password", $response['data']['events']);
        $this->assertContains("users.*.update", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals($name, $response['data']['payload']['name']);

        /**
         * Test Account Email Update
         */
        $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'email' => 'torsten@appwrite.io',
            'password' => 'new-password',
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertContains('account.update', $response['data']['channels']);
        $this->assertContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.update.email", $response['data']['events']);
        $this->assertContains("users.{$userId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.update.email", $response['data']['events']);
        $this->assertContains("users.*.update", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('torsten@appwrite.io', $response['data']['payload']['email']);

        /**
         * Test Account Verification Create
         */
        $verification = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'url' => 'http://localhost/verification',
        ]);
        $verificationId = $verification['body']['$id'];
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (verification) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertArrayNotHasKey('secret', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.create', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.create', $response['data']['channels']);
        $this->assertContains("users.{$userId}.verification.{$verificationId}.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.{$verificationId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.*.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.verification.{$verificationId}.create", $response['data']['events']);
        $this->assertContains("users.*.verification.{$verificationId}", $response['data']['events']);
        $this->assertContains("users.*.verification.*.create", $response['data']['events']);
        $this->assertContains("users.*.verification.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);

        $lastEmail = $this->getLastEmailByAddress('torsten@appwrite.io', function ($email) use ($userId) {
            $this->assertStringContainsString($userId, (string) $email['html']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $verificationSecret = $tokens['secret'];

        /**
         * Test Account Verification Complete
         */
        $verification = $this->client->call(Client::METHOD_PUT, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $userId,
            'secret' => $verificationSecret,
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (verification) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.update', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.verification.{$verificationId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.{$verificationId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.*.update", $response['data']['events']);
        $this->assertContains("users.{$userId}.verification.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.verification.{$verificationId}.update", $response['data']['events']);
        $this->assertContains("users.*.verification.{$verificationId}", $response['data']['events']);
        $this->assertContains("users.*.verification.*.update", $response['data']['events']);
        $this->assertContains("users.*.verification.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        /**
         * Test Acoount Prefs Update
         */
        $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'prefs' => [
                'prefKey1' => 'prefValue1',
                'prefKey2' => 'prefValue2',
            ]
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertContains('account.update', $response['data']['channels']);
        $this->assertContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.update.prefs", $response['data']['events']);
        $this->assertContains("users.{$userId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.update.prefs", $response['data']['events']);
        $this->assertContains("users.*.update", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $createSession = function () use ($projectId): array {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ]), [
                'email' => 'torsten@appwrite.io',
                'password' => 'new-password',
            ]);

            $sessionNew = $response['cookies']['a_session_' . $projectId];
            $sessionNewId = $response['body']['$id'];

            return array("session" => $sessionNew, "sessionId" => $sessionNewId);
        };

        /**
         * Test Account Session Create
         */
        $sessionData = $createSession();

        $sessionNew = $sessionData['session'];
        $sessionNewId = $sessionData['sessionId'];
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (sessions) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.create', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.create', $response['data']['channels']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}.create", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.*.create", $response['data']['events']);
        $this->assertContains("users.*.sessions.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test Account Session Delete
         */
        $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $sessionNewId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionNew,
        ]));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (sessions) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.delete', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.delete', $response['data']['channels']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}.delete", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*.delete", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}.delete", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.*.delete", $response['data']['events']);
        $this->assertContains("users.*.sessions.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test User Account Session Delete
         */

        $sessionData = $createSession();
        $sessionNew = $sessionData['session'];
        $sessionNewId = $sessionData['sessionId'];
        $client->receive(); // Receive the creation message and drop; this was tested earlier already

        $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $sessionNewId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (sessions) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.delete', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.delete', $response['data']['channels']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}.delete", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*.delete", $response['data']['events']);
        $this->assertContains("users.{$userId}.sessions.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}.delete", $response['data']['events']);
        $this->assertContains("users.*.sessions.{$sessionNewId}", $response['data']['events']);
        $this->assertContains("users.*.sessions.*.delete", $response['data']['events']);
        $this->assertContains("users.*.sessions.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test Account Create Recovery
         */
        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => 'torsten@appwrite.io',
            'url' => 'http://localhost/recovery',
        ]);
        $recoveryId = $recovery['body']['$id'];
        $response = json_decode($client->receive(), true);

        $lastEmail = $this->getLastEmailByAddress('torsten@appwrite.io', function ($email) use ($userId) {
            $this->assertStringContainsString($userId, (string) $email['html']);
            $this->assertStringContainsString('recovery', (string) $email['html']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $recoverySecret = $tokens['secret'];

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (recovery) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.create', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.create', $response['data']['channels']);
        $this->assertContains("users.{$userId}.recovery.{$recoveryId}.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.{$recoveryId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.*.create", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.recovery.{$recoveryId}.create", $response['data']['events']);
        $this->assertContains("users.*.recovery.{$recoveryId}", $response['data']['events']);
        $this->assertContains("users.*.recovery.*.create", $response['data']['events']);
        $this->assertContains("users.*.recovery.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $recoveryResponse = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $userId,
            'secret' => $recoverySecret,
            'password' => 'test-recovery',
        ]);

        $this->assertEquals(200, $recoveryResponse['headers']['status-code']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        // Nested user event (recovery) — must NOT suffix the account channels.
        $this->assertCount(2, $response['data']['channels']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('account', $response['data']['channels']);
        $this->assertContains('account.' . $userId, $response['data']['channels']);
        $this->assertNotContains('account.update', $response['data']['channels']);
        $this->assertNotContains('account.' . $userId . '.update', $response['data']['channels']);
        $this->assertContains("users.{$userId}.recovery.{$recoveryId}.update", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.{$recoveryId}", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.*.update", $response['data']['events']);
        $this->assertContains("users.{$userId}.recovery.*", $response['data']['events']);
        $this->assertContains("users.{$userId}", $response['data']['events']);
        $this->assertContains("users.*.recovery.{$recoveryId}.update", $response['data']['events']);
        $this->assertContains("users.*.recovery.{$recoveryId}", $response['data']['events']);
        $this->assertContains("users.*.recovery.*.update", $response['data']['events']);
        $this->assertContains("users.*.recovery.*", $response['data']['events']);
        $this->assertContains("users.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        // The recovery above ended every session of this user, including the one
        // this connection was opened with, so the server closes it right after
        // delivering that event.
        $frames = $this->receiveUntilClosed($client);
        $last = \end($frames);
        $this->assertEquals('error', $last['type'] ?? null);
        $this->assertEquals(401, $last['data']['code'] ?? null);

        /**
         * The password change and password-recovery completion above invalidate
         * every existing session of this user, including the one cached in
         * self::$user. Re-authenticate the SAME account (its email is now
         * torsten@appwrite.io and its password 'test-recovery' after the flow
         * above) and refresh only the cached session, so later tests in this
         * process keep the same user $id but connect with a valid session
         * instead of falling back to a guest connection.
         */
        $refreshedSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => 'torsten@appwrite.io',
            'password' => 'test-recovery',
        ]);

        $this->assertEquals(201, $refreshedSession['headers']['status-code']);

        self::$user[$projectId]['email'] = 'torsten@appwrite.io';
        self::$user[$projectId]['session'] = $refreshedSession['cookies']['a_session_' . $projectId];
        self::$user[$projectId]['sessionId'] = $refreshedSession['body']['$id'];
    }

    public function testConnectionLimitPerUser(): void
    {
        $projectId = $this->getProject()['$id'];
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => Id::unique(),
            'email' => \uniqid() . 'limit@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/jwts', $server);
        $this->assertSame(201, $jwt['headers']['status-code']);
        $headers = [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ];

        /**
         * Test for SUCCESS
         */
        $clients = [];
        for ($i = 0; $i < APP_LIMIT_REALTIME_CONNECTIONS; $i++) {
            $client = $this->getWebsocket(['documents'], $headers);
            $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
            $clients[] = $client;
        }

        // Guests are not held to the per-user limit.
        $guest = $this->getWebsocket(['documents'], ['origin' => 'http://localhost']);
        $this->assertSame('connected', \json_decode($guest->receive(), true)['type'] ?? null);
        $guest->close();

        /**
         * Test for FAILURE
         */
        $client = $this->getWebsocket(['documents'], $headers);
        // The client connects on its first receive, so read the error before waiting for the close.
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type'] ?? null);
        $this->assertSame(1013, $response['data']['code'] ?? null);
        $this->assertSame('Too many open connections. Close an existing connection and try again.', $response['data']['message'] ?? null);
        $this->receiveUntilClosed($client);

        /**
         * Test for SUCCESS
         */
        // Closing a connection frees its slot once the server sees the close.
        \array_pop($clients)->close();
        $this->assertEventually(function () use ($headers, &$clients): void {
            $client = $this->getWebsocket(['documents'], $headers);
            $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
            $clients[] = $client;
        });

        foreach ($clients as $client) {
            $client->close();
        }
    }

    public function testConnectionLimitPerGuest(): void
    {
        // Opening this many connections from one address would trip the abuse limit on new connections first.
        if (System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'enabled') {
            $this->markTestSkipped('Abuse limits are enabled.');
        }

        $headers = ['origin' => 'http://localhost'];

        /**
         * Test for FAILURE
         */
        // Earlier tests may still hold guest connections from this address, so open until one is refused.
        $clients = [];
        $refused = null;
        for ($i = 0; $i <= APP_LIMIT_REALTIME_GUEST_CONNECTIONS; $i++) {
            $client = $this->getWebsocket(['documents'], $headers);
            $response = \json_decode($client->receive(), true);
            if (($response['type'] ?? null) !== 'connected') {
                $refused = $response;
                $this->receiveUntilClosed($client);
                break;
            }
            $clients[] = $client;
        }

        $this->assertNotNull($refused, 'Guest connections from one address were not limited.');
        $this->assertSame('error', $refused['type'] ?? null);
        $this->assertSame(1013, $refused['data']['code'] ?? null);
        $this->assertSame('Too many open connections. Close an existing connection and try again.', $refused['data']['message'] ?? null);

        /**
         * Test for SUCCESS
         */
        \array_pop($clients)->close();
        $this->assertEventually(function () use ($headers, &$clients): void {
            $client = $this->getWebsocket(['documents'], $headers);
            $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
            $clients[] = $client;
        });

        foreach ($clients as $client) {
            $client->close();
        }
    }

    public function testDenyRealtimeGuestsPolicy(): void
    {
        $projectId = $this->getProject()['$id'];
        $guest = ['origin' => 'http://localhost'];
        $policy = fn (bool $enabled) => $this->client->call(Client::METHOD_PATCH, '/project/policies/deny-realtime-guests', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], ['enabled' => $enabled]);

        $this->assertSame(200, $policy(true)['headers']['status-code']);

        // The guest cap test before this one closes many connections at once, which can hold up new ones for a few seconds.

        try {
            /**
             * Test for FAILURE
             */
            $client = $this->getWebsocket(['documents'], $guest, timeout: 10);
            $response = \json_decode($client->receive(), true);
            $this->assertSame('error', $response['type'] ?? null);
            $this->assertSame(1008, $response['data']['code'] ?? null);
            $this->assertSame('This project does not allow guests to subscribe. Sign in first.', $response['data']['message'] ?? null);
            $this->receiveUntilClosed($client);

            // Over a message the guest is refused but stays connected, so it can still sign in.
            $client = $this->getWebsocket([], $guest, timeout: 10);
            $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
            $client->send(\json_encode(['type' => 'subscribe', 'data' => [['channels' => ['documents']]]]));
            $response = \json_decode($client->receive(), true);
            $this->assertSame('error', $response['type'] ?? null);
            $this->assertSame(401, $response['data']['code'] ?? null);
            $this->assertSame('This project does not allow guests to subscribe. Sign in first.', $response['data']['message'] ?? null);

            /**
             * Test for SUCCESS
             */
            // Signing in over the same connection lets it subscribe.
            $client->send(\json_encode(['type' => 'authentication', 'data' => ['session' => $this->getUser()['session']]]));
            $response = \json_decode($client->receive(), true);
            $this->assertSame('authentication', $response['data']['to'] ?? null);
            $this->assertTrue($response['data']['success'] ?? false);
            $client->send(\json_encode(['type' => 'subscribe', 'data' => [['channels' => ['documents']]]]));
            $response = \json_decode($client->receive(), true);
            $this->assertSame('subscribe', $response['data']['to'] ?? null);
            $this->assertTrue($response['data']['success'] ?? false);
            $client->close();

            $client = $this->getWebsocket(['documents'], [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $this->getUser()['session'],
            ], timeout: 10);
            $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
            $client->close();
        } finally {
            $policy(false);
        }

        $client = $this->getWebsocket(['documents'], $guest, timeout: 10);
        $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);
        $client->close();
    }

    public function testConnectionChannelLimit(): void
    {
        $headers = ['origin' => 'http://localhost'];

        /**
         * Test for SUCCESS
         */
        $channels = \array_map(fn (int $i) => 'documents.' . $i, \range(1, APP_LIMIT_REALTIME_CHANNELS));
        $client = $this->getWebsocket($channels, $headers);
        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type'] ?? null);
        $this->assertCount(APP_LIMIT_REALTIME_CHANNELS, $response['data']['channels']);
        $client->close();

        /**
         * Test for FAILURE
         */
        $channels[] = 'documents.' . (APP_LIMIT_REALTIME_CHANNELS + 1);
        $client = $this->getWebsocket($channels, $headers);
        // The client connects on its first receive, so read the error before waiting for the close.
        $response = \json_decode($client->receive(), true);
        $this->assertSame('error', $response['type'] ?? null);
        $this->assertSame(1008, $response['data']['code'] ?? null);
        $this->assertSame('channels must contain at most ' . APP_LIMIT_REALTIME_CHANNELS . ' channels.', $response['data']['message'] ?? null);
        $this->receiveUntilClosed($client);
    }

    public function testConnectionRequiresAllFactors(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'factors@localhost.test';
        $password = 'password';
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $client = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        // Minted before any session exists, so it carries no session whose factors could count.
        $sessionless = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server);
        $this->assertSame(201, $sessionless['headers']['status-code']);

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $server, [
            'emailVerification' => true,
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/mfa', $server, [
            'mfa' => true,
        ]);
        $this->assertSame(200, $mfa['headers']['status-code']);

        // A password session still owes its second factor.
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $client, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $secret = $session['cookies']['a_session_' . $projectId];
        $cookie = 'a_session_' . $projectId . '=' . $secret;

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge($client, ['cookie' => $cookie]));
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        $bound = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server, [
            'sessionId' => $session['body']['$id'],
        ]);
        $this->assertSame(201, $bound['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $authenticated = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $sessionless['body']['jwt'],
        ]);
        $response = json_decode($authenticated->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertSame($userId, $response['data']['user']['$id']);

        /**
         * Test for FAILURE
         */
        $pending = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => $cookie,
        ]);
        $response = json_decode($pending->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertNull($response['data']['user']);

        $pendingJwt = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $bound['body']['jwt'],
        ]);
        $response = json_decode($pendingJwt->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertNull($response['data']['user']);

        $name = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/name', $server, [
            'name' => 'Factors ' . $userId,
        ]);
        $this->assertSame(200, $name['headers']['status-code']);

        $this->receiveUntilEvent($authenticated, fn (array $message): bool => \in_array("users.{$userId}.update.name", $message['data']['events'] ?? [], true));

        foreach ([$pending, $pendingJwt] as $guest) {
            try {
                $guest->receive();
                $this->fail('A session missing a factor received an account event');
            } catch (TimeoutException) {
                // No event reached the connection
            }
        }

        $pending->send(\json_encode([
            'type' => 'authentication',
            'data' => ['session' => $secret],
        ]));
        $response = json_decode($pending->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(401, $response['data']['code']);

        $authenticated->close();
        $pending->close();
        $pendingJwt->close();
    }

    public function testBlockedUserConnectsAsGuest(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'blocked@localhost.test';
        $password = 'password';
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $secret = $session['cookies']['a_session_' . $projectId];
        $cookie = 'a_session_' . $projectId . '=' . $secret;

        $jwt = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/jwts', $server);
        $this->assertSame(201, $jwt['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => $cookie,
        ]);
        $response = json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertSame($userId, $response['data']['user']['$id']);
        $client->close();

        $status = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', $server, [
            'status' => false,
        ]);
        $this->assertSame(200, $status['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => $cookie,
        ]);
        $response = json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertNull($response['data']['user']);

        $client->send(\json_encode([
            'type' => 'authentication',
            'data' => ['session' => $secret],
        ]));
        $response = json_decode($client->receive(), true);
        $this->assertSame('error', $response['type']);
        $this->assertSame(403, $response['data']['code']);
        $client->close();

        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]);
        $response = json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $this->assertNull($response['data']['user']);
        $client->close();
    }

    public function testConnectionEndsWithSession(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $email = uniqid() . 'lifecycle@localhost.test';
        $password = 'password';

        $account = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);
        $userId = $account['body']['$id'];

        $createSession = function () use ($projectId, $email, $password): array {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertEquals(201, $response['headers']['status-code']);

            return [
                'id' => $response['body']['$id'],
                'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
            ];
        };

        $connect = function (array $headers) use ($userId): WebSocketClient {
            $client = $this->getWebsocket(['account'], array_merge(['origin' => 'http://localhost'], $headers));
            $response = json_decode($client->receive(), true);
            $this->assertEquals('connected', $response['type']);
            $this->assertEquals($userId, $response['data']['user']['$id']);

            return $client;
        };

        // The connection is told what ended its access, then closed.
        $assertClosed = function (WebSocketClient $client, string $event): void {
            $frames = $this->receiveUntilClosed($client);
            $events = \array_merge(...\array_map(fn (array $frame) => $frame['data']['events'] ?? [], $frames));
            $this->assertContains($event, $events);
            $last = \end($frames);
            $this->assertEquals('error', $last['type'] ?? null);
            $this->assertEquals(401, $last['data']['code'] ?? null);
        };

        /**
         * Test for SUCCESS - another session of the user ends, this connection stays
         */
        $session = $createSession();
        $other = $createSession();
        $client = $connect(['cookie' => $session['cookie']]);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $other['id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => $session['cookie'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        $event = $this->receiveUntilEvent($client, fn (array $message) => \in_array("users.{$userId}.sessions.{$other['id']}.delete", $message['data']['events'] ?? [], true));
        $this->assertEquals('event', $event['type']);

        $client->send(\json_encode(['type' => 'ping']));
        $this->assertEquals('pong', json_decode($client->receive(), true)['type']);

        /**
         * Test for SUCCESS - the session this connection was opened with ends
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $session['id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => $session['cookie'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.sessions.{$session['id']}.delete");

        /**
         * Test for SUCCESS - ended through the Users API
         */
        $session = $createSession();
        $client = $connect(['cookie' => $session['cookie']]);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions/' . $session['id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.sessions.{$session['id']}.delete");

        /**
         * Test for SUCCESS - every session ended at once
         */
        $session = $createSession();
        $client = $connect(['cookie' => $session['cookie']]);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/sessions', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.sessions.delete");

        /**
         * Test for SUCCESS - a JWT follows the session it was minted from
         */
        $session = $createSession();
        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $session['cookie'],
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $client = $connect(['x-appwrite-jwt' => $response['body']['jwt']]);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $session['id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => $session['cookie'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.sessions.{$session['id']}.delete");

        /**
         * Test for SUCCESS - a connection without subscriptions ends with its session too
         */
        $session = $createSession();
        $client = $this->getWebsocket([], ['origin' => 'http://localhost', 'cookie' => $session['cookie']]);
        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);
        $this->assertEquals([], $response['data']['channels']);
        $this->assertEquals($userId, $response['data']['user']['$id']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $session['id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => $session['cookie'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        $frames = $this->receiveUntilClosed($client);
        $last = \end($frames);
        $this->assertEquals('error', $last['type'] ?? null);
        $this->assertEquals(401, $last['data']['code'] ?? null);

        /**
         * Test for SUCCESS - the user is blocked
         */
        $session = $createSession();
        $client = $connect(['cookie' => $session['cookie']]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'status' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.update.status");

        /**
         * Test for SUCCESS - the user is deleted
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'status' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $client = $connect(['cookie' => $session['cookie']]);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client, "users.{$userId}.delete");
    }

    public function testConnectionEndsWithAccountClaim(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        // Someone registers an address they do not own and keeps a connection open
        $register = function () use ($projectId, $headers): array {
            $email = \uniqid('claimed-', true) . '@localhost.test';
            $account = $this->client->call(Client::METHOD_POST, '/account', $headers, [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => 'registrant-password',
            ]);
            $this->assertEquals(201, $account['headers']['status-code']);

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
                'email' => $email,
                'password' => 'registrant-password',
            ]);
            $this->assertEquals(201, $session['headers']['status-code']);

            $client = $this->getWebsocket(['account'], [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
            ]);
            $response = \json_decode($client->receive(), true);
            $this->assertEquals('connected', $response['type']);
            $this->assertEquals($account['body']['$id'], $response['data']['user']['$id']);

            return [$account['body']['$id'], $email, $client, ["users.{$account['body']['$id']}.create", "users.{$account['body']['$id']}.sessions.{$session['body']['$id']}.create"]];
        };

        // Closed before the claim's own event, which describes the claimant, reaches it.
        $assertClosed = function (WebSocketClient $client, array $own): void {
            $frames = $this->receiveUntilClosed($client);
            foreach ($frames as $frame) {
                if (\array_intersect($own, $frame['data']['events'] ?? []) !== []) {
                    continue;
                }
                $this->assertEmpty($frame['data']['payload'] ?? [], 'The registrant received the claimant\'s data: ' . \json_encode($frame));
            }
            $last = \end($frames);
            $this->assertEquals('error', $last['type'] ?? null);
            $this->assertEquals(401, $last['data']['code'] ?? null);
        };

        /**
         * Test for SUCCESS - the address's owner signs in with a magic URL
         */
        [$userId, $email, $client, $own] = $register();

        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => $userId,
            'email' => $email,
        ]);
        $this->assertEquals(201, $token['headers']['status-code']);
        $mail = $this->getLastEmailByAddress($email);
        $secret = \substr($mail['text'], \strpos($mail['text'], '&secret=') + 8, 64);

        $session = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', $headers, [
            'userId' => $userId,
            'secret' => $secret,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $assertClosed($client, $own);

        /**
         * Test for SUCCESS - the address's owner accepts a team invitation signed out
         */
        [, $email, $client, $own] = $register();

        // Invited by a member, as an API key adds members without an invitation
        $team = $this->client->call(Client::METHOD_POST, '/teams', \array_merge($headers, $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Claimed Invites',
        ]);
        $this->assertEquals(201, $team['headers']['status-code']);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $team['body']['$id'] . '/memberships', \array_merge($headers, $this->getHeaders()), [
            'email' => $email,
            'roles' => ['developer'],
            'url' => 'http://localhost:5000/join-us#invitation',
        ]);
        $this->assertEquals(201, $membership['headers']['status-code']);

        $invite = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($email)['html']);
        $confirmation = $this->client->call(Client::METHOD_PATCH, '/teams/' . $invite['teamId'] . '/memberships/' . $invite['membershipId'] . '/status', $headers, [
            'userId' => $invite['userId'],
            'secret' => $invite['secret'],
        ]);
        $this->assertEquals(200, $confirmation['headers']['status-code']);
        $assertClosed($client, $own);

        /**
         * Test for SUCCESS - the address's owner resets the password
         */
        [$userId, $email, $client, $own] = $register();

        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $recovery['headers']['status-code']);

        // The registrant still owns the account when recovery is requested, so it may see that
        $this->receiveUntilEvent($client, fn (array $message) => \in_array("users.{$userId}.recovery.{$recovery['body']['$id']}.create", $message['data']['events'] ?? [], true));

        $secret = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($email)['html'])['secret'];
        $recovery = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $secret,
            'password' => 'claimant-password',
        ]);
        $this->assertEquals(200, $recovery['headers']['status-code']);
        $assertClosed($client, $own);

        /**
         * Test for SUCCESS - the address's owner signs in with an ID token
         */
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
        $this->assertEquals(200, $provider['headers']['status-code']);
        $provider = $this->client->call(Client::METHOD_PATCH, '/mock/tests/general/oauth2/native', $console, [
            'projectId' => $projectId,
            'provider' => 'mock',
            'enabled' => true,
            'clientIds' => [],
        ]);
        $this->assertEquals(204, $provider['headers']['status-code']);

        [$userId, $email, $client, $own] = $register();

        $idToken = $this->client->call(Client::METHOD_GET, '/mock/tests/general/oauth2/id-token', $headers, [
            'claims' => \json_encode([
                'iss' => 'https://localhost/v1/mock',
                'aud' => '1',
                'iat' => \time(),
                'exp' => \time() + 3600,
                'sub' => \uniqid('claimant-', true),
                'email' => $email,
                'email_verified' => true,
            ]),
            'header' => '',
        ]);
        $this->assertEquals(200, $idToken['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/id-token', $headers, [
            'provider' => 'mock',
            'idToken' => $idToken['body']['token'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertEquals($userId, $session['body']['userId']);
        $assertClosed($client, $own);

        /**
         * Test for SUCCESS - the address's owner signs in with OAuth
         */
        // The mock provider always returns this address, so a fresh project keeps it away from other tests
        $oauthProjectId = $this->getProject(true)['$id'];
        $oauthHeaders = \array_merge($headers, ['x-appwrite-project' => $oauthProjectId]);
        $cookieKey = 'a_session_' . $oauthProjectId;

        $account = $this->client->call(Client::METHOD_POST, '/account', $oauthHeaders, [
            'userId' => Id::unique(),
            'email' => 'useroauth@localhost.test',
            'password' => 'registrant-password',
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $oauthHeaders, [
            'email' => 'useroauth@localhost.test',
            'password' => 'registrant-password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => $cookieKey . '=' . $session['cookies'][$cookieKey],
        ], $oauthProjectId);
        $response = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);
        $own = ["users.{$account['body']['$id']}.create", "users.{$account['body']['$id']}.sessions.{$session['body']['$id']}.create"];

        $provider = $this->client->call(Client::METHOD_PATCH, '/projects/' . $oauthProjectId . '/oauth2', $console, [
            'provider' => 'mock',
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $provider['headers']['status-code']);

        // Follow the provider's redirects back to the app, as a browser would
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/mock', $oauthHeaders, [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $cookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $browser = new Client();
        $browser->setEndpoint('');
        for ($hop = 0; $hop < 3; $hop++) {
            $response = $browser->call(Client::METHOD_GET, $response['headers']['location'], $hop === 0 ? [] : ['cookie' => $cookies], followRedirects: false);
            $this->assertEquals(301, $response['headers']['status-code']);
        }
        $this->assertArrayHasKey($cookieKey, $response['cookies']);
        $assertClosed($client, $own);
    }

    public function testConnectionEndsWithImpersonatorSession(): void
    {
        $projectId = $this->getProject()['$id'];
        $adminHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $targetId = Id::unique();
        $target = $this->client->call(Client::METHOD_POST, '/users', $adminHeaders, [
            'userId' => $targetId,
            'email' => 'impersonation-target-' . $targetId . '@example.com',
            'password' => 'password123',
            'name' => 'Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        $actorId = Id::unique();
        $actor = $this->client->call(Client::METHOD_POST, '/users', $adminHeaders, [
            'userId' => $actorId,
            'email' => 'impersonation-actor-' . $actorId . '@example.com',
            'password' => 'password123',
            'name' => 'Actor',
        ]);
        $this->assertEquals(201, $actor['headers']['status-code']);

        $actor = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/impersonator', $adminHeaders, [
            'impersonator' => true,
        ]);
        $this->assertEquals(200, $actor['headers']['status-code']);

        $createSession = function () use ($adminHeaders, $actorId): array {
            $response = $this->client->call(Client::METHOD_POST, '/users/' . $actorId . '/sessions', $adminHeaders);
            $this->assertEquals(201, $response['headers']['status-code']);

            return ['id' => $response['body']['$id'], 'secret' => $response['body']['secret']];
        };

        // Opened on the actor's session, but connected as the target.
        $connect = function (array $session) use ($targetId): WebSocketClient {
            $client = $this->getWebsocket(['account'], [
                'origin' => 'http://localhost',
                'x-appwrite-session' => $session['secret'],
                'x-appwrite-impersonate-user-id' => $targetId,
            ]);
            $response = json_decode($client->receive(), true);
            $this->assertEquals('connected', $response['type']);
            $this->assertEquals($targetId, $response['data']['user']['$id']);

            return $client;
        };

        // Closed before the claim's own event, which describes the claimant, reaches it.
        $assertClosed = function (WebSocketClient $client): void {
            $frames = $this->receiveUntilClosed($client);
            foreach ($frames as $frame) {
                $this->assertEmpty($frame['data']['payload'] ?? [], 'The registrant received the claimant\'s data: ' . \json_encode($frame));
            }
            $last = \end($frames);
            $this->assertEquals('error', $last['type'] ?? null);
            $this->assertEquals(401, $last['data']['code'] ?? null);
        };

        /**
         * Test for SUCCESS - the target's events still reach the connection, and a
         * change to the target that rebuilds the connection keeps it bound to the actor
         */
        $session = $createSession();
        $other = $createSession();
        $client = $connect($session);

        // Labels shape roles, so this re-resolves the connection (a name change would not).
        $response = $this->client->call(Client::METHOD_PUT, '/users/' . $targetId . '/labels', $adminHeaders, [
            'labels' => ['impersonated'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $event = $this->receiveUntilEvent($client, fn (array $message) => \in_array("users.{$targetId}.update.labels", $message['data']['events'] ?? [], true));
        $this->assertEquals('event', $event['type']);

        /**
         * Test for SUCCESS - another session of the actor ends, this connection stays
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $actorId . '/sessions/' . $other['id'], $adminHeaders);
        $this->assertEquals(204, $response['headers']['status-code']);

        $client->send(\json_encode(['type' => 'ping']));
        $this->assertEquals('pong', json_decode($client->receive(), true)['type']);

        /**
         * Test for SUCCESS - the actor's session this connection was opened with ends
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $actorId . '/sessions/' . $session['id'], $adminHeaders);
        $this->assertEquals(204, $response['headers']['status-code']);
        $assertClosed($client);

        /**
         * Test for SUCCESS - the actor is no longer an impersonator
         */
        $session = $createSession();
        $client = $connect($session);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/impersonator', $adminHeaders, [
            'impersonator' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $assertClosed($client);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/impersonator', $adminHeaders, [
            'impersonator' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS - the actor is blocked
         */
        $session = $createSession();
        $client = $connect($session);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/status', $adminHeaders, [
            'status' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $assertClosed($client);
    }

    public function testImpersonationRequiresAllFactors(): void
    {
        $projectId = $this->getProject()['$id'];
        $password = 'password123';
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $client = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $targetId = Id::unique();
        $target = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $targetId,
            'email' => 'factors-target-' . $targetId . '@example.com',
            'password' => $password,
        ]);
        $this->assertSame(201, $target['headers']['status-code']);

        $actorId = Id::unique();
        $actorEmail = 'factors-actor-' . $actorId . '@example.com';
        $actor = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $actorId,
            'email' => $actorEmail,
            'password' => $password,
        ]);
        $this->assertSame(201, $actor['headers']['status-code']);

        $impersonator = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/impersonator', $server, [
            'impersonator' => true,
        ]);
        $this->assertSame(200, $impersonator['headers']['status-code']);

        $impersonate = function (array $headers) use ($targetId): array {
            $connection = $this->getWebsocket(['account'], [
                'origin' => 'http://localhost',
                'x-appwrite-impersonate-user-id' => $targetId,
                ...$headers,
            ]);

            return [$connection, \json_decode($connection->receive(), true)];
        };

        /**
         * Test for SUCCESS
         */
        $signIn = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $client, [
            'email' => $actorEmail,
            'password' => $password,
        ]);
        $this->assertSame(201, $signIn['headers']['status-code']);

        [$complete, $response] = $impersonate([
            'cookie' => 'a_session_' . $projectId . '=' . $signIn['cookies']['a_session_' . $projectId],
        ]);
        $this->assertSame('connected', $response['type']);
        $this->assertSame($targetId, $response['data']['user']['$id']);
        $complete->close();

        /**
         * Test for FAILURE
         */
        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/verification', $server, [
            'emailVerification' => true,
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/mfa', $server, [
            'mfa' => true,
        ]);
        $this->assertSame(200, $mfa['headers']['status-code']);

        $signIn = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $client, [
            'email' => $actorEmail,
            'password' => $password,
        ]);
        $this->assertSame(201, $signIn['headers']['status-code']);
        $cookie = 'a_session_' . $projectId . '=' . $signIn['cookies']['a_session_' . $projectId];

        $account = $this->client->call(Client::METHOD_GET, '/account', [...$client, 'cookie' => $cookie]);
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        [$pending, $response] = $impersonate(['cookie' => $cookie]);
        $this->assertSame('connected', $response['type']);
        $this->assertNull($response['data']['user'], 'A session missing a factor impersonated a user over realtime.');

        $name = $this->client->call(Client::METHOD_PATCH, '/users/' . $targetId . '/name', $server, [
            'name' => 'Factors ' . $targetId,
        ]);
        $this->assertSame(200, $name['headers']['status-code']);

        try {
            $frame = $pending->receive();
            $this->fail('A session missing a factor received the impersonated user\'s event: ' . $frame);
        } catch (TimeoutException) {
            // No event reached the connection
        }

        $pending->close();
    }

    public function testImpersonatedConnectionFollowsSessionExtension(): void
    {
        // Its own project: sessions here only last the 60s policy minimum.
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $adminHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $setDuration = function (int $seconds) use ($adminHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $adminHeaders, [
                'duration' => $seconds,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
        };

        $setDuration(60);

        $targetId = Id::unique();
        $target = $this->client->call(Client::METHOD_POST, '/users', $adminHeaders, [
            'userId' => $targetId,
            'email' => 'extension-target-' . $targetId . '@example.com',
            'password' => 'password123',
            'name' => 'Target',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);

        $actorId = Id::unique();
        $actor = $this->client->call(Client::METHOD_POST, '/users', $adminHeaders, [
            'userId' => $actorId,
            'email' => 'extension-actor-' . $actorId . '@example.com',
            'password' => 'password123',
            'name' => 'Actor',
        ]);
        $this->assertEquals(201, $actor['headers']['status-code']);

        $actor = $this->client->call(Client::METHOD_PATCH, '/users/' . $actorId . '/impersonator', $adminHeaders, [
            'impersonator' => true,
        ]);
        $this->assertEquals(200, $actor['headers']['status-code']);

        // Two sessions with the same 60s expiry: one is extended, the other shows when
        // that original expiry has passed.
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $actorId . '/sessions', $adminHeaders);
        $this->assertEquals(201, $session['headers']['status-code']);
        $reference = $this->client->call(Client::METHOD_POST, '/users/' . $actorId . '/sessions', $adminHeaders);
        $this->assertEquals(201, $reference['headers']['status-code']);

        $client = $this->getWebsocket(['account'], [
            'origin' => 'http://localhost',
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ], $projectId);
        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);
        $this->assertEquals($targetId, $response['data']['user']['$id']);

        $setDuration(3600);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/sessions/' . $session['body']['$id'], [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThan(\strtotime($reference['body']['expire']), \strtotime($response['body']['expire']));

        // Expiry fires no event; wait until the HTTP API refuses the unextended session.
        $this->assertEventually(function () use ($projectId, $reference) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'x-appwrite-project' => $projectId,
                'x-appwrite-session' => $reference['body']['secret'],
            ]);
            $this->assertEquals(401, $response['headers']['status-code']);
        }, 75_000, 500);

        /**
         * Test for SUCCESS - past the original expiry, the connection still gets the target's events
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $targetId . '/name', $adminHeaders, [
            'name' => 'Target ' . uniqid(),
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $event = $this->receiveUntilEvent($client, fn (array $message) => \in_array("users.{$targetId}.update.name", $message['data']['events'] ?? [], true));
        $this->assertEquals('event', $event['type']);

        $client->send(\json_encode(['type' => 'ping']));
        $this->assertEquals('pong', json_decode($client->receive(), true)['type']);
        $client->close();
    }

    public function testMessageRefusedAfterJwtExpiry(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'jwt-message@localhost.test';
        $password = 'password';

        $account = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ], [
            'duration' => 2,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $jwt = $response['body']['jwt'];

        // No channels, so no event can reach the connection and close it first: only
        // the inbound message below can find it expired.
        $client = $this->getWebsocket([], ['origin' => 'http://localhost', 'x-appwrite-jwt' => $jwt]);
        $this->assertEquals('connected', json_decode($client->receive(), true)['type']);

        /**
         * Test for SUCCESS - messages are answered while the JWT is valid
         */
        $client->send(\json_encode(['type' => 'ping']));
        $this->assertEquals('pong', json_decode($client->receive(), true)['type']);

        // Expiry fires no event; wait until the HTTP API refuses the JWT.
        $this->assertEventually(function () use ($projectId, $jwt) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'x-appwrite-project' => $projectId,
                'x-appwrite-jwt' => $jwt,
            ]);
            $this->assertEquals(401, $response['headers']['status-code']);
        });

        /**
         * Test for FAILURE - a message after expiry gets 401 instead of an answer, and the socket closes
         */
        $client->send(\json_encode(['type' => 'ping']));

        $frames = $this->receiveUntilClosed($client);
        $types = \array_map(fn (array $frame) => $frame['type'] ?? null, $frames);
        $this->assertNotContains('pong', $types);
        $last = \end($frames);
        $this->assertEquals('error', $last['type'] ?? null);
        $this->assertEquals(401, $last['data']['code'] ?? null);
    }

    public function testConnectionEndsWithJwt(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'jwt-expiry@localhost.test';
        $password = 'password';

        $account = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);
        $userId = $account['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId];

        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $cookie,
        ], [
            'duration' => 2,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $jwt = $response['body']['jwt'];

        $byJwt = $this->getWebsocket(['account'], ['origin' => 'http://localhost', 'x-appwrite-jwt' => $jwt]);
        $this->assertEquals('connected', json_decode($byJwt->receive(), true)['type']);
        $bySession = $this->getWebsocket(['account'], ['origin' => 'http://localhost', 'cookie' => $cookie]);
        $this->assertEquals('connected', json_decode($bySession->receive(), true)['type']);

        // Expiry fires no event; wait until the HTTP API refuses the JWT.
        $this->assertEventually(function () use ($projectId, $jwt) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'x-appwrite-project' => $projectId,
                'x-appwrite-jwt' => $jwt,
            ]);
            $this->assertEquals(401, $response['headers']['status-code']);
        });

        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $cookie,
        ], [
            'prefs' => ['key' => 'value'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS - the session behind the JWT is still valid, so its own connection stays
         */
        $event = $this->receiveUntilEvent($bySession, fn (array $message) => \in_array("users.{$userId}.update.prefs", $message['data']['events'] ?? [], true));
        $this->assertEquals('event', $event['type']);

        $bySession->send(\json_encode(['type' => 'ping']));
        $this->assertEquals('pong', json_decode($bySession->receive(), true)['type']);
        $bySession->close();

        /**
         * Test for FAILURE - the JWT connection gets nothing after expiry and is closed
         */
        $frames = $this->receiveUntilClosed($byJwt);
        $events = \array_merge(...\array_map(fn (array $frame) => $frame['data']['events'] ?? [], $frames));
        $this->assertNotContains("users.{$userId}.update.prefs", $events);
        $last = \end($frames);
        $this->assertEquals('error', $last['type'] ?? null);
        $this->assertEquals(401, $last['data']['code'] ?? null);
    }

    public function testChannelDatabase()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Database Create
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        /**
         * Test Collection Create
         */
        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $actorsId = $actors['body']['$id'];

        $name = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        /**
         * Test Document Create
         */
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);

        $documentId = $document['body']['$id'];
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.tables.' . $actorsId . '.rows.' . $documentId, $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.tables.' . $actorsId . '.rows', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Chris Evans', $response['data']['payload']['name']);

        /**
         * Test Document Update
         */
        $document = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans 2'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows.{$documentId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals('Chris Evans 2', $response['data']['payload']['name']);

        /**
         * Test Document Delete
         */
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Bradley Cooper'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $client->receive();

        $documentId = $document['body']['$id'];

        $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Bradley Cooper', $response['data']['payload']['name']);

        // test bulk create
        $documents = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'Scarlett Johansson',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        // Receive first document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // Receive second document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // test bulk update
        $response = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id'])),
                ]
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive second document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive third document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Test bulk delete
        $response = $this->client->call(Client::METHOD_DELETE, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive second document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive third document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // bulk upsert
        $this->client->call(Client::METHOD_PUT, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);

        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        $client->close();
    }

    public function testChannelDatabaseBulkOperationMultipleClient()
    {
        // user with api key will do operations and other valid users
        $user1 = $this->getUser(true);
        $user1Id = $user1['$id'];
        $session = $user1['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client1 = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client1->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);

        $user2 = $this->getUser(true);
        $user2Id = $user2['$id'];
        $session = $user2['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client2 = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client2->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);


        /**
         * Test Database Create
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        /**
         * Test Collection Create
         */
        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $actorsId = $actors['body']['$id'];

        $name = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // create
        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Any',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'Users',
                    '$permissions' => [
                        Permission::read(Role::users()),
                        Permission::update(Role::users()),
                        Permission::delete(Role::users()),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'User1',
                    '$permissions' => [
                        Permission::read(Role::user($user1Id)),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'User2',
                    '$permissions' => [
                        Permission::read(Role::user($user2Id)),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'User2',
                    '$permissions' => [
                        Permission::read(Role::user($user2Id)),
                    ],
                ]
            ],
        ]);

        // Receive and assert for client1 - should receive 3 individual document events
        for ($i = 0; $i < 3; $i++) {
            $response1 = json_decode($client1->receive(), true);
            $this->assertArrayHasKey('type', $response1);
            $this->assertArrayHasKey('data', $response1);
            $this->assertEquals('event', $response1['type']);
            $this->assertNotEmpty($response1['data']);
            $this->assertArrayHasKey('timestamp', $response1['data']);
            $this->assertCount(16, $response1['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response1['data']['payload']['$id']}.create", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.create", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response1['data']['events']);
            $this->assertContains("databases.*", $response1['data']['events']);
            $this->assertNotEmpty($response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']);
            $this->assertArrayHasKey('$id', $response1['data']['payload']);
            $this->assertArrayHasKey('name', $response1['data']['payload']);
            $this->assertArrayHasKey('$permissions', $response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']['$permissions']);
        }

        // Receive and assert for client2 - should receive 4 individual document events
        for ($i = 0; $i < 4; $i++) {
            $response2 = json_decode($client2->receive(), true);
            $this->assertArrayHasKey('type', $response2);
            $this->assertArrayHasKey('data', $response2);
            $this->assertEquals('event', $response2['type']);
            $this->assertNotEmpty($response2['data']);
            $this->assertArrayHasKey('timestamp', $response2['data']);
            $this->assertCount(16, $response2['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response2['data']['payload']['$id']}.create", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.create", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response2['data']['events']);
            $this->assertContains("databases.*", $response2['data']['events']);
            $this->assertNotEmpty($response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']);
            $this->assertArrayHasKey('$id', $response2['data']['payload']);
            $this->assertArrayHasKey('name', $response2['data']['payload']);
            $this->assertArrayHasKey('$permissions', $response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']['$permissions']);
        }


        // Perform bulk update(making it only accessible by user1)
        $response = $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$actorsId}/documents/", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::user($user1Id)),
                    Permission::update(Role::user($user1Id)),
                    Permission::delete(Role::user($user1Id)),
                ]
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive and assert for client1
        for ($i = 0; $i < 5; $i++) {
            $response1 = json_decode($client1->receive(), true);
            $this->assertArrayHasKey('type', $response1);
            $this->assertArrayHasKey('data', $response1);
            $this->assertEquals('event', $response1['type']);
            $this->assertNotEmpty($response1['data']);
            $this->assertArrayHasKey('timestamp', $response1['data']);
            $this->assertCount(16, $response1['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response1['data']['payload']['$id']}.update", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.*", $response1['data']['events']);
            $this->assertNotEmpty($response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']);
            $this->assertArrayHasKey('$id', $response1['data']['payload']);
            $this->assertEquals('Marvel Hero', $response1['data']['payload']['name']);
            $this->assertArrayHasKey('$permissions', $response1['data']['payload']);
        }

        // client2 shouldn't receive any event and lead to timeout
        try {
            json_decode($client2->receive(), true);
            $this->fail('Expected TimeoutException was not thrown.');
        } catch (Exception $e) {
            $this->assertInstanceOf(TimeoutException::class, $e);
        }

        // Perform bulk update(making it only accessible by user2)
        $response = $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$actorsId}/documents/", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::user($user2Id)),
                    Permission::update(Role::user($user2Id)),
                    Permission::delete(Role::user($user2Id)),
                ]
            ],
        ]);

        // Receive and assert for client2
        for ($i = 0; $i < 5; $i++) {
            $response2 = json_decode($client2->receive(), true);
            $this->assertArrayHasKey('type', $response2);
            $this->assertArrayHasKey('data', $response2);
            $this->assertEquals('event', $response2['type']);
            $this->assertNotEmpty($response2['data']);
            $this->assertArrayHasKey('timestamp', $response2['data']);
            $this->assertCount(16, $response2['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response2['data']['payload']['$id']}.update", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.*", $response2['data']['events']);
            $this->assertNotEmpty($response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']);
            $this->assertArrayHasKey('$id', $response2['data']['payload']);
            $this->assertEquals('Marvel Hero', $response2['data']['payload']['name']);
            $this->assertArrayHasKey('$permissions', $response2['data']['payload']);
        }

        // client1 shouldn't receive any event and lead to timeout
        try {
            json_decode($client1->receive(), true);
            $this->fail('Expected TimeoutException was not thrown.');
        } catch (Exception $e) {
            $this->assertInstanceOf(TimeoutException::class, $e);
        }

        // Updating the permission for both the users
        $response = $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$actorsId}/documents/", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::users()),
                    Permission::update(Role::users()),
                    Permission::delete(Role::users()),
                ]
            ],
        ]);
        // both user1 and user2 should receive the event
        for ($i = 0; $i < 5; $i++) {
            $response1 = json_decode($client1->receive(), true);
            $this->assertArrayHasKey('type', $response1);
            $this->assertArrayHasKey('data', $response1);
            $this->assertEquals('event', $response1['type']);
            $this->assertNotEmpty($response1['data']);
            $this->assertArrayHasKey('timestamp', $response1['data']);
            $this->assertCount(16, $response1['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response1['data']['payload']['$id']}.update", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response1['data']['events']);
            $this->assertContains("databases.*", $response1['data']['events']);
            $this->assertNotEmpty($response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']);
            $this->assertArrayHasKey('$id', $response1['data']['payload']);
            $this->assertEquals('Marvel Hero', $response1['data']['payload']['name']);
            $this->assertArrayHasKey('$permissions', $response1['data']['payload']);

            $response2 = json_decode($client2->receive(), true);
            $this->assertArrayHasKey('type', $response2);
            $this->assertArrayHasKey('data', $response2);
            $this->assertEquals('event', $response2['type']);
            $this->assertNotEmpty($response2['data']);
            $this->assertArrayHasKey('timestamp', $response2['data']);
            $this->assertCount(16, $response2['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response2['data']['payload']['$id']}.update", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response2['data']['events']);
            $this->assertContains("databases.*", $response2['data']['events']);
            $this->assertNotEmpty($response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']);
            $this->assertArrayHasKey('$id', $response2['data']['payload']);
            $this->assertEquals('Marvel Hero', $response2['data']['payload']['name']);
            $this->assertArrayHasKey('$permissions', $response2['data']['payload']);
        }

        // Perform bulk delete
        $response = $this->client->call(Client::METHOD_DELETE, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive and assert for client1
        for ($i = 0; $i < 5; $i++) {
            $response1 = json_decode($client1->receive(), true);
            $this->assertArrayHasKey('type', $response1);
            $this->assertArrayHasKey('data', $response1);
            $this->assertEquals('event', $response1['type']);
            $this->assertNotEmpty($response1['data']);
            $this->assertArrayHasKey('timestamp', $response1['data']);
            $this->assertCount(16, $response1['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response1['data']['payload']['$id']}.delete", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.delete", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.*.collections.*", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response1['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response1['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response1['data']['events']);
            $this->assertContains("databases.*", $response1['data']['events']);
            $this->assertNotEmpty($response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']);
            $this->assertArrayHasKey('$id', $response1['data']['payload']);
            $this->assertArrayHasKey('name', $response1['data']['payload']);
            $this->assertArrayHasKey('$permissions', $response1['data']['payload']);
            $this->assertIsArray($response1['data']['payload']['$permissions']);
        }

        // Receive and assert for client2
        for ($i = 0; $i < 5; $i++) {
            $response2 = json_decode($client2->receive(), true);
            $this->assertArrayHasKey('type', $response2);
            $this->assertArrayHasKey('data', $response2);
            $this->assertEquals('event', $response2['type']);
            $this->assertNotEmpty($response2['data']);
            $this->assertArrayHasKey('timestamp', $response2['data']);
            $this->assertCount(16, $response2['data']['channels']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response2['data']['payload']['$id']}.delete", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*.delete", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.*.collections.*", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*", $response2['data']['events']);
            $this->assertContains("databases.*.collections.{$actorsId}", $response2['data']['events']);
            $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response2['data']['events']);
            $this->assertContains("databases.*", $response2['data']['events']);
            $this->assertNotEmpty($response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']);
            $this->assertArrayHasKey('$id', $response2['data']['payload']);
            $this->assertArrayHasKey('name', $response2['data']['payload']);
            $this->assertArrayHasKey('$permissions', $response2['data']['payload']);
            $this->assertIsArray($response2['data']['payload']['$permissions']);
        }

        // bulk upsert
        $this->client->call(Client::METHOD_PUT, "/databases/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::user($user1Id)),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'Thor',
                    '$permissions' => [
                        Permission::read(Role::user($user2Id)),
                    ],
                ]
            ],
        ]);

        $response = json_decode($client1->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);

        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // client1 shouldnot receive more than 1 event
        try {
            json_decode(json_decode($client1->receive(), true));
            $this->fail('Expected TimeoutException was not thrown.');
        } catch (Exception $e) {
            $this->assertInstanceOf(TimeoutException::class, $e);
        }

        $response = json_decode($client2->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);

        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // client2 shouldnot receive more than 1 event
        try {
            json_decode(json_decode($client2->receive(), true));
            $this->fail('Expected TimeoutException was not thrown.');
        } catch (Exception $e) {
            $this->assertInstanceOf(TimeoutException::class, $e);
        }


        $client1->close();
        $client2->close();
    }

    public function testChannelDatabaseCollectionPermissions()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Database Create
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        /**
         * Test Collection Create
         */
        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);

        $actorsId = $actors['body']['$id'];

        $name = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        /**
         * Test Document Create
         */
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans'
            ],
            'permissions' => [],
        ]);

        $documentId = $document['body']['$id'];

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Chris Evans', $response['data']['payload']['name']);

        /**
         * Test Document Update
         */
        $document = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'name' => 'Chris Evans 2'
            ],
            'permissions' => [],
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals('Chris Evans 2', $response['data']['payload']['name']);

        /**
         * Test Document Delete
         */
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Bradley Cooper'
            ],
            'permissions' => [],
        ]);

        $documentId = $document['body']['$id'];

        $client->receive();

        $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$documentId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Bradley Cooper', $response['data']['payload']['name']);

        $client->close();
    }

    public function testChannelFiles()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['files'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);
        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Bucket Create
         */
        $bucket1 = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'bucketId' => Id::unique(),
            'name' => 'Bucket 1',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ]
        ]);

        $bucketId = $bucket1['body']['$id'];

        /**
         * Test File Create
         */
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $fileId = $file['body']['$id'];

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files", $response['data']['channels']);
        $this->assertContains('files.create', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.create", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.create", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.create", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*.create", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}.create", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.*.create", $response['data']['events']);
        $this->assertContains("buckets.*.files.*", $response['data']['events']);
        $this->assertContains("buckets.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $fileId = $file['body']['$id'];

        /**
         * Test File Update
         */
        $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files", $response['data']['channels']);
        $this->assertContains('files.update', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.update", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.update", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.update", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*.update", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}.update", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.*.update", $response['data']['events']);
        $this->assertContains("buckets.*.files.*", $response['data']['events']);
        $this->assertContains("buckets.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test File Delete
         */
        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('files', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files", $response['data']['channels']);
        $this->assertContains('files.delete', $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.delete", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.delete", $response['data']['channels']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}.delete", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*.delete", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}.files.*", $response['data']['events']);
        $this->assertContains("buckets.{$bucketId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}.delete", $response['data']['events']);
        $this->assertContains("buckets.*.files.{$fileId}", $response['data']['events']);
        $this->assertContains("buckets.*.files.*.delete", $response['data']['events']);
        $this->assertContains("buckets.*.files.*", $response['data']['events']);
        $this->assertContains("buckets.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testChannelExecutions()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(
            channels: ['executions'],
            headers: [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session
            ],
            timeout: 10
        );

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('executions', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Functions Create
         */
        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ], [
            'functionId' => Id::unique(),
            'name' => 'Test timeout execution',
            'execute' => ['users'],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 10,
        ]);

        $functionId = $function['body']['$id'] ?? '';

        $this->assertEquals(201, $function['headers']['status-code']);
        $this->assertNotEmpty($function['body']['$id']);

        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'code' => $this->packageFunction('timeout'),
            'activate' => true
        ]);

        $deploymentId = $deployment['body']['$id'] ?? '';

        $this->assertEquals(202, $deployment['headers']['status-code']);
        $this->assertNotEmpty($deployment['body']['$id']);

        // Poll until deployment is built
        $this->assertEventually(function () use ($function, $deploymentId) {
            $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $function['body']['$id'] . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals('ready', $deployment['body']['status'], \json_encode($deployment['body']));
        }, 240_000, 500);

        $response = $this->client->call(Client::METHOD_PATCH, '/functions/' . $functionId . '/deployments/' . $deploymentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), []);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id']
        ], $this->getHeaders()), [
            'async' => true
        ]);

        $this->assertEquals(202, $execution['headers']['status-code']);
        $this->assertNotEmpty($execution['body']['$id']);

        $executionId = $execution['body']['$id'];

        // The async execution first emits a `create` event, then a terminal `update`
        // once the runtime finishes. That `update` only arrives after worker pickup,
        // runtime cold start, and the function's execution timeout, so it can easily
        // exceed a single read timeout. Skip unrelated frames and wait generously for
        // each expected event instead of assuming they are the next two frames.
        $response = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("functions.{$functionId}.executions.{$executionId}.create", $message['data']['events'] ?? [], true)
        );
        $responseUpdate = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("functions.{$functionId}.executions.{$executionId}.update", $message['data']['events'] ?? [], true)
        );

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(8, $response['data']['channels']);
        $this->assertContains('console', $response['data']['channels']);
        $this->assertContains("projects.{$this->getProject()['$id']}", $response['data']['channels']);
        $this->assertContains('executions', $response['data']['channels']);
        $this->assertContains("executions.{$executionId}", $response['data']['channels']);
        $this->assertContains("functions.{$functionId}", $response['data']['channels']);
        $this->assertContains("functions.{$functionId}.executions.{$executionId}.create", $response['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.{$executionId}", $response['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.*.create", $response['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.*", $response['data']['events']);
        $this->assertContains("functions.{$functionId}", $response['data']['events']);
        $this->assertContains("functions.*.executions.{$executionId}.create", $response['data']['events']);
        $this->assertContains("functions.*.executions.{$executionId}", $response['data']['events']);
        $this->assertContains("functions.*.executions.*.create", $response['data']['events']);
        $this->assertContains("functions.*.executions.*", $response['data']['events']);
        $this->assertContains("functions.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertArrayHasKey('type', $responseUpdate);
        $this->assertArrayHasKey('data', $responseUpdate);
        $this->assertEquals('event', $responseUpdate['type']);
        $this->assertNotEmpty($responseUpdate['data']);
        $this->assertArrayHasKey('timestamp', $responseUpdate['data']);
        $this->assertCount(8, $responseUpdate['data']['channels']);
        $this->assertContains('console', $responseUpdate['data']['channels']);
        $this->assertContains("projects.{$this->getProject()['$id']}", $response['data']['channels']);
        $this->assertContains('executions', $responseUpdate['data']['channels']);
        $this->assertContains("executions.{$executionId}", $responseUpdate['data']['channels']);
        $this->assertContains("functions.{$functionId}", $responseUpdate['data']['channels']);
        $this->assertContains("functions.{$functionId}.executions.{$executionId}.update", $responseUpdate['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.{$executionId}", $responseUpdate['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.*.update", $responseUpdate['data']['events']);
        $this->assertContains("functions.{$functionId}.executions.*", $responseUpdate['data']['events']);
        $this->assertContains("functions.{$functionId}", $responseUpdate['data']['events']);
        $this->assertContains("functions.*.executions.{$executionId}.update", $responseUpdate['data']['events']);
        $this->assertContains("functions.*.executions.{$executionId}", $responseUpdate['data']['events']);
        $this->assertContains("functions.*.executions.*.update", $responseUpdate['data']['events']);
        $this->assertContains("functions.*.executions.*", $responseUpdate['data']['events']);
        $this->assertContains("functions.*", $responseUpdate['data']['events']);
        $this->assertNotEmpty($responseUpdate['data']['payload']);
        $this->assertArrayNotHasKey('logs', $responseUpdate['data']['payload']);
        $this->assertArrayNotHasKey('errors', $responseUpdate['data']['payload']);
        $this->assertContains($responseUpdate['data']['payload']['status'] ?? null, ['completed', 'failed']);

        // The worker publishes the update event before the executions queue
        // persists the terminal status, and delete rejects in-progress executions.
        $this->assertEventually(function () use ($functionId, $executionId) {
            $execution = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/executions/' . $executionId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertSame(200, $execution['headers']['status-code']);
            $this->assertContains($execution['body']['status'], ['completed', 'failed'], \json_encode($execution['body']));
        }, 60_000, 500);

        // The terminal `update` event is emitted as the final snapshot is queued; the
        // executions worker stores it up to a batch later. Until then the API still
        // reads the execution as ongoing and refuses the delete.
        $this->assertEventually(function () use ($functionId, $executionId) {
            $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId . '/executions/' . $executionId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
            $this->assertSame(204, $response['headers']['status-code']);
        }, 10_000, 250);

        $responseDelete = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("functions.{$functionId}.executions.{$executionId}.delete", $message['data']['events'] ?? [], true)
        );
        $this->assertSame($executionId, $responseDelete['data']['payload']['$id']);
        $this->assertArrayNotHasKey('logs', $responseDelete['data']['payload']);
        $this->assertArrayNotHasKey('errors', $responseDelete['data']['payload']);

        $client->close();

        // Cleanup : Delete function
        $response = $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], []);

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testChannelTeams(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['teams'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('teams', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Team Create
         */
        $team = $this->client->call(Client::METHOD_POST, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'teamId' => Id::unique(),
            'name' => 'Arsenal'
        ]);

        $teamId = $team['body']['$id'] ?? '';

        $this->assertEquals(201, $team['headers']['status-code']);
        $this->assertNotEmpty($team['body']['$id']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertContains('teams', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}", $response['data']['channels']);
        $this->assertContains('teams.create', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.create", $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.create", $response['data']['events']);
        $this->assertContains("teams.{$teamId}", $response['data']['events']);
        $this->assertContains("teams.*.create", $response['data']['events']);
        $this->assertContains("teams.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test Team Update
         */
        $team = $this->client->call(Client::METHOD_PUT, '/teams/' . $teamId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'name' => 'Manchester'
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertNotEmpty($team['body']['$id']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertContains('teams', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}", $response['data']['channels']);
        $this->assertContains('teams.update', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.update", $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.update", $response['data']['events']);
        $this->assertContains("teams.{$teamId}", $response['data']['events']);
        $this->assertContains("teams.*.update", $response['data']['events']);
        $this->assertContains("teams.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        /**
         * Test Team Update Prefs
         */
        $team = $this->client->call(Client::METHOD_PUT, '/teams/' . $teamId . '/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'prefs' => [
                'funcKey1' => 'funcValue1',
                'funcKey2' => 'funcValue2',
            ]
        ]);

        $this->assertEquals(200, $team['headers']['status-code']);
        $this->assertEquals('funcValue1', $team['body']['funcKey1']);
        $this->assertEquals('funcValue2', $team['body']['funcKey2']);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertContains('teams', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}", $response['data']['channels']);
        $this->assertContains('teams.update', $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.update", $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.update", $response['data']['events']);
        $this->assertContains("teams.{$teamId}.update.prefs", $response['data']['events']);
        $this->assertContains("teams.{$teamId}", $response['data']['events']);
        $this->assertContains("teams.*.update.prefs", $response['data']['events']);
        $this->assertContains("teams.*.update", $response['data']['events']);
        $this->assertContains("teams.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('funcValue1', $response['data']['payload']['funcKey1']);
        $this->assertEquals('funcValue2', $response['data']['payload']['funcKey2']);

        $client->close();
    }

    public function testChannelMemberships(): void
    {
        $data = $this->createTeam();
        $teamId = $data['teamId'];

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['memberships'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(1, $response['data']['channels']);
        $this->assertContains('memberships', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $membershipId = $response['body']['memberships'][0]['$id'];

        /**
         * Test Update Membership
         */
        $roles = ['admin', 'editor', 'uncle'];
        $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membershipId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'roles' => $roles
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(4, $response['data']['channels']);
        $this->assertContains('memberships', $response['data']['channels']);
        $this->assertContains("memberships.{$membershipId}", $response['data']['channels']);
        $this->assertContains('memberships.update', $response['data']['channels']);
        $this->assertContains("memberships.{$membershipId}.update", $response['data']['channels']);
        $this->assertContains("teams.{$teamId}.memberships.{$membershipId}.update", $response['data']['events']);
        $this->assertContains("teams.{$teamId}.memberships.{$membershipId}", $response['data']['events']);
        $this->assertContains("teams.{$teamId}.memberships.*.update", $response['data']['events']);
        $this->assertContains("teams.{$teamId}.memberships.*", $response['data']['events']);
        $this->assertContains("teams.{$teamId}", $response['data']['events']);
        $this->assertContains("teams.*.memberships.{$membershipId}.update", $response['data']['events']);
        $this->assertContains("teams.*.memberships.{$membershipId}", $response['data']['events']);
        $this->assertContains("teams.*.memberships.*.update", $response['data']['events']);
        $this->assertContains("teams.*.memberships.*", $response['data']['events']);
        $this->assertContains("teams.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $client->close();
    }

    public function testChannelMembershipsDelete(): void
    {
        $projectId = $this->getProject()['$id'];
        $adminHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $email = uniqid('', true) . getmypid() . bin2hex(random_bytes(4)) . '@localhost.test';
        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Realtime Target User',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        $client = $this->getWebsocket(['memberships'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);
        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);

        $team = $this->client->call(Client::METHOD_POST, '/teams', $adminHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Delete Team ' . uniqid(),
        ]);
        $this->assertEquals(201, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $adminHeaders, [
            'userId' => $userId,
            'roles' => ['member'],
        ]);
        $this->assertEquals(201, $membership['headers']['status-code']);
        $membershipId = $membership['body']['$id'];

        $createEvent = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("teams.{$teamId}.memberships.{$membershipId}.create", $message['data']['events'] ?? [], true)
        );
        $this->assertEquals('event', $createEvent['type']);
        $this->assertContains('memberships', $createEvent['data']['channels']);
        $this->assertContains("memberships.{$membershipId}", $createEvent['data']['channels']);
        $this->assertContains('memberships.create', $createEvent['data']['channels']);
        $this->assertContains("memberships.{$membershipId}.create", $createEvent['data']['channels']);
        $this->assertContains("teams.{$teamId}.memberships.{$membershipId}.create", $createEvent['data']['events']);
        $this->assertNotEmpty($createEvent['data']['payload']);

        $deleted = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId . '/memberships/' . $membershipId, $adminHeaders);
        $this->assertEquals(204, $deleted['headers']['status-code']);

        $deleteEvent = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("teams.{$teamId}.memberships.{$membershipId}.delete", $message['data']['events'] ?? [], true)
        );
        $this->assertEquals('event', $deleteEvent['type']);
        $this->assertContains('memberships', $deleteEvent['data']['channels']);
        $this->assertContains("memberships.{$membershipId}", $deleteEvent['data']['channels']);
        $this->assertContains('memberships.delete', $deleteEvent['data']['channels']);
        $this->assertContains("memberships.{$membershipId}.delete", $deleteEvent['data']['channels']);
        $this->assertContains("teams.{$teamId}.memberships.{$membershipId}.delete", $deleteEvent['data']['events']);
        $this->assertNotEmpty($deleteEvent['data']['payload']);

        $client->close();
    }

    /**
     * A membership event is addressed to the whole team, while the payload it carries is the
     * HTTP response rendered for the writing caller — here an API key, which sees the new
     * member's real id, name and email. The project's membership privacy policy must be
     * applied to the broadcast too, or a teammate learns what the read endpoints hide.
     */
    public function testChannelMembershipsPrivacy(): void
    {
        $projectId = $this->getProject()['$id'];
        $adminHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $privacy = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $adminHeaders, [
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);
        $this->assertEquals(200, $privacy['headers']['status-code']);

        $team = $this->client->call(Client::METHOD_POST, '/teams', $adminHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Realtime Privacy Team ' . uniqid(),
        ]);
        $this->assertEquals(201, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // The teammate who listens: an ordinary confirmed member with no elevated scope
        $teammate = $this->createRealtimeUser('Realtime Teammate');
        $client = $this->getWebsocket(['memberships'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $teammate['cookie'],
        ]);
        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);

        $teammateMembership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $adminHeaders, [
            'userId' => $teammate['$id'],
            'roles' => ['member'],
        ]);
        $this->assertEquals(201, $teammateMembership['headers']['status-code']);

        // Their connection re-resolves its roles on their own membership event, so it holds team:{teamId} from here on
        $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("teams.{$teamId}.memberships." . $teammateMembership['body']['$id'] . '.create', $message['data']['events'] ?? [], true)
        );

        $member = $this->createRealtimeUser('Realtime Private Member');
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $adminHeaders, [
            'userId' => $member['$id'],
            'roles' => ['member'],
        ]);
        $this->assertEquals(201, $membership['headers']['status-code']);
        $membershipId = $membership['body']['$id'];

        // The API key writing the membership sees the member's details, the team must not
        $this->assertEquals($member['$id'], $membership['body']['userId']);
        $this->assertEquals('Realtime Private Member', $membership['body']['userName']);
        $this->assertEquals($member['email'], $membership['body']['userEmail']);

        $createEvent = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("teams.{$teamId}.memberships.{$membershipId}.create", $message['data']['events'] ?? [], true)
        );

        $payload = $createEvent['data']['payload'];
        $this->assertArrayNotHasKey('userId', $payload);
        $this->assertArrayNotHasKey('userName', $payload);
        $this->assertArrayNotHasKey('userEmail', $payload);
        $this->assertArrayNotHasKey('userPhone', $payload);
        $this->assertArrayNotHasKey('mfa', $payload);
        $this->assertEquals($membershipId, $payload['$id']);
        $this->assertEquals($teamId, $payload['teamId']);
        $this->assertEquals(['member'], $payload['roles']);

        $roles = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membershipId, $adminHeaders, [
            'roles' => ['member', 'editor'],
        ]);
        $this->assertEquals(200, $roles['headers']['status-code']);

        $updateEvent = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['type'] ?? null) === 'event'
                && \in_array("teams.{$teamId}.memberships.{$membershipId}.update", $message['data']['events'] ?? [], true)
        );

        $payload = $updateEvent['data']['payload'];
        $this->assertArrayNotHasKey('userId', $payload);
        $this->assertArrayNotHasKey('userName', $payload);
        $this->assertArrayNotHasKey('userEmail', $payload);
        $this->assertEquals(['member', 'editor'], $payload['roles']);

        $client->close();
    }

    /**
     * Create a confirmed-capable user with a session, for membership realtime tests.
     *
     * @return array{'$id': string, email: string, cookie: string}
     */
    private function createRealtimeUser(string $name): array
    {
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $email = uniqid('', true) . getmypid() . bin2hex(random_bytes(4)) . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => $name,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        return [
            '$id' => $user['body']['$id'],
            'email' => $email,
            'cookie' => $session['cookies']['a_session_' . $projectId],
        ];
    }

    public function testChannelsTablesDB()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        /**
         * Create a shared TablesDB database using the /tablesdb API.
         * This database will then be accessed via both /databases and /tablesdb routes.
         */
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'TablesDB Cross API Realtime DB',
        ]);

        $databaseId = $database['body']['$id'];

        $this->assertEquals(201, $database['headers']['status-code']);

        /**
         * Legacy collection in the shared database (/databases API).
         */
        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Legacy Actors',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $collectionId = $collection['body']['$id'];

        $attribute = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $attribute['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            $this->assertEquals('available', $attribute['body']['status']);
        }, 30000, 250);

        /**
         * TablesDB table in the same database (/tablesdb API).
         */
        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $tableId = $table['body']['$id'];

        $column = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $column['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        /**
         * Two different clients subscribing via legacy (documents/collections)
         * and new (rows/tables) channels.
         */
        $clientLegacy = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $response = json_decode($clientLegacy->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertContains('documents', $response['data']['channels']);

        $clientTables = $this->getWebsocket(['rows', 'tables'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $response = json_decode($clientTables->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertContains('rows', $response['data']['channels']);

        /**
         * 1) Operation via legacy /databases API (document create).
         * Both clients should receive an event that includes both document-
         * style and row-style channels on the shared database.
         */
        $documentId = Id::unique();

        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $documentId,
            'data' => [
                'name' => 'Legacy Chris Evans',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $document['headers']['status-code']);

        $legacyEventForLegacyClient = json_decode($clientLegacy->receive(), true);
        $legacyEventForTablesClient = json_decode($clientTables->receive(), true);

        foreach ([$legacyEventForLegacyClient, $legacyEventForTablesClient] as $event) {
            $this->assertArrayHasKey('type', $event);
            $this->assertArrayHasKey('data', $event);
            $this->assertEquals('event', $event['type']);
            $this->assertNotEmpty($event['data']);
            $this->assertArrayHasKey('timestamp', $event['data']);

            $channels = $event['data']['channels'];

            // Legacy-style channels
            $this->assertContains('documents', $channels);
            $this->assertContains("databases.{$databaseId}.collections.{$collectionId}.documents", $channels);
            $this->assertContains("databases.{$databaseId}.collections.{$collectionId}.documents.{$documentId}", $channels);

            // New rows-style channels mirrored for legacy API
            $this->assertContains('rows', $channels);
            $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows", $channels);
            $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}", $channels);

            // TablesDB-prefixed channels should also be present for a tablesdb database
            $this->assertContains("tablesdb.{$databaseId}.tables.{$collectionId}.rows", $channels);
            $this->assertContains("tablesdb.{$databaseId}.tables.{$collectionId}.rows.{$documentId}", $channels);
        }

        /**
         * 2) Operation via /tablesdb API (row create).
         * Both clients should again receive an event that now also includes
         * the tablesdb-prefixed channels alongside the databases-prefixed ones.
         */
        $rowId = Id::unique();

        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'rowId' => $rowId,
            'data' => [
                'name' => 'Chris Evans',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $row['headers']['status-code']);

        $tablesEventForLegacyClient = json_decode($clientLegacy->receive(), true);
        $tablesEventForTablesClient = json_decode($clientTables->receive(), true);

        foreach ([$tablesEventForLegacyClient, $tablesEventForTablesClient] as $event) {
            $this->assertArrayHasKey('type', $event);
            $this->assertArrayHasKey('data', $event);
            $this->assertEquals('event', $event['type']);
            $this->assertNotEmpty($event['data']);
            $this->assertArrayHasKey('timestamp', $event['data']);

            $channels = $event['data']['channels'];

            // Core tablesdb row channels
            $this->assertContains('rows', $channels);
            $this->assertContains("tablesdb.{$databaseId}.tables.{$tableId}.rows", $channels);
            $this->assertContains("tablesdb.{$databaseId}.tables.{$tableId}.rows.{$rowId}", $channels);

            // Collections/legacy-style compatibility channels
            $this->assertContains('documents', $channels);
            $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows", $channels);
            $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows.{$rowId}", $channels);
            $this->assertContains("databases.{$databaseId}.collections.{$tableId}.documents", $channels);
            $this->assertContains("databases.{$databaseId}.collections.{$tableId}.documents.{$rowId}", $channels);

            $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows.{$rowId}.create", $event['data']['events']);
            $this->assertNotEmpty($event['data']['payload']);
            $this->assertEquals('Chris Evans', $event['data']['payload']['name']);
        }

        /**
         * 3) Legacy database accessed via /tablesdb routes.
         * A database created via /databases but operated on via /tablesdb
         * should also expose both legacy and tablesdb-prefixed channels.
         */
        $legacyDatabase = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Legacy DB via TablesDB Route',
        ]);

        $this->assertEquals(201, $legacyDatabase['headers']['status-code']);

        $legacyDatabaseId = $legacyDatabase['body']['$id'];

        $legacyTable = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $legacyDatabaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Legacy Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $legacyTableId = $legacyTable['body']['$id'];

        $legacyColumn = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $legacyDatabaseId . '/tables/' . $legacyTableId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $legacyColumn['headers']['status-code']);

        $this->assertEventually(function () use ($legacyDatabaseId, $legacyTableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $legacyDatabaseId . '/tables/' . $legacyTableId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        $legacyRowId = Id::unique();

        $legacyRow = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $legacyDatabaseId . '/tables/' . $legacyTableId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'rowId' => $legacyRowId,
            'data' => [
                'name' => 'Legacy Tables Route',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $legacyRow['headers']['status-code']);

        $legacyTablesEventForLegacyClient = json_decode($clientLegacy->receive(), true);
        $legacyTablesEventForTablesClient = json_decode($clientTables->receive(), true);

        foreach ([$legacyTablesEventForLegacyClient, $legacyTablesEventForTablesClient] as $event) {
            $this->assertArrayHasKey('type', $event);
            $this->assertArrayHasKey('data', $event);
            $this->assertEquals('event', $event['type']);
            $this->assertNotEmpty($event['data']);
            $this->assertArrayHasKey('timestamp', $event['data']);

            $channels = $event['data']['channels'];
            $events = $event['data']['events'];
            $this->assertIsList($channels);
            $this->assertIsList($events);

            // Core tablesdb row channels for legacy db accessed via tablesdb
            $this->assertContains('rows', $channels);
            $this->assertContains("tablesdb.{$legacyDatabaseId}.tables.{$legacyTableId}.rows", $channels);
            $this->assertContains("tablesdb.{$legacyDatabaseId}.tables.{$legacyTableId}.rows.{$legacyRowId}", $channels);

            // Legacy compatibility channels must also exist
            $this->assertContains('documents', $channels);
            $this->assertContains("databases.{$legacyDatabaseId}.tables.{$legacyTableId}.rows", $channels);
            $this->assertContains("databases.{$legacyDatabaseId}.tables.{$legacyTableId}.rows.{$legacyRowId}", $channels);
            $this->assertContains("databases.{$legacyDatabaseId}.collections.{$legacyTableId}.documents", $channels);
            $this->assertContains("databases.{$legacyDatabaseId}.collections.{$legacyTableId}.documents.{$legacyRowId}", $channels);
        }

        $clientLegacy->close();
        $clientTables->close();
    }

    public function testChannelTablesDBRowUpdate()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        /**
         * Create a tablesdb database + table + column + row.
         */
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Row Update DB',
        ]);

        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Assembly',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $table['headers']['status-code']);
        $tableId = $table['body']['$id'];

        $column = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $column['headers']['status-code']);

        $this->assertEventually(function () use ($databaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        // Seed a row so we can listen to its update
        $rowId = Id::unique();

        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'rowId' => $rowId,
            'data' => [
                'name' => 'Initial Name',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $row['headers']['status-code']);

        /**
         * Subscribe to a specific row channel using both legacy and tablesdb-style prefixes.
         * This mimics a client subscribing to a concrete "resource" channel and
         * expecting a single event list for updates.
         */
        $client = $this->getWebsocket([
            "databases.{$databaseId}.tables.{$tableId}.rows.{$rowId}",
            "tablesdb.{$databaseId}.tables.{$tableId}.rows.{$rowId}",
        ], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        // The row seed above fires an async .create broadcast on the channels just
        // subscribed to, and its fanout can land on this connection before the
        // connected frame is written. Skip event frames until the handshake; any
        // other frame type falls through to the assertions below.
        $response = null;
        $deadline = \time() + 10;
        while (\time() < $deadline) {
            $frame = json_decode($client->receive(), true);
            if (($frame['type'] ?? '') === 'event') {
                continue;
            }
            $response = $frame;
            break;
        }

        $this->assertNotNull($response, 'Timed out waiting for the connected frame');
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertIsList($response['data']['channels']);

        /**
         * Trigger a row update via the dedicated /tablesdb row update endpoint.
         * Event label: databases.[databaseId].tables.[tableId].rows.[rowId].update
         * Our Event + Realtime logic should enrich this to include:
         * - databases.{dbId}.tables.{tableId}.rows.{rowId}.update
         * - tablesdb.{dbId}.tables.{tableId}.rows.{rowId}.update
         */
        $update = $this->client->call(Client::METHOD_PATCH, '/tablesdb/' . $databaseId . '/tables/' . $tableId . '/rows/' . $rowId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'data' => [
                'name' => 'Updated Name',
            ],
        ]);

        $this->assertEquals(200, $update['headers']['status-code']);

        // Drain WebSocket messages until the .update event arrives.
        // Earlier events (e.g. a late-arriving .create from the row seed above) are skipped.
        $updateEvent = "tablesdb.{$databaseId}.tables.{$tableId}.rows.{$rowId}.update";
        $event = null;
        $deadline = \time() + 10;
        while (\time() < $deadline) {
            $raw = $client->receive();
            $msg = json_decode($raw, true);
            if (($msg['type'] ?? '') === 'event' && \in_array($updateEvent, $msg['data']['events'] ?? [])) {
                $event = $msg;
                break;
            }
        }

        $this->assertNotNull($event, 'Timed out waiting for the row update event');
        $this->assertArrayHasKey('type', $event);
        $this->assertArrayHasKey('data', $event);
        $this->assertEquals('event', $event['type']);
        $this->assertNotEmpty($event['data']);
        $this->assertArrayHasKey('timestamp', $event['data']);

        $channels = $event['data']['channels'];
        $events = $event['data']['events'];

        // Ensure channels and events are list-type arrays
        $this->assertIsList($channels);
        $this->assertIsList($events);

        // Legacy + tablesdb row channels must be present
        $this->assertContains('rows', $channels);
        $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows", $channels);
        $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows.{$rowId}", $channels);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$tableId}.rows", $channels);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$tableId}.rows.{$rowId}", $channels);

        // Both databases.* and tablesdb.* update events should be emitted
        $this->assertContains("databases.{$databaseId}.tables.{$tableId}.rows.{$rowId}.update", $events);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$tableId}.rows.{$rowId}.update", $events);

        $this->assertNotEmpty($event['data']['payload']);
        $this->assertEquals('Updated Name', $event['data']['payload']['name']);

        $client->close();
    }

    public function testChannelDatabaseTransaction()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $reader = $this->createRealtimeUser('Transaction Reader');
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ], null, null, 10);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('connected', $response['type']);

        /**
         * Setup Database and Collection
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Transactions DB',
        ]);

        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
                Permission::read(Role::user($reader['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        /**
         * Test Transaction Create with Single Document
         */
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 3600  // 1 hour
        ]);

        $this->assertEquals(201, $transaction['headers']['status-code'], 'Failed to create transaction: ' . json_encode($transaction['body']));
        $this->assertNotEmpty($transaction['body']['$id']);

        $transactionId = $transaction['body']['$id'];
        $documentId = Id::unique();

        $operationsResponse = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId,
                    'action' => 'create',
                    'data' => [
                        'name' => 'Transaction Document',
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                    ],
                ]
            ]
        ]);

        $this->assertEquals(201, $operationsResponse['headers']['status-code'], 'Failed to add operations: ' . json_encode($operationsResponse['body']));

        // Commit transaction
        $commitResponse = $this->client->call(Client::METHOD_PATCH, '/tablesdb/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'commit' => true
        ]);

        $this->assertEquals(200, $commitResponse['headers']['status-code'], 'Failed to commit transaction: ' . json_encode($commitResponse['body']));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}.create", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Transaction Document', $response['data']['payload']['name']);

        /**
         * Test Transaction Update
         */
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 3600
        ]);

        $transactionId = $transaction['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/tablesdb/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId,
                    'action' => 'update',
                    'data' => [
                        'name' => 'Updated Transaction Document',
                    ],
                ]
            ]
        ]);

        $this->client->call(Client::METHOD_PATCH, '/tablesdb/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'commit' => true
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}.update", $response['data']['events']);
        $this->assertEquals('Updated Transaction Document', $response['data']['payload']['name']);

        /**
         * Test Transaction Delete
         */
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 3600
        ]);

        $transactionId = $transaction['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/tablesdb/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId,
                    'action' => 'delete',
                ]
            ]
        ]);

        $this->client->call(Client::METHOD_PATCH, '/tablesdb/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'commit' => true
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}.delete", $response['data']['events']);

        $client->close();

        // The original user can create but has no collection read permission.
        // Subscribe as the separate reader before committing a document that grants the writer only its deletion.
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $reader['cookie'],
        ], null, null, 10);
        $connected = json_decode($client->receive(), true);
        $this->assertSame('connected', $connected['type']);
        $writerHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ] + $this->getHeaders();
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', $writerHeaders);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $transactionId = $transaction['body']['$id'];
        $documentId = Id::unique();
        $documents = "/databases/{$databaseId}/collections/{$collectionId}/documents";
        $staged = $this->client->call(Client::METHOD_POST, $documents, $writerHeaders, [
            'transactionId' => $transactionId,
            'documentId' => $documentId,
            'data' => ['name' => 'Write only'],
            'permissions' => [Permission::delete(Role::user($user['$id']))],
        ]);
        $this->assertSame(201, $staged['headers']['status-code']);
        $committed = $this->client->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$transactionId}", $writerHeaders, ['commit' => true]);
        $this->assertSame(200, $committed['headers']['status-code']);
        $this->assertSame('committed', $committed['body']['status']);
        $denied = $this->client->call(Client::METHOD_GET, "{$documents}/{$documentId}", $writerHeaders);
        $this->assertSame(404, $denied['headers']['status-code']);

        $event = json_decode($client->receive(), true);
        $this->assertSame('event', $event['type']);
        $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}.create", $event['data']['events']);
        $this->assertSame($documentId, $event['data']['payload']['$id']);
        $this->assertSame('Write only', $event['data']['payload']['name']);

        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', $writerHeaders);
        $this->assertSame(201, $transaction['headers']['status-code']);
        $transactionId = $transaction['body']['$id'];
        // Only a reader finds the document to stage its deletion, so a server does it for the writer.
        $staged = $this->client->call(Client::METHOD_DELETE, "{$documents}/{$documentId}", [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], ['transactionId' => $transactionId]);
        $this->assertSame(204, $staged['headers']['status-code']);
        $committed = $this->client->call(Client::METHOD_PATCH, "/tablesdb/transactions/{$transactionId}", $writerHeaders, ['commit' => true]);
        $this->assertSame(200, $committed['headers']['status-code']);
        $this->assertSame('committed', $committed['body']['status']);

        $event = json_decode($client->receive(), true);
        $this->assertSame('event', $event['type']);
        $this->assertContains("databases.{$databaseId}.tables.{$collectionId}.rows.{$documentId}.delete", $event['data']['events']);
        $this->assertSame($documentId, $event['data']['payload']['$id']);
        $this->assertSame('Write only', $event['data']['payload']['name']);

        $client->close();
    }

    public function testChannelMirrorEventsAcrossDatabasesAndTablesdb(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        /**
         * Case 1: Trigger event through /databases route and verify both
         * legacy collections/documents and tables/rows events are generated.
         */
        $legacyDatabase = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Mirror Legacy DB',
        ]);
        $this->assertEquals(201, $legacyDatabase['headers']['status-code']);
        $legacyDatabaseId = $legacyDatabase['body']['$id'];

        $legacyCollection = $this->client->call(Client::METHOD_POST, '/databases/' . $legacyDatabaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Legacy Collection',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $legacyCollectionId = $legacyCollection['body']['$id'];

        $attribute = $this->client->call(Client::METHOD_POST, '/databases/' . $legacyDatabaseId . '/collections/' . $legacyCollectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);
        $this->assertEquals(202, $attribute['headers']['status-code']);

        $this->assertEventually(function () use ($legacyDatabaseId, $legacyCollectionId) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $legacyDatabaseId . '/collections/' . $legacyCollectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            $this->assertEquals('available', $attribute['body']['status']);
        }, 30000, 250);

        $legacyClient = $this->getWebsocket([
            "databases.{$legacyDatabaseId}.collections.{$legacyCollectionId}.documents",
            "databases.{$legacyDatabaseId}.tables.{$legacyCollectionId}.rows",
        ], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, null, 10);

        $connected = json_decode($legacyClient->receive(), true);
        $this->assertEquals('connected', $connected['type']);

        $legacyDocumentId = Id::unique();
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $legacyDatabaseId . '/collections/' . $legacyCollectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'documentId' => $legacyDocumentId,
            'data' => [
                'name' => 'legacy-route-create',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        $legacyEvent = json_decode($legacyClient->receive(), true);
        $this->assertEquals('event', $legacyEvent['type']);
        $this->assertContains(
            "databases.{$legacyDatabaseId}.collections.{$legacyCollectionId}.documents.{$legacyDocumentId}.create",
            $legacyEvent['data']['events']
        );
        $this->assertContains(
            "databases.{$legacyDatabaseId}.tables.{$legacyCollectionId}.rows.{$legacyDocumentId}.create",
            $legacyEvent['data']['events']
        );
        $legacyClient->close();

        /**
         * Case 2: Trigger event through /tablesdb route and verify both
         * tables/rows and legacy collections/documents events are generated.
         */
        $tablesDatabase = $this->client->call(Client::METHOD_POST, '/tablesdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'databaseId' => Id::unique(),
            'name' => 'Mirror TablesDB',
        ]);
        $this->assertEquals(201, $tablesDatabase['headers']['status-code']);
        $tablesDatabaseId = $tablesDatabase['body']['$id'];

        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $tablesDatabaseId . '/tables', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'tableId' => Id::unique(),
            'name' => 'Mirror Table',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $table['headers']['status-code']);
        $tableId = $table['body']['$id'];

        $column = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $tablesDatabaseId . '/tables/' . $tableId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);
        $this->assertEquals(202, $column['headers']['status-code']);

        $this->assertEventually(function () use ($tablesDatabaseId, $tableId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $tablesDatabaseId . '/tables/' . $tableId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $this->getHeaders()));

            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        $tablesClient = $this->getWebsocket([
            "databases.{$tablesDatabaseId}.tables.{$tableId}.rows",
            "databases.{$tablesDatabaseId}.collections.{$tableId}.documents",
        ], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, null, 10);

        $connected = json_decode($tablesClient->receive(), true);
        $this->assertEquals('connected', $connected['type']);

        $rowId = Id::unique();
        $row = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $tablesDatabaseId . '/tables/' . $tableId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'rowId' => $rowId,
            'data' => [
                'name' => 'tablesdb-route-create',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $row['headers']['status-code']);

        $tablesEvent = json_decode($tablesClient->receive(), true);
        $this->assertEquals('event', $tablesEvent['type']);
        $this->assertContains(
            "databases.{$tablesDatabaseId}.tables.{$tableId}.rows.{$rowId}.create",
            $tablesEvent['data']['events']
        );
        $this->assertContains(
            "databases.{$tablesDatabaseId}.collections.{$tableId}.documents.{$rowId}.create",
            $tablesEvent['data']['events']
        );
        $tablesClient->close();

        /**
         * Case 3: Trigger event through /documentsdb route and verify only
         * documentsdb events are generated (no databases/tablesdb mirrors).
         */
        $documentsDatabase = $this->client->call(Client::METHOD_POST, '/documentsdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Mirror DocumentsDB',
        ]);
        $this->assertEquals(201, $documentsDatabase['headers']['status-code']);
        $documentsDatabaseId = $documentsDatabase['body']['$id'];

        $documentsCollection = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $documentsDatabaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Mirror Documents Collection',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $this->assertEquals(201, $documentsCollection['headers']['status-code']);
        $documentsCollectionId = $documentsCollection['body']['$id'];

        $documentsClient = $this->getWebsocket([
            "documentsdb.{$documentsDatabaseId}.collections.{$documentsCollectionId}.documents",
            'documents',
        ], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, null, 10);

        $connected = json_decode($documentsClient->receive(), true);
        $this->assertEquals('connected', $connected['type']);

        $documentsDocumentId = Id::unique();
        $documentsDocument = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $documentsDatabaseId . '/collections/' . $documentsCollectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], $this->getHeaders()), [
            'documentId' => $documentsDocumentId,
            'data' => [
                'name' => 'documentsdb-route-create',
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $documentsDocument['headers']['status-code']);

        $documentsEvent = json_decode($documentsClient->receive(), true);
        $this->assertEquals('event', $documentsEvent['type']);
        $this->assertContains(
            "documentsdb.{$documentsDatabaseId}.collections.{$documentsCollectionId}.documents.{$documentsDocumentId}.create",
            $documentsEvent['data']['events']
        );
        $this->assertEmpty(
            array_filter(
                $documentsEvent['data']['events'],
                fn (string $event) => \str_starts_with($event, 'databases.') || \str_starts_with($event, 'tablesdb.')
            )
        );
        $documentsClient->close();
    }

    public function testChannelDatabaseTransactionMultipleOperations()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);

        /**
         * Setup Database and Collection
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Multi-Op DB',
        ]);

        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        /**
         * Test Multiple Operations in Single Transaction
         */
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 3600
        ]);

        $transactionId = $transaction['body']['$id'];
        $documentId1 = Id::unique();
        $documentId2 = Id::unique();
        $documentId3 = Id::unique();

        $this->client->call(Client::METHOD_POST, '/tablesdb/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId1,
                    'action' => 'create',
                    'data' => [
                        'name' => 'Doc 1',
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                    ],
                ],
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId2,
                    'action' => 'create',
                    'data' => [
                        'name' => 'Doc 2',
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                    ],
                ],
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId3,
                    'action' => 'create',
                    'data' => [
                        'name' => 'Doc 3',
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                    ],
                ]
            ]
        ]);

        $this->client->call(Client::METHOD_PATCH, '/tablesdb/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'commit' => true
        ]);

        // Should receive 3 events, one for each document
        $response1 = json_decode($client->receive(), true);
        $response2 = json_decode($client->receive(), true);
        $response3 = json_decode($client->receive(), true);

        $this->assertEquals('event', $response1['type']);
        $this->assertEquals('event', $response2['type']);
        $this->assertEquals('event', $response3['type']);

        $receivedDocIds = [
            $response1['data']['payload']['$id'],
            $response2['data']['payload']['$id'],
            $response3['data']['payload']['$id'],
        ];

        $this->assertContains($documentId1, $receivedDocIds);
        $this->assertContains($documentId2, $receivedDocIds);
        $this->assertContains($documentId3, $receivedDocIds);

        $client->close();
    }

    public function testChannelDatabaseTransactionRollback()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);

        /**
         * Setup Database and Collection
         */
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Rollback DB',
        ]);

        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        /**
         * Test Transaction Rollback - Should NOT trigger realtime events
         */
        $transaction = $this->client->call(Client::METHOD_POST, '/tablesdb/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'ttl' => 3600
        ]);

        $transactionId = $transaction['body']['$id'];
        $documentId = Id::unique();

        $this->client->call(Client::METHOD_POST, '/tablesdb/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'tableId' => $collectionId,
                    'rowId' => $documentId,
                    'action' => 'create',
                    'data' => ['name' => 'Rollback Document'],
                ]
            ]
        ]);

        // Rollback transaction
        $this->client->call(Client::METHOD_PATCH, '/tablesdb/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rollback' => true
        ]);

        // Wait a bit to ensure no event is received
        sleep(1);

        try {
            $client->receive();
            $this->fail('Should not receive any event after rollback');
        } catch (TimeoutException $e) {
            // Expected - no event should be triggered
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    public function testRelationshipPayloadHidesRelatedDoc()
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('connected', $response['type']);

        // Create database
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'db-rel'
        ]);
        $databaseId = $database['body']['$id'];

        $level1 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'level1',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level1Id = $level1['body']['$id'];

        $level2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'level2',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level2Id = $level2['body']['$id'];

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/string", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/attributes/string", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->assertEventually(function () use ($databaseId, $level2Id) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level2Id . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // two-way one-to-one relationship from level1 to level2
        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/relationship", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'relatedCollectionId' => $level2Id,
            'type' => 'oneToOne',
            'twoWay' => true,
            'key' => 'level2Ref',
            'onDelete' => 'cascade',
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/level2Ref', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $doc2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => ['name' => 'L2'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $doc2Id = $doc2['body']['$id'];

        $doc1 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => ['name' => 'L1'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $doc1Id = $doc1['body']['$id'];

        json_decode($client->receive(), true);

        $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$level1Id}/documents/{$doc1Id}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'level2Ref' => $doc2Id,
            ],
        ]);

        // payload should not contain the relationship attribute 'level2Ref'
        $event = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $event);
        $this->assertEquals('event', $event['type']);
        $this->assertArrayHasKey('data', $event);
        $this->assertNotEmpty($event['data']);
        $this->assertArrayHasKey('payload', $event['data']);
        $this->assertArrayHasKey('$id', $event['data']['payload']);
        $this->assertEquals($doc1Id, $event['data']['payload']['$id']);
        $this->assertArrayNotHasKey('level2Ref', $event['data']['payload']);

        $client->close();
    }

    public function testCreateRelationshipPayloadAlignsWithUpdate()
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => ID::unique(),
            'name' => 'db-rel-create',
        ]);
        $databaseId = $database['body']['$id'];

        $level1 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", $headers, [
            'collectionId' => ID::unique(),
            'name' => 'level1',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level1Id = $level1['body']['$id'];

        $level2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", $headers, [
            'collectionId' => ID::unique(),
            'name' => 'level2',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level2Id = $level2['body']['$id'];

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/string", $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/attributes/string", $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/name', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->assertEventually(function () use ($databaseId, $level2Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level2Id . '/attributes/name', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/relationship", $headers, [
            'relatedCollectionId' => $level2Id,
            'type' => 'oneToOne',
            'twoWay' => true,
            'key' => 'level2Ref',
            'onDelete' => 'cascade',
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/level2Ref', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $doc2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => ID::unique(),
            'data' => ['name' => 'L2'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $doc2Id = $doc2['body']['$id'];

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('connected', $response['type']);

        $doc1 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => ID::unique(),
            'data' => [
                'name' => 'L1',
                'level2Ref' => $doc2Id,
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $doc1['headers']['status-code']);
        $doc1Id = $doc1['body']['$id'];
        $this->assertArrayHasKey('level2Ref', $doc1['body']);

        $event = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['data']['payload']['$id'] ?? null) === $doc1Id
                && \in_array("databases.{$databaseId}.collections.{$level1Id}.documents.{$doc1Id}.create", $message['data']['events'] ?? [], true),
            timeoutMs: 10000
        );

        $this->assertEquals('event', $event['type']);
        $this->assertArrayHasKey('payload', $event['data']);
        $this->assertEquals($doc1Id, $event['data']['payload']['$id']);
        $this->assertEquals('L1', $event['data']['payload']['name']);
        $this->assertArrayNotHasKey('level2Ref', $event['data']['payload']);

        $client->close();
    }

    public function testTransactionCommitRelationshipPayloadAlignsWithUpdate()
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => ID::unique(),
            'name' => 'db-rel-txn',
        ]);
        $databaseId = $database['body']['$id'];

        $level1 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", $headers, [
            'collectionId' => ID::unique(),
            'name' => 'level1',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level1Id = $level1['body']['$id'];

        $level2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections", $headers, [
            'collectionId' => ID::unique(),
            'name' => 'level2',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
            'documentSecurity' => true,
        ]);
        $level2Id = $level2['body']['$id'];

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/string", $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/attributes/string", $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/name', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->assertEventually(function () use ($databaseId, $level2Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level2Id . '/attributes/name', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level1Id}/attributes/relationship", $headers, [
            'relatedCollectionId' => $level2Id,
            'type' => 'oneToOne',
            'twoWay' => true,
            'key' => 'level2Ref',
            'onDelete' => 'cascade',
        ]);

        $this->assertEventually(function () use ($databaseId, $level1Id, $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $level1Id . '/attributes/level2Ref', $headers);
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $doc2 = $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$level2Id}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => ID::unique(),
            'data' => ['name' => 'L2'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $doc2Id = $doc2['body']['$id'];
        $doc1Id = ID::unique();

        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertEquals('connected', $response['type']);

        $transaction = $this->client->call(Client::METHOD_POST, '/databases/transactions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'ttl' => 3600,
        ]);
        $this->assertEquals(201, $transaction['headers']['status-code']);
        $transactionId = $transaction['body']['$id'];

        $operationsResponse = $this->client->call(Client::METHOD_POST, '/databases/transactions/' . $transactionId . '/operations', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'operations' => [
                [
                    'databaseId' => $databaseId,
                    'collectionId' => $level1Id,
                    'documentId' => $doc1Id,
                    'action' => 'create',
                    'data' => [
                        'name' => 'L1',
                        'level2Ref' => $doc2Id,
                        '$permissions' => [
                            Permission::read(Role::any()),
                            Permission::update(Role::any()),
                            Permission::delete(Role::any()),
                        ],
                    ],
                ],
            ],
        ]);
        $this->assertEquals(201, $operationsResponse['headers']['status-code']);

        $commitResponse = $this->client->call(Client::METHOD_PATCH, '/databases/transactions/' . $transactionId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'commit' => true,
        ]);
        $this->assertEquals(200, $commitResponse['headers']['status-code']);

        $event = $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => ($message['data']['payload']['$id'] ?? null) === $doc1Id
                && \in_array("databases.{$databaseId}.collections.{$level1Id}.documents.{$doc1Id}.create", $message['data']['events'] ?? [], true),
            timeoutMs: 10000
        );

        $this->assertEquals('event', $event['type']);
        $this->assertArrayHasKey('payload', $event['data']);
        $this->assertEquals($doc1Id, $event['data']['payload']['$id']);
        $this->assertEquals('L1', $event['data']['payload']['name']);
        $this->assertArrayNotHasKey('level2Ref', $event['data']['payload']);

        $client->close();
    }

    public function testChannelDatabaseRelationshipDelete(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Relationship Delete DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collections = [];
        foreach (['parent', 'child'] as $side) {
            $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $headers, [
                'collectionId' => Id::unique(),
                'name' => $side,
                'permissions' => [Permission::create(Role::any())],
                'documentSecurity' => true,
            ]);
            $collections[$side] = $collection['body']['$id'];
        }

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/attributes/string', $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collections, $headers) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/attributes/name', $headers);
            $this->assertEquals('available', $attribute['body']['status']);
        }, 30000, 250);

        /**
         * Test for SUCCESS
         *
         * Every successful delete notifies the surviving side, whatever onDelete is.
         */
        $cases = [
            ['type' => 'oneToMany', 'onDelete' => 'setNull', 'deleted' => 'child'],
            ['type' => 'oneToMany', 'onDelete' => 'restrict', 'deleted' => 'child'],
            ['type' => 'oneToMany', 'onDelete' => 'cascade', 'deleted' => 'child'],
            ['type' => 'oneToOne', 'onDelete' => 'setNull', 'deleted' => 'parent'],
            ['type' => 'manyToOne', 'onDelete' => 'restrict', 'deleted' => 'parent'],
            ['type' => 'manyToMany', 'onDelete' => 'cascade', 'deleted' => 'child'],
        ];

        foreach ($cases as $index => $case) {
            $key = 'children' . $index;
            $twoWayKey = 'parent' . $index;

            $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/attributes/relationship', $headers, [
                'relatedCollectionId' => $collections['child'],
                'type' => $case['type'],
                'twoWay' => true,
                'key' => $key,
                'twoWayKey' => $twoWayKey,
                'onDelete' => $case['onDelete'],
            ]);

            $this->assertEventually(function () use ($databaseId, $collections, $headers, $key) {
                $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/attributes/' . $key, $headers);
                $this->assertEquals('available', $attribute['body']['status']);
            }, 30000, 250);

            $permissions = [
                Permission::read(Role::any()),
                Permission::delete(Role::any()),
            ];

            $child = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/documents', $headers, [
                'documentId' => Id::unique(),
                'data' => ['name' => 'child'],
                'permissions' => $permissions,
            ]);
            $childId = $child['body']['$id'];

            $parent = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/documents', $headers, [
                'documentId' => Id::unique(),
                'data' => [$key => \in_array($case['type'], ['oneToMany', 'manyToMany']) ? [$childId] : $childId],
                'permissions' => $permissions,
            ]);
            $this->assertEquals(201, $parent['headers']['status-code']);

            $ids = ['parent' => $parent['body']['$id'], 'child' => $childId];
            $survivor = $case['deleted'] === 'child' ? 'parent' : 'child';

            $channel = 'databases.' . $databaseId . '.collections.' . $collections[$survivor] . '.documents.' . $ids[$survivor];

            $client = $this->getWebsocket([$channel], [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ]);
            $client->receive();

            $response = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $collections[$case['deleted']] . '/documents/' . $ids[$case['deleted']], array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()));
            $this->assertEquals(204, $response['headers']['status-code']);

            $event = $this->receiveUntilEvent(
                $client,
                fn (array $message): bool => \in_array($channel . '.update', $message['data']['events'] ?? [], true),
                timeoutMs: 10000
            );

            $this->assertEquals($ids[$survivor], $event['data']['payload']['$id']);
            $this->assertArrayNotHasKey($survivor === 'parent' ? $key : $twoWayKey, $event['data']['payload']);

            $client->close();
        }
    }

    public function testChannelDatabaseRelationshipDeletePermissions(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Relationship Delete Permissions DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collections = [];
        foreach (['parent', 'child'] as $side) {
            $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $headers, [
                'collectionId' => Id::unique(),
                'name' => $side,
                'permissions' => [Permission::create(Role::any())],
                'documentSecurity' => true,
            ]);
            $collections[$side] = $collection['body']['$id'];
        }

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/attributes/string', $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/attributes/relationship', $headers, [
            'relatedCollectionId' => $collections['child'],
            'type' => 'oneToMany',
            'twoWay' => true,
            'key' => 'children',
            'twoWayKey' => 'parent',
            'onDelete' => 'setNull',
        ]);

        $this->assertEventually(function () use ($databaseId, $collections, $headers) {
            $name = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/attributes/name', $headers);
            $this->assertEquals('available', $name['body']['status']);

            $children = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/attributes/children', $headers);
            $this->assertEquals('available', $children['body']['status']);
        }, 30000, 250);

        $child = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/documents', $headers, [
            'documentId' => Id::unique(),
            'data' => ['name' => 'child'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $childId = $child['body']['$id'];

        $parent = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collections['parent'] . '/documents', $headers, [
            'documentId' => Id::unique(),
            'data' => ['children' => [$childId]],
            'permissions' => [Permission::read(Role::user($user['$id']))],
        ]);
        $parentId = $parent['body']['$id'];

        $channel = 'databases.' . $databaseId . '.collections.' . $collections['parent'] . '.documents.' . $parentId;

        $owner = $this->getWebsocket([$channel], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);
        $owner->receive();

        $guest = $this->getWebsocket([$channel], [
            'origin' => 'http://localhost',
        ]);
        $guest->receive();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $collections['child'] . '/documents/' . $childId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertEquals(204, $response['headers']['status-code']);

        $this->receiveUntilEvent(
            $owner,
            fn (array $message): bool => \in_array($channel . '.update', $message['data']['events'] ?? [], true),
            timeoutMs: 10000
        );

        /**
         * Test for FAILURE
         */
        try {
            $guest->receive();
            $this->fail('Guest should not receive an update for a parent it cannot read');
        } catch (TimeoutException) {
            $this->addToAssertionCount(1);
        }

        $owner->close();
        $guest->close();
    }

    public function testChannelTablesDBRelationshipDelete(): void
    {
        if (!$this->getSupportForRelationships()) {
            $this->expectNotToPerformAssertions();
            return;
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Relationship Delete TablesDB',
        ]);
        $databaseId = $database['body']['$id'];

        $tables = [];
        foreach (['parent', 'child'] as $side) {
            $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables', $headers, [
                'tableId' => Id::unique(),
                'name' => $side,
                'permissions' => [Permission::create(Role::any())],
                'rowSecurity' => true,
            ]);
            $tables[$side] = $table['body']['$id'];
        }

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tables['child'] . '/columns/string', $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tables['parent'] . '/columns/relationship', $headers, [
            'relatedTableId' => $tables['child'],
            'type' => 'oneToMany',
            'twoWay' => true,
            'key' => 'children',
            'twoWayKey' => 'parent',
            'onDelete' => 'setNull',
        ]);

        $this->assertEventually(function () use ($databaseId, $tables, $headers) {
            $name = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tables['child'] . '/columns/name', $headers);
            $this->assertEquals('available', $name['body']['status']);

            $children = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $tables['parent'] . '/columns/children', $headers);
            $this->assertEquals('available', $children['body']['status']);
        }, 30000, 250);

        $permissions = [
            Permission::read(Role::any()),
            Permission::delete(Role::any()),
        ];

        $child = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tables['child'] . '/rows', $headers, [
            'rowId' => Id::unique(),
            'data' => ['name' => 'child'],
            'permissions' => $permissions,
        ]);
        $childId = $child['body']['$id'];

        $parent = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $tables['parent'] . '/rows', $headers, [
            'rowId' => Id::unique(),
            'data' => ['children' => [$childId]],
            'permissions' => $permissions,
        ]);
        $parentId = $parent['body']['$id'];

        $channel = 'databases.' . $databaseId . '.tables.' . $tables['parent'] . '.rows.' . $parentId;

        $client = $this->getWebsocket([$channel], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);
        $client->receive();

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $tables['child'] . '/rows/' . $childId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertEquals(204, $response['headers']['status-code']);

        $this->receiveUntilEvent(
            $client,
            fn (array $message): bool => \in_array($channel . '.update', $message['data']['events'] ?? [], true),
            timeoutMs: 10000
        );

        $client->close();
    }

    /**
     * Simulate concurrent realtime traffic using Swoole coroutines.
     * Opens multiple websocket clients concurrently, then performs create/update/delete ops.
     */
    public function testConcurrentRealtimeTrafficCoroutines()
    {
        if (!class_exists(\Swoole\Coroutine::class)) {
            $this->markTestSkipped('Swoole Coroutine not available in this environment.');
        }

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup DB/collection/attribute outside coroutine to avoid fatal errors on assertion failure
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Concurrent DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Concurrent Collection',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, "/databases/{$databaseId}/collections/{$collectionId}/attributes/string", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 64,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status'] ?? null);
        }, 30000, 250);

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ];

        $clientCount = 5;
        $clients = [];
        for ($i = 0; $i < $clientCount; $i++) {
            $clients[] = $this->getWebsocket(['documents', 'collections'], $headers);
        }

        foreach ($clients as $client) {
            $response = json_decode($client->receive(), true);
            $this->assertEquals('connected', $response['type']);
        }

        $creates = [
            ['name' => 'Doc A'],
            ['name' => 'Doc B'],
            ['name' => 'Doc C'],
            ['name' => 'Doc D'],
            ['name' => 'Doc E'],
            ['name' => 'Doc F'],
        ];
        $expectedEvents = count($creates);

        // The creates race each other through curl_multi rather than inside the
        // coroutine below: curl under Swoole's coroutine hook fails on CI without
        // ever reaching the API, which left the receivers waiting on nothing.
        $responses = $this->client->callConcurrently(array_map(fn (array $payload) => [
            Client::METHOD_POST,
            "/databases/{$databaseId}/collections/{$collectionId}/documents",
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey']
            ],
            [
                'documentId' => Id::unique(),
                'data' => $payload,
                'permissions' => [
                    Permission::read(Role::any()),
                    Permission::update(Role::any()),
                    Permission::delete(Role::any()),
                ],
            ],
        ], $creates));

        foreach ($responses as $response) {
            $this->assertEquals(201, $response['headers']['status-code']);
        }

        // Drain every client at the same time; the frames are already buffered on
        // the sockets. Assertions stay outside the coroutine so a failure reports
        // instead of killing the process.
        /** @var array<int, list<mixed>> $receivedEvents */
        $receivedEvents = array_fill(0, $clientCount, []);
        Coroutine\run(function () use ($clients, &$receivedEvents, $expectedEvents) {
            foreach ($clients as $idx => $client) {
                Coroutine::create(function () use ($client, &$receivedEvents, $expectedEvents, $idx) {
                    for ($i = 0; $i < $expectedEvents; $i++) {
                        try {
                            $receivedEvents[$idx][] = json_decode($client->receive(), true);
                        } catch (TimeoutException | ConnectionException) {
                            return;
                        }
                    }
                });
            }
        });

        $expectedNames = array_column($creates, 'name');

        for ($c = 0; $c < $clientCount; $c++) {
            $events = $receivedEvents[$c];
            $this->assertCount($expectedEvents, $events, 'Unexpected event count on client ' . $c);
            $seen = [];
            foreach ($events as $event) {
                $this->assertEquals('event', $event['type']);
                $this->assertArrayHasKey('payload', $event['data']);
                $seen[] = $event['data']['payload']['name'] ?? '';
            }
            foreach ($expectedNames as $name) {
                $this->assertContains($name, $seen);
            }
        }

        foreach ($clients as $client) {
            $client->close();
        }
    }
    public function testChannelTablesDB()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Database Create
         */
        $database = $this->client->call(Client::METHOD_POST, '/tablesdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        /**
         * Test Collection Create
         */
        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $actorsId = $actors['body']['$id'];

        $name = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/columns/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEquals(202, $name['headers']['status-code']);
        $this->assertEquals('name', $name['body']['key']);
        $this->assertEquals('string', $name['body']['type']);
        $this->assertEquals(256, $name['body']['size']);
        $this->assertTrue($name['body']['required']);

        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $column = $this->client->call(Client::METHOD_GET, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/columns/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $column['headers']['status-code']);
            $this->assertEquals('available', $column['body']['status']);
        }, 120000, 500);

        /**
         * Test Document Create
         */
        $document = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rowId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);

        $rowId = $document['body']['$id'];
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $rowId, $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.tables.' . $actorsId . '.rows.' . $rowId, $response['data']['channels']);
        $this->assertContains('databases.' . $databaseId . '.tables.' . $actorsId . '.rows', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Chris Evans', $response['data']['payload']['name']);

        /**
         * Test Document Update
         */
        $document = $this->client->call(Client::METHOD_PATCH, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/rows/' . $rowId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rowId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans 2'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows.{$rowId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals('Chris Evans 2', $response['data']['payload']['name']);

        /**
         * Test Document Delete
         */
        $document = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/rows', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'rowId' => Id::unique(),
            'data' => [
                'name' => 'Bradley Cooper'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $client->receive();

        $rowId = $document['body']['$id'];

        $this->client->call(Client::METHOD_DELETE, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/rows/' . $rowId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('rows', $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows.{$rowId}", $response['data']['channels']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.tables.{$actorsId}.rows", $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.{$rowId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.{$rowId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Bradley Cooper', $response['data']['payload']['name']);

        // test bulk create
        $documents = $this->client->call(Client::METHOD_POST, "/tablesdb/{$databaseId}/tables/{$actorsId}/rows", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'rows' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'Scarlett Johansson',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        // Receive first document event

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // Receive second document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.create", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.create", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.create", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // test bulk update
        $response = $this->client->call(Client::METHOD_PATCH, '/tablesdb/' . $databaseId . '/tables/' . $actorsId . '/rows/', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id'])),
                ]
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive second document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive third document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.update", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Test bulk delete
        $response = $this->client->call(Client::METHOD_DELETE, "/tablesdb/{$databaseId}/tables/{$actorsId}/rows", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.delete", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive second document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive third document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // bulk upsert
        $this->client->call(Client::METHOD_PUT, "/tablesdb/{$databaseId}/tables/{$actorsId}/rows", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'rows' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);

        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.*.collections.*", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("databases.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("databases.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("databases.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*.upsert", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.upsert", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*.upsert", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}.rows.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*", $response['data']['events']);
        $this->assertContains("tablesdb.*.tables.{$actorsId}", $response['data']['events']);
        $this->assertContains("tablesdb.{$databaseId}.tables.*.rows.*.upsert", $response['data']['events']);
        $this->assertContains("tablesdb.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        $client->close();
    }
    public function testChannelDocumentsdb()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        /**
         * Test Database Create
         */
        $database = $this->client->call(Client::METHOD_POST, '/documentsdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors DB',
        ]);

        $databaseId = $database['body']['$id'];

        /**
         * Test Collection Create
         */
        $actors = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);

        $actorsId = $actors['body']['$id'];

        /**
         * Test Document Create
         */
        $document = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);

        $documentId = $document['body']['$id'];
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('documentsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('documentsdb.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertContains('documentsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('documentsdb.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.create", $response['data']['events']);
        $this->assertEmpty(array_filter($response['data']['events'], fn (string $event) => \str_starts_with($event, 'databases.') || \str_starts_with($event, 'tablesdb.')));
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Chris Evans', $response['data']['payload']['name']);

        /**
         * Test Document Update
         */
        $document = $this->client->call(Client::METHOD_PATCH, '/documentsdb/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Chris Evans 2'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.update", $response['data']['events']);
        $this->assertEmpty(array_filter($response['data']['events'], fn (string $event) => \str_starts_with($event, 'databases.') || \str_starts_with($event, 'tablesdb.')));
        $this->assertNotEmpty($response['data']['payload']);

        $this->assertEquals('Chris Evans 2', $response['data']['payload']['name']);

        /**
         * Test Document Delete
         */
        $document = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'name' => 'Bradley Cooper'
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $client->receive();

        $documentId = $document['body']['$id'];

        $this->client->call(Client::METHOD_DELETE, '/documentsdb/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$documentId}", $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents", $response['data']['channels']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertEquals('Bradley Cooper', $response['data']['payload']['name']);

        // test bulk create
        $documents = $this->client->call(Client::METHOD_POST, "/documentsdb/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
                [
                    '$id' => Id::unique(),
                    'name' => 'Scarlett Johansson',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        // Receive first document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // Receive second document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);
        $this->assertContains(Permission::read(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::update(Role::any()), $response['data']['payload']['$permissions']);
        $this->assertContains(Permission::delete(Role::any()), $response['data']['payload']['$permissions']);

        // test bulk update
        $response = $this->client->call(Client::METHOD_PATCH, '/documentsdb/' . $databaseId . '/collections/' . $actorsId . '/documents/', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'data' => [
                'name' => 'Marvel Hero',
                '$permissions' => [
                    Permission::read(Role::user($this->getUser()['$id'])),
                    Permission::update(Role::user($this->getUser()['$id'])),
                    Permission::delete(Role::user($this->getUser()['$id'])),
                ]
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive second document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Receive third document update event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.update", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals('Marvel Hero', $response['data']['payload']['name']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);

        // Test bulk delete
        $response = $this->client->call(Client::METHOD_DELETE, "/documentsdb/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Receive first document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive second document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // Receive third document delete event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.delete", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        // bulk upsert
        $this->client->call(Client::METHOD_PUT, "/documentsdb/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);

        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.{$response['data']['payload']['$id']}.upsert", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*.upsert", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}.documents.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*", $response['data']['events']);
        $this->assertContains("documentsdb.*.collections.{$actorsId}", $response['data']['events']);
        $this->assertContains("documentsdb.{$databaseId}.collections.*.documents.*.upsert", $response['data']['events']);
        $this->assertContains("documentsdb.*", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertArrayHasKey('name', $response['data']['payload']);
        $this->assertArrayHasKey('$permissions', $response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['$permissions']);

        $client->close();
    }

    public function testChannelVectorsDB()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session
        ]);

        $response = json_decode($client->receive(), true);

        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('connected', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertCount(2, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('collections', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['user']);
        $this->assertEquals($user['$id'], $response['data']['user']['$id']);

        // Create VectorsDB database
        $database = $this->client->call(Client::METHOD_POST, '/vectorsdb', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Actors VDB',
        ]);

        $databaseId = $database['body']['$id'];

        // Create collection in VectorsDB
        $actors = $this->client->call(Client::METHOD_POST, '/vectorsdb/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
            'dimension' => 3,
        ]);

        $actorsId = $actors['body']['$id'];

        // Create document in VectorsDB
        $document = $this->client->call(Client::METHOD_POST, '/vectorsdb/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'embeddings' => [1.0, 0.0, 0.0],
                'metadata' => ['name' => 'Chris Evans']
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);

        $documentId = $document['body']['$id'];
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        // vectorsdb channels should include 3 items like documentsdb
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('documents', $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['embeddings']);
        $this->assertCount(3, $response['data']['payload']['embeddings']);
        $this->assertEquals('Chris Evans', $response['data']['payload']['metadata']['name']);

        // Update document
        $this->client->call(Client::METHOD_PATCH, '/vectorsdb/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'data' => [
                'embeddings' => [0.0, 1.0, 0.0],
                'metadata' => ['name' => 'Chris Evans 2']
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']['embeddings']);
        $this->assertEquals('Chris Evans 2', $response['data']['payload']['metadata']['name']);

        // Delete document
        $this->client->call(Client::METHOD_DELETE, '/vectorsdb/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $documentId, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents', $response['data']['channels']);

        // Bulk create two documents
        $this->client->call(Client::METHOD_POST, "/vectorsdb/{$databaseId}/collections/{$actorsId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'documents' => [
                [
                    'embeddings' => [1.0, 0.0, 0.0],
                    'metadata' => ['name' => 'Robert Downey Jr.'],
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
                [
                    'embeddings' => [0.0, 1.0, 0.0],
                    'metadata' => ['name' => 'Scarlett Johansson'],
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ]
            ],
        ]);

        // Receive first bulk document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $response['data']['payload']['$id'] . '.create', $response['data']['events']);
        $this->assertContains('vectorsdb.*.collections.*.documents.*.create', $response['data']['events']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.*.documents.*.create', $response['data']['events']);
        $this->assertContains('vectorsdb.*.collections.' . $actorsId . '.documents.*.create', $response['data']['events']);
        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);

        // Receive second bulk document event
        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(6, $response['data']['channels']);
        $this->assertContains('vectorsdb.' . $databaseId . '.collections.' . $actorsId . '.documents.' . $response['data']['payload']['$id'] . '.create', $response['data']['events']);

        $client->close();
    }

    public function testChannelDatabaseAtomicOperations()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getWebsocket(['documents', 'collections'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('connected', $response['type']);

        // Test Database Create

        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Atomic DB',
        ]);
        $databaseId = $database['body']['$id'];

        //Test Collection Create

        $actors = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Atomic Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $actorsId = $actors['body']['$id'];

        //Test Attribute Create

        $scoreAttr = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'score',
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $actorsId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $actorsId . '/attributes/score', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        //Test Document Create
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'score' => 10
            ],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $documentId = $document['body']['$id'];

        $client->receive();

        // Test Document Increment
        $increment = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId . '/score/increment', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'value' => 5
        ]);

        $this->assertEquals(200, $increment['headers']['status-code']);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.update", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals(15, $response['data']['payload']['score']);

        try {
            $client->receive();
            $this->fail('Should not receive duplicate event');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Test Document Decrement
        $decrement = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $actorsId . '/documents/' . $documentId . '/score/decrement', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'value' => 3
        ]);

        $this->assertEquals(200, $decrement['headers']['status-code']);

        $response = json_decode($client->receive(), true);
        $this->assertArrayHasKey('type', $response);
        $this->assertArrayHasKey('data', $response);
        $this->assertEquals('event', $response['type']);
        $this->assertNotEmpty($response['data']);
        $this->assertArrayHasKey('timestamp', $response['data']);
        $this->assertCount(16, $response['data']['channels']);
        $this->assertContains("databases.{$databaseId}.collections.{$actorsId}.documents.{$documentId}.update", $response['data']['events']);

        $this->assertNotEmpty($response['data']['payload']);
        $this->assertIsArray($response['data']['payload']);
        $this->assertArrayHasKey('$id', $response['data']['payload']);
        $this->assertEquals(12, $response['data']['payload']['score']);

        try {
            $client->receive();
            $this->fail('Should not receive duplicate event');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    private string $realtimeTransport = 'url';

    /**
     * Queries go in the connection URL, or in a `subscribe` message after connecting.
     *
     * @return array<string, array{string}>
     */
    public static function realtimeQueryTransports(): array
    {
        return [
            'url' => ['url'],
            'message' => ['message'],
        ];
    }

    private function supportForCheckConnectionStatus(): bool
    {
        return $this->realtimeTransport === 'url';
    }

    private function getQueryWebsocket(
        array $channels = [],
        array $headers = [],
        ?string $projectId = null,
        ?array $queries = null,
        int $timeout = 2
    ): WebSocketClient {
        return $this->realtimeTransport === 'message'
            ? $this->getSubscribeMessageWebsocket($channels, $headers, $projectId, $queries, $timeout)
            : $this->getWebsocket($channels, $headers, $projectId, $queries, $timeout);
    }

    private function assertConnectionStatusIfSupported($client): ?array
    {
        if (!$this->supportForCheckConnectionStatus()) {
            return null;
        }

        $response = json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        return $response;
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testAccountChannelWithQuery(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Subscribe with query that matches current user
        $client = $this->getQueryWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$userId])->toString(),
        ]);

        $this->assertConnectionStatusIfSupported($client);

        // Update account name - should receive event (matches query)
        $name = "Test User " . uniqid();
        $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'name' => $name
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($name, $event['data']['payload']['name']);

        $client->close();


        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Subscribe with query that does NOT match current user
        $client = $this->getQueryWebsocket(['account'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::notEqual('$id', [$userId])->toString(),
        ]);

        $this->assertConnectionStatusIfSupported($client);

        // Update account name - should NOT receive event (doesn't match query)
        $name = "Test User " . uniqid();
        $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'name' => $name
        ]);

        // Should timeout - no event should be received
        try {
            $data = $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testDatabaseChannelWithQuery(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Query Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $targetDocumentId = Id::unique();

        // Subscribe with query for specific document ID
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetDocumentId])->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with matching ID - should receive event
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocumentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetDocumentId, $event['data']['payload']['$id']);

        // Create document with different ID - should NOT receive event
        $otherDocumentId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $otherDocumentId,
            'data' => [
                'status' => 'inactive'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'NotEqual Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $excludedDocumentId = Id::unique();

        // Subscribe with query that excludes specific document ID
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::notEqual('$id', [$excludedDocumentId])->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with different ID - should receive event
        $allowedDocumentId = Id::unique();
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $allowedDocumentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($allowedDocumentId, $event['data']['payload']['$id']);

        // Create document with excluded ID - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $excludedDocumentId,
            'data' => [
                'status' => 'inactive'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'GreaterThan Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'score',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/score', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for score > 50
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::greaterThan('score', 50)->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with score > 50 - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'score' => 75
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(75, $event['data']['payload']['score']);

        // Create document with score <= 50 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'score' => 30
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'LesserThan Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'age',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/age', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for age < 18
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::lessThan('age', 18)->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with age < 18 - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'age' => 15
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(15, $event['data']['payload']['age']);

        // Create document with age >= 18 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'age' => 25
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'GreaterEqual Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'priority',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/priority', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for priority >= 5
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::greaterThanEqual('priority', 5)->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with priority = 5 - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'priority' => 5
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(5, $event['data']['payload']['priority']);

        // Create document with priority > 5 - should receive event
        $document2 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'priority' => 8
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(8, $event['data']['payload']['priority']);

        // Create document with priority < 5 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'priority' => 3
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'LesserEqual Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'level',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/level', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for level <= 10
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::lessThanEqual('level', 10)->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with level = 10 - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'level' => 10
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(10, $event['data']['payload']['level']);

        // Create document with level < 10 - should receive event
        $document2 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'level' => 7
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(7, $event['data']['payload']['level']);

        // Create document with level > 10 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'level' => 15
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Inclusive range: level 10 is between 5 and 10, level 15 is not
        $between = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::between('level', 5, 10)->toString(),
        ], 10);
        $this->assertConnectionStatusIfSupported($between);

        $notBetween = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::notBetween('level', 5, 10)->toString(),
        ], 10);
        $this->assertConnectionStatusIfSupported($notBetween);

        foreach ([10, 15] as $level) {
            $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], $this->getHeaders()), [
                'documentId' => Id::unique(),
                'data' => [
                    'level' => $level
                ],
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
        }

        $event = json_decode($between->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(10, $event['data']['payload']['level']);

        $event = json_decode($notBetween->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals(15, $event['data']['payload']['level']);

        foreach ([$between, $notBetween] as $client) {
            try {
                $client->receive();
                $this->fail('Expected TimeoutException - event should be filtered');
            } catch (TimeoutException $e) {
                $this->addToAssertionCount(1);
            }

            $client->close();
        }

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'IsNull Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'description',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/description', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for description IS NULL
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::isNull('description')->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document without description - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'description' => null
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);

        // Create document with description - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'description' => 'Has description'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'IsNotNull Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'email',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/email', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with query for email IS NOT NULL
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::isNotNull('email')->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with email - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'email' => 'test@example.com'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('test@example.com', $event['data']['payload']['email']);

        // Create document without email - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'And Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'priority',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/priority', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with AND query: status = 'active' AND priority > 5
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::and([
                Query::equal('status', ['active']),
                Query::greaterThan('priority', 5)
            ])->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document matching both conditions - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'status' => 'active',
                'priority' => 8
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('active', $event['data']['payload']['status']);
        $this->assertEquals(8, $event['data']['payload']['priority']);

        // Create document with status = 'active' but priority <= 5 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'status' => 'active',
                'priority' => 3
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Create document with priority > 5 but status != 'active' - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'status' => 'inactive',
                'priority' => 9
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Or Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'type',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/type', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with OR query: type = 'urgent' OR type = 'critical'
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::or([
                Query::equal('type', ['urgent']),
                Query::equal('type', ['critical'])
            ])->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with type = 'urgent' - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'type' => 'urgent'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('urgent', $event['data']['payload']['type']);

        // Create document with type = 'critical' - should receive event
        $document2 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'type' => 'critical'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('critical', $event['data']['payload']['type']);

        // Create document with type = 'normal' - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'type' => 'normal'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Complex Query Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'category',
            'size' => 256,
            'required' => false,
        ]);

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/integer', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'score',
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/category', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/score', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe with complex query: (category = 'premium' OR category = 'vip') AND score >= 80
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::and([
                Query::or([
                    Query::equal('category', ['premium']),
                    Query::equal('category', ['vip'])
                ]),
                Query::greaterThanEqual('score', 80)
            ])->toString(),
        ], 10);

        $this->assertConnectionStatusIfSupported($client);

        // Create document with category = 'premium' and score >= 80 - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'category' => 'premium',
                'score' => 85
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('premium', $event['data']['payload']['category']);
        $this->assertEquals(85, $event['data']['payload']['score']);

        // Create document with category = 'vip' and score >= 80 - should receive event
        $document2 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'category' => 'vip',
                'score' => 90
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals('vip', $event['data']['payload']['category']);
        $this->assertEquals(90, $event['data']['payload']['score']);

        // Create document with category = 'premium' but score < 80 - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'category' => 'premium',
                'score' => 70
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Create document with score >= 80 but category != 'premium' or 'vip' - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => Id::unique(),
            'data' => [
                'category' => 'standard',
                'score' => 85
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testCollectionScopedDocumentsChannelReceivesEvents(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Scoped Channel DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Scoped Channel Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        // Subscribe only to the fully-qualified documents channel for this collection
        $scopedChannel = 'databases.' . $databaseId . '.collections.' . $collectionId . '.documents';
        $client = $this->getQueryWebsocket([$scopedChannel], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $response = $this->assertConnectionStatusIfSupported($client);
        if ($response !== null) {
            $this->assertContains($scopedChannel, $response['data']['channels']);
        }

        // Create document in that collection - should receive event on the scoped channel
        $documentId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $documentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($documentId, $event['data']['payload']['$id']);

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testCollectionScopedDocumentsChannelWithQuery(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Scoped Channel Query DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Scoped Channel Query Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $targetDocumentId = Id::unique();

        // Subscribe with query for specific document ID on the fully-qualified documents channel
        $scopedChannel = 'databases.' . $databaseId . '.collections.' . $collectionId . '.documents';
        $client = $this->getQueryWebsocket([$scopedChannel], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetDocumentId])->toString(),
        ]);

        $response = $this->assertConnectionStatusIfSupported($client);
        if ($response !== null) {
            $this->assertContains($scopedChannel, $response['data']['channels']);
        }

        // Create document with matching ID - should receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocumentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetDocumentId, $event['data']['payload']['$id']);

        // Create document with different ID - should NOT receive event
        $otherDocumentId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $otherDocumentId,
            'data' => [
                'status' => 'inactive'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered for scoped channel query');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testFilesChannelWithQuery(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Create bucket
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'bucketId' => Id::unique(),
            'name' => 'Query Test Bucket',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ]
        ]);
        $bucketId = $bucket['body']['$id'];

        $targetFileId = Id::unique();

        // Subscribe with query for specific file ID
        $client = $this->getQueryWebsocket(['files'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetFileId])->toString(),
        ]);

        $this->assertConnectionStatusIfSupported($client);

        // Create file with matching ID - should receive event
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'fileId' => $targetFileId,
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetFileId, $event['data']['payload']['$id']);

        // Create file with different ID - should NOT receive event
        $otherFileId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'fileId' => $otherFileId,
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo2.png'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testMultipleQueriesWithAndLogic(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Multiple Queries Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Test Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $targetDocId = Id::unique();

        // Subscribe with multiple 'queries' (AND logic - ALL 'queries' must match for event to be received)
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetDocId])->toString(),
            Query::equal('status', ['active'])->toString(),
        ]);

        $this->assertConnectionStatusIfSupported($client);

        // Create document matching BOTH 'queries' - should receive event
        $document1 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetDocId, $event['data']['payload']['$id']);
        $this->assertEquals('active', $event['data']['payload']['status']);

        // Create document matching NEITHER query - should not receive event
        // keeping it here as below are the documents created with status=>active
        // so it will also be received, but the query key can be used to distinguish it
        $anotherDocId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $anotherDocId,
            'data' => [
                'status' => 'inactive'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered (neither query matches)');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Create document with matching ID but wrong status - should NOT receive event (only one query matches)
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocId,
            'data' => [
                'status' => 'inactive'
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered (ID matches but status does not)');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testQueryKeys(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Query Keys Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Query Keys Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        // Attributes used by 'queries'
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'category',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/category', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $queryStatusActive = Query::equal('status', ['active'])->toString();
        $queryStatusPending = Query::equal('status', ['pending'])->toString();
        $queryComplex = Query::and([
            Query::equal('status', ['active']),
            Query::equal('category', ['gold']),
        ])->toString();

        // Subscribe with no 'queries' -> should receive all events (has select("*") subscription)
        $clientAll = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        // Subscribe with query1 (status == active)
        $clientQ1 = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            $queryStatusActive,
        ]);

        // Subscribe with query2 (status == pending)
        $clientQ2 = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            $queryStatusPending,
        ]);

        // Subscribe with complex query (status == active AND category == gold)
        $clientComplex = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            $queryComplex,
        ]);

        // All clients should be connected
        foreach ([$clientAll, $clientQ1, $clientQ2, $clientComplex] as $client) {
            $this->assertConnectionStatusIfSupported($client);
        }

        // 1) Create active/gold document -> should match Q1 and complex, and be seen by all
        $docActiveGoldId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $docActiveGoldId,
            'data' => [
                'status' => 'active',
                'category' => 'gold',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        // clientAll: should receive event, subscriptions should not be empty (has select("*") subscription that matches)
        $eventAll = json_decode($clientAll->receive(), true);
        $this->assertEquals('event', $eventAll['type']);
        $this->assertEquals($docActiveGoldId, $eventAll['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventAll['data']);
        $this->assertIsArray($eventAll['data']['subscriptions']);
        // clientAll has select("*") subscription that matches all events, so subscriptions should not be empty
        $this->assertNotEmpty($eventAll['data']['subscriptions']);

        // clientQ1: should receive event, subscriptions should not be empty (query matched)
        $eventQ1 = json_decode($clientQ1->receive(), true);
        $this->assertEquals('event', $eventQ1['type']);
        $this->assertEquals($docActiveGoldId, $eventQ1['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventQ1['data']);
        $this->assertIsArray($eventQ1['data']['subscriptions']);
        // clientQ1 has a query that matches, so subscriptions should not be empty
        $this->assertNotEmpty($eventQ1['data']['subscriptions']);

        // clientQ2: should NOT receive event (status is active, not pending)
        try {
            $clientQ2->receive();
            $this->fail('Expected TimeoutException - event should be filtered for clientQ2 (active document)');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // clientComplex: should receive event, subscriptions should not be empty (query matched)
        $eventComplex = json_decode($clientComplex->receive(), true);
        $this->assertEquals('event', $eventComplex['type']);
        $this->assertEquals($docActiveGoldId, $eventComplex['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventComplex['data']);
        $this->assertIsArray($eventComplex['data']['subscriptions']);
        // clientComplex has a query that matches, so subscriptions should not be empty
        $this->assertNotEmpty($eventComplex['data']['subscriptions']);

        // 2) Create pending/silver document -> should match Q2 only, and be seen by all
        $docPendingSilverId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $docPendingSilverId,
            'data' => [
                'status' => 'pending',
                'category' => 'silver',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        // clientAll: should receive event, subscriptions should not be empty (has select("*") subscription that matches)
        $eventAll2 = json_decode($clientAll->receive(), true);
        $this->assertEquals('event', $eventAll2['type']);
        $this->assertEquals($docPendingSilverId, $eventAll2['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventAll2['data']);
        $this->assertIsArray($eventAll2['data']['subscriptions']);
        // clientAll has select("*") subscription that matches all events, so subscriptions should not be empty
        $this->assertNotEmpty($eventAll2['data']['subscriptions']);

        // clientQ1: should NOT receive event (status is pending)
        try {
            $clientQ1->receive();
            $this->fail('Expected TimeoutException - event should be filtered for clientQ1 (pending document)');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // clientQ2: should receive event, subscriptions should not be empty (query matched)
        $eventQ2 = json_decode($clientQ2->receive(), true);
        $this->assertEquals('event', $eventQ2['type']);
        $this->assertEquals($docPendingSilverId, $eventQ2['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventQ2['data']);
        $this->assertIsArray($eventQ2['data']['subscriptions']);
        // clientQ2 has a query that matches, so subscriptions should not be empty
        $this->assertNotEmpty($eventQ2['data']['subscriptions']);

        // clientComplex: should NOT receive event (status is pending, category silver)
        try {
            $clientComplex->receive();
            $this->fail('Expected TimeoutException - event should be filtered for complex subscription (pending document)');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientAll->close();
        $clientQ1->close();
        $clientQ2->close();
        $clientComplex->close();
    }

    /**
     * Ensure two separate subscriptions with different query keys
     * only see their own matching events and expose the correct
     * queryKey in queryKeys.
     */
    #[DataProvider('realtimeQueryTransports')]
    public function testMultipleSubscriptionsDifferentQueryKeys(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Multiple Query Keys Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Multiple Query Keys Collection',
            'permissions' => [
                Permission::create(Role::user($user['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        // Attribute used by 'queries'
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $queryStatusActive = Query::equal('status', ['active'])->toString();
        $queryStatusPending = Query::equal('status', ['pending'])->toString();

        // Two subscriptions on the same channel with different query keys
        $clientQ1 = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            $queryStatusActive,
        ]);

        $clientQ2 = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            $queryStatusPending,
        ]);

        // Both should connect
        $this->assertConnectionStatusIfSupported($clientQ1);
        $this->assertConnectionStatusIfSupported($clientQ2);

        // 1) active document -> only queryStatusActive subscription should see it
        $docActiveId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $docActiveId,
            'data' => [
                'status' => 'active',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $eventQ1 = json_decode($clientQ1->receive(), true);
        $this->assertEquals('event', $eventQ1['type']);
        $this->assertEquals($docActiveId, $eventQ1['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventQ1['data']);
        $this->assertIsArray($eventQ1['data']['subscriptions']);
        // clientQ1 has a query that matches, so subscriptions should not be empty
        $this->assertNotEmpty($eventQ1['data']['subscriptions']);

        try {
            $clientQ2->receive();
            $this->fail('Expected TimeoutException - clientQ2 should not receive active document');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // 2) pending document -> only queryStatusPending subscription should see it
        $docPendingId = Id::unique();
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $docPendingId,
            'data' => [
                'status' => 'pending',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $eventQ2 = json_decode($clientQ2->receive(), true);
        $this->assertEquals('event', $eventQ2['type']);
        $this->assertEquals($docPendingId, $eventQ2['data']['payload']['$id']);
        $this->assertArrayHasKey('subscriptions', $eventQ2['data']);
        $this->assertIsArray($eventQ2['data']['subscriptions']);
        // clientQ2 has a query that matches, so subscriptions should not be empty
        $this->assertNotEmpty($eventQ2['data']['subscriptions']);

        try {
            $clientQ1->receive();
            $this->fail('Expected TimeoutException - clientQ1 should not receive pending document');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientQ1->close();
        $clientQ2->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testSubscriptionPreservedAfterPermissionChange(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $userId = $user['$id'] ?? '';

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Permission Change Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Permission Change Collection',
            'permissions' => [
                Permission::create(Role::user($userId)),
                Permission::read(Role::user($userId)),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey']
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $targetDocumentId = Id::unique();

        // Subscribe with query for specific document ID
        $client = $this->getQueryWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetDocumentId])->toString(),
        ]);

        $originalSubscriptionId = null;
        $response = $this->assertConnectionStatusIfSupported($client);
        if ($response !== null) {
            $this->assertArrayHasKey('subscriptions', $response['data']);
            $this->assertIsArray($response['data']['subscriptions']);

            // Store the original subscription mapping (index => subscriptionId)
            $originalSubscriptionMapping = $response['data']['subscriptions'];
            $this->assertNotEmpty($originalSubscriptionMapping);
            // Get the first subscription ID and its index
            $originalIndex = array_key_first($originalSubscriptionMapping);
            $originalSubscriptionId = $originalSubscriptionMapping[$originalIndex];
        }

        // Create document with matching ID - should receive event
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocumentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::user($userId)),
                Permission::update(Role::user($userId)),
            ],
        ]);

        $event = json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetDocumentId, $event['data']['payload']['$id']);
        if ($originalSubscriptionId !== null) {
            $this->assertArrayHasKey('subscriptions', $event['data']);
            $this->assertContains($originalSubscriptionId, $event['data']['subscriptions']);
        }

        // Trigger permission change by creating a team owned by a DIFFERENT user,
        $teamOwnerEmail = uniqid() . 'owner@localhost.test';
        $teamOwnerPassword = 'password';

        $teamOwner = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $teamOwnerEmail,
            'password' => $teamOwnerPassword,
            'name' => 'Team Owner',
        ]);

        $this->assertEquals(201, $teamOwner['headers']['status-code']);

        $teamOwnerSession = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $teamOwnerEmail,
            'password' => $teamOwnerPassword,
        ]);

        $teamOwnerSession = $teamOwnerSession['cookies']['a_session_' . $projectId] ?? '';

        $team = $this->client->call(Client::METHOD_POST, '/teams', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $teamOwnerSession,
        ], [
            'teamId' => Id::unique(),
            'name' => 'Test Team',
        ]);
        $teamId = $team['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'email' => $user['email'],
            'roles' => ['member'],
            'url' => 'http://localhost',
        ]);

        sleep(1);

        // Verify subscription is still working after permission change
        $nonMatchingDocumentId = Id::unique();
        $document2 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $nonMatchingDocumentId,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::user($userId)),
                Permission::update(Role::user($userId)),
            ],
        ]);

        // This document doesn't match the query, so we shouldn't receive it
        try {
            $data = $client->receive();
            $this->fail('Expected TimeoutException - document does not match query after permission change');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Create a NEW document with a different ID - should NOT receive event
        $targetDocumentId2 = Id::unique();
        $document3 = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocumentId2,
            'data' => [
                'status' => 'active'
            ],
            'permissions' => [
                Permission::read(Role::user($userId)),
                Permission::update(Role::user($userId)),
            ],
        ]);

        sleep(1);

        // This should NOT receive event because the query is for $targetDocumentId, not $targetDocumentId2
        // This verifies the query is preserved after permission change
        try {
            $data = $client->receive();
            $this->fail('Expected TimeoutException - new document does not match original query after permission change');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Create a document with the ORIGINAL matching ID - should receive event
        $document4 = $this->client->call(Client::METHOD_PATCH, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $targetDocumentId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'data' => [
                'status' => 'updated-after-permission-change'
            ],
        ]);

        // Wait a bit for the event to be processed
        sleep(1);

        // Verify the event is received with the preserved subscription
        $event2 = json_decode($client->receive(), true);
        $this->assertEquals('event', $event2['type']);
        $this->assertEquals($targetDocumentId, $event2['data']['payload']['$id']);
        $this->assertEquals('updated-after-permission-change', $event2['data']['payload']['status']);
        $this->assertArrayHasKey('subscriptions', $event2['data']);
        $this->assertIsArray($event2['data']['subscriptions']);
        $this->assertNotEmpty($event2['data']['subscriptions']);
        // Subscription ID should remain stable after permission change
        if ($originalSubscriptionId !== null) {
            $this->assertContains($originalSubscriptionId, $event2['data']['subscriptions']);
        }

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testProjectChannelWithQuery(string $transport)
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Test OLD SDK behavior: project=projectId (string) in query param
        // For reserved \"project\" param, string is treated as routing-only (project ID),
        // and is not used as queries for the project channel. We should fall back to select(*).
        $clientOldSdk = $this->getQueryWebsocket(['project'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], $projectId, null);

        $response = $this->assertConnectionStatusIfSupported($clientOldSdk);
        if ($response !== null) {
            $this->assertContains('project', $response['data']['channels']);
            // Should have default select(['*']) subscription since project param was treated as project ID, not queries
            $this->assertArrayHasKey('subscriptions', $response['data']);
            $this->assertIsArray($response['data']['subscriptions']);
            $this->assertNotEmpty($response['data']['subscriptions']);
        }

        $clientOldSdk->close();

        // Test NEW SDK behavior: project=Query array in query param, project ID in header
        // The reserved param logic should use Query array as subscription queries for project channel
        $queryArray = [Query::select(['*'])->toString()];
        $clientNewSdk = $this->getWebsocketWithCustomQuery(
            [
                'channels' => ['project'],
                'project' => [
                    0 => [
                        0 => $queryArray[0]
                    ]
                ]
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = $this->assertConnectionStatusIfSupported($clientNewSdk);
        if ($response !== null) {
            $this->assertContains('project', $response['data']['channels']);
            // Should have subscription with the provided query
            $this->assertArrayHasKey('subscriptions', $response['data']);
            $this->assertIsArray($response['data']['subscriptions']);
            $this->assertNotEmpty($response['data']['subscriptions']);
        }

        $clientNewSdk->close();

        // Test edge case: project param is array but not a valid Query array
        // This should now fail with an invalid query error rather than silently falling back.
        $clientEdgeCase = $this->getWebsocketWithCustomQuery(
            [
                'channels' => ['project'],
                'project' => ['invalid', 'array']
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = json_decode($clientEdgeCase->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('Invalid query', (string) $response['data']['message']);
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testTestsChannelWithQueries(string $transport)
    {
        $this->realtimeTransport = $transport;

        $projectId = 'console';

        // Subscribe without queries - should receive all events
        $clientNoQuery = $this->getQueryWebsocket(
            channels: ['tests'],
            headers: ['origin' => 'http://localhost'],
            projectId: $projectId,
            timeout: 5
        );

        $this->assertConnectionStatusIfSupported($clientNoQuery);

        // Subscribe with matching query - should receive events
        $clientWithMatchingQuery = $this->getQueryWebsocket(
            channels: ['tests'],
            headers: ['origin' => 'http://localhost'],
            projectId: $projectId,
            queries: [Query::equal('response', ['WS:/v1/realtime:passed'])->toString()],
            timeout: 5
        );

        $this->assertConnectionStatusIfSupported($clientWithMatchingQuery);

        // Subscribe with non-matching query - should NOT receive events
        $clientWithNonMatchingQuery = $this->getQueryWebsocket(
            channels: ['tests'],
            headers: ['origin' => 'http://localhost'],
            projectId: $projectId,
            queries: [Query::equal('response', ['failed'])->toString()]
        );

        $this->assertConnectionStatusIfSupported($clientWithNonMatchingQuery);

        sleep(2);

        // Client without query should receive event
        $eventNoQuery = json_decode($clientNoQuery->receive(), true);
        $this->assertEquals('event', $eventNoQuery['type']);
        $this->assertEquals('test.event', $eventNoQuery['data']['events'][0]);
        $this->assertEquals('WS:/v1/realtime:passed', $eventNoQuery['data']['payload']['response']);

        // Client with matching query should receive event
        $eventMatching = json_decode($clientWithMatchingQuery->receive(), true);
        $this->assertEquals('event', $eventMatching['type']);
        $this->assertEquals('test.event', $eventMatching['data']['events'][0]);
        $this->assertEquals('WS:/v1/realtime:passed', $eventMatching['data']['payload']['response']);

        // Client with non-matching query should NOT receive event
        try {
            $clientWithNonMatchingQuery->receive();
            $this->fail('Expected TimeoutException - client with non-matching query should not receive event');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientNoQuery->close();
        $clientWithMatchingQuery->close();
        $clientWithNonMatchingQuery->close();
    }

    /**
     * Sets up a database + collection + 'name' string attribute, returning their IDs.
     * Used by action-channel tests to avoid duplicating fixture code.
     *
     * @return array{databaseId: string, collectionId: string}
     */
    private function createActorsCollection(): array
    {
        $database = $this->client->call(Client::METHOD_POST, '/databases', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Action Channel DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::create(Role::user($this->getUser()['$id'])),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        return ['databaseId' => $databaseId, 'collectionId' => $collectionId];
    }

    /**
     * Creates a document with the given ID and name. Returns the parsed body.
     * Permissions allow Role::any() for all CRUD so any session can observe the events.
     *
     * @return array<string, mixed>
     */
    private function createActor(string $databaseId, string $collectionId, string $documentId, string $name): array
    {
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'documentId' => $documentId,
            'data' => ['name' => $name],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        return $document['body'];
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterReflectedInConnectedResponse(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        // Subscribing with an action suffix should round-trip the original channel
        // name on the connected response. Only meaningful in URL-subscribe mode —
        // the message-based path consumes the connected response inside its
        // getWebsocket helper before returning, so we can't observe it here.
        $client = $this->getQueryWebsocket([
            'documents.create',
            'documents.update',
            'documents.upsert',
            'documents',
        ], $headers);

        $connected = $this->assertConnectionStatusIfSupported($client);
        if ($connected === null) {
            $client->close();
            $this->markTestSkipped('Connected-response channels are not surfaced through the message-based subscribe path.');
        }

        $this->assertContains('documents.create', $connected['data']['channels']);
        $this->assertContains('documents.update', $connected['data']['channels']);
        $this->assertContains('documents.upsert', $connected['data']['channels']);
        $this->assertContains('documents', $connected['data']['channels']);

        $client->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterDeliversOnlyMatchingActions(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->createActorsCollection();

        $createChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.create";
        $updateChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.update";
        $upsertChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.upsert";

        $clientCreate = $this->getQueryWebsocket([$createChannel], $headers);
        $clientUpdate = $this->getQueryWebsocket([$updateChannel], $headers);
        $clientUpsert = $this->getQueryWebsocket([$upsertChannel], $headers);

        $this->assertConnectionStatusIfSupported($clientCreate);
        $this->assertConnectionStatusIfSupported($clientUpdate);
        $this->assertConnectionStatusIfSupported($clientUpsert);

        $documentId = Id::unique();
        $this->createActor($databaseId, $collectionId, $documentId, 'Chris Evans');

        // Create event delivers only to the .create subscriber.
        $createEvent = json_decode($clientCreate->receive(), true);
        $this->assertEquals('event', $createEvent['type']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$documentId}.create",
            $createEvent['data']['events']
        );
        $this->assertEquals('Chris Evans', $createEvent['data']['payload']['name']);

        try {
            $clientUpdate->receive();
            $this->fail('Update subscriber should not receive a create event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        try {
            $clientUpsert->receive();
            $this->fail('Upsert subscriber should not receive a create event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Update fires update events; only the .update subscriber should hear them.
        $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'data' => ['name' => 'Chris Evans 2'],
        ]);

        $updateEvent = json_decode($clientUpdate->receive(), true);
        $this->assertEquals('event', $updateEvent['type']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$documentId}.update",
            $updateEvent['data']['events']
        );
        $this->assertEquals('Chris Evans 2', $updateEvent['data']['payload']['name']);

        try {
            $clientCreate->receive();
            $this->fail('Create subscriber should not receive an update event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        try {
            $clientUpsert->receive();
            $this->fail('Upsert subscriber should not receive an update event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // PUT bulk upsert fires upsert events; only the .upsert subscriber should hear them.
        $this->client->call(Client::METHOD_PUT, "/databases/{$databaseId}/collections/{$collectionId}/documents", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'documents' => [
                [
                    '$id' => Id::unique(),
                    'name' => 'Robert Downey Jr.',
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::any()),
                        Permission::delete(Role::any()),
                    ],
                ],
            ],
        ]);

        $upsertEvent = json_decode($clientUpsert->receive(), true);
        $this->assertEquals('event', $upsertEvent['type']);
        $this->assertContains(
            "databases.{$databaseId}.collections.*.documents.*.upsert",
            $upsertEvent['data']['events']
        );

        try {
            $clientCreate->receive();
            $this->fail('Create subscriber should not receive an upsert event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        try {
            $clientUpdate->receive();
            $this->fail('Update subscriber should not receive an upsert event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientCreate->close();
        $clientUpdate->close();
        $clientUpsert->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterByDocumentId(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->createActorsCollection();

        // Use a known custom ID so the .id.action channel can be subscribed before the
        // document exists. Without this the channel name can't be predicted.
        $watchedId = 'actor-watched';
        $idCreateChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}.create";

        $clientWatched = $this->getQueryWebsocket([$idCreateChannel], $headers);
        $connected = $this->assertConnectionStatusIfSupported($clientWatched);
        if ($connected !== null) {
            $this->assertContains($idCreateChannel, $connected['data']['channels']);
        }

        // Creating a *different* document should not trigger the watched-id subscription.
        $this->createActor($databaseId, $collectionId, Id::unique(), 'Other Actor');

        try {
            $clientWatched->receive();
            $this->fail('Subscriber to .{id}.create should not receive events for a different document.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        // Creating the watched document delivers exactly one create event.
        $this->createActor($databaseId, $collectionId, $watchedId, 'Watched Actor');

        $event = json_decode($clientWatched->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}.create",
            $event['data']['events']
        );
        $this->assertEquals($watchedId, $event['data']['payload']['$id']);
        $this->assertEquals('Watched Actor', $event['data']['payload']['name']);

        // Updating the watched document does NOT match — action filter is `create` only.
        $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$collectionId}/documents/{$watchedId}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'data' => ['name' => 'Watched Actor v2'],
        ]);

        try {
            $clientWatched->receive();
            $this->fail('Subscriber to .{id}.create should not receive update events on the same document.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientWatched->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterMultiChannelSubscription(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->createActorsCollection();

        $watchedId = 'actor-multi';
        $idCreateChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}.create";
        $rowsChannel = "databases.{$databaseId}.tables.{$collectionId}.rows";

        // One subscription that listens on both:
        //   1. `databases...documents.{watchedId}.create` — narrow, action-filtered
        //   2. `databases...tables.{collectionId}.rows`   — broad, non-action (tablesdb mirror)
        // A create on the watched document must reach this subscriber via *both* channels.
        $clientMulti = $this->getQueryWebsocket([$idCreateChannel, $rowsChannel], $headers);
        $connected = $this->assertConnectionStatusIfSupported($clientMulti);
        if ($connected !== null) {
            $this->assertContains($idCreateChannel, $connected['data']['channels']);
            $this->assertContains($rowsChannel, $connected['data']['channels']);
        }

        $this->createActor($databaseId, $collectionId, $watchedId, 'Multi Actor');

        $event = json_decode($clientMulti->receive(), true);
        $this->assertEquals('event', $event['type']);
        // The event payload's channels list reports the underlying base channels that
        // the published event carries. Both the broad rows channel and the document
        // channel that the action filter is anchored on should be present.
        $this->assertContains($rowsChannel, $event['data']['channels']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}",
            $event['data']['channels']
        );
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}.create",
            $event['data']['events']
        );
        $this->assertEquals('Multi Actor', $event['data']['payload']['name']);

        // Update on the same doc: the .{id}.create branch is filtered out, but the
        // broad rows channel has no action filter — the subscription still receives
        // the event via that branch (a single delivery, not two).
        $this->client->call(Client::METHOD_PATCH, "/databases/{$databaseId}/collections/{$collectionId}/documents/{$watchedId}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'data' => ['name' => 'Multi Actor v2'],
        ]);

        $update = json_decode($clientMulti->receive(), true);
        $this->assertEquals('event', $update['type']);
        $this->assertContains($rowsChannel, $update['data']['channels']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$watchedId}.update",
            $update['data']['events']
        );

        // No second copy of the same update should arrive — getSubscribers folds
        // multi-channel matches into a single connection delivery.
        try {
            $clientMulti->receive();
            $this->fail('Multi-channel subscriber should receive a single delivery per event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $clientMulti->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterDeliversDeleteEvents(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->createActorsCollection();

        $deleteChannel = "databases.{$databaseId}.collections.{$collectionId}.documents.delete";
        $clientDelete = $this->getQueryWebsocket([$deleteChannel], $headers);
        $connected = $this->assertConnectionStatusIfSupported($clientDelete);
        if ($connected !== null) {
            $this->assertContains($deleteChannel, $connected['data']['channels']);
        }

        $documentId = Id::unique();
        $this->createActor($databaseId, $collectionId, $documentId, 'About To Be Deleted');

        // Create event must not arrive — the action filter is `delete`.
        try {
            $clientDelete->receive();
            $this->fail('Delete subscriber should not receive a create event.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $this->client->call(Client::METHOD_DELETE, "/databases/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $deleteEvent = json_decode($clientDelete->receive(), true);
        $this->assertEquals('event', $deleteEvent['type']);
        $this->assertContains(
            "databases.{$databaseId}.collections.{$collectionId}.documents.{$documentId}.delete",
            $deleteEvent['data']['events']
        );
        $this->assertEquals($documentId, $deleteEvent['data']['payload']['$id']);

        $clientDelete->close();
    }

    #[DataProvider('realtimeQueryTransports')]
    public function testChannelActionFilterUnknownSuffixTreatedAsLiteral(string $transport): void
    {
        $this->realtimeTransport = $transport;

        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->createActorsCollection();

        // An unrecognised suffix is NOT in SUPPORTED_ACTIONS, so parseActionChannel
        // leaves the channel name intact and treats it as a literal channel that no
        // published event ever carries — the subscriber should receive nothing.
        $client = $this->getQueryWebsocket(['documents.bogus'], $headers);
        $connected = $this->assertConnectionStatusIfSupported($client);
        if ($connected !== null) {
            $this->assertContains('documents.bogus', $connected['data']['channels']);
        }

        $documentId = Id::unique();
        $this->createActor($databaseId, $collectionId, $documentId, 'No Bogus Listener');

        $this->client->call(Client::METHOD_DELETE, "/databases/{$databaseId}/collections/{$collectionId}/documents/{$documentId}", array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        try {
            $client->receive();
            $this->fail('Unrecognised action suffix should not deliver any events.');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    public function testInvalidQueryShouldNotSubscribe()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Test 1: Simple invalid query method (contains is not allowed)
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::contains('status', ['active'])->toString(),
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('contains', (string) $response['data']['message']);

        // Test 2: Invalid query method in nested AND query
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::and([
                Query::equal('status', ['active']),
                Query::search('name', 'test') // search is not allowed
            ])->toString(),
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('search', (string) $response['data']['message']);

        // Test 3: Invalid query method in nested OR query
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::or([
                Query::equal('status', ['active']),
                Query::endsWith('name', 'test') // endsWith is not allowed
            ])->toString(),
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('endsWith', (string) $response['data']['message']);

        // Test 4: Deeply nested invalid query (AND -> OR -> invalid)
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::and([
                Query::equal('status', ['active']),
                Query::or([
                    Query::greaterThan('score', 50),
                    Query::startsWith('name', 'test') // startsWith is not allowed
                ])
            ])->toString(),
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('startsWith', (string) $response['data']['message']);

        // Test 5: Multiple invalid 'queries' in nested structure
        $client = $this->getWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::and([
                Query::contains('tags', ['important']), // contains is not allowed
                Query::or([
                    Query::endsWith('email', '@example.com'), // endsWith is not allowed
                    Query::equal('status', ['active'])
                ])
            ])->toString(),
        ]);

        $response = json_decode($client->receive(), true);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        // Should catch the first invalid method encountered
        $this->assertTrue(
            str_contains($response['data']['message'], 'contains') ||
            str_contains($response['data']['message'], 'endsWith')
        );
    }

    public function testProjectChannelWithHeaderOnly()
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Test: project ID only in header, no project query param
        // This simulates a client that only uses x-appwrite-project header
        $client = $this->getWebsocketWithCustomQuery(
            [
                'channels' => ['project']
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = $this->assertConnectionStatusIfSupported($client);
        if ($response !== null) {
            $this->assertContains('project', $response['data']['channels']);
            // Should have default select(['*']) subscription since no project query param
            $this->assertArrayHasKey('subscriptions', $response['data']);
            $this->assertIsArray($response['data']['subscriptions']);
            $this->assertNotEmpty($response['data']['subscriptions']);
        }

        $client->close();

        // Test: project channel with queries, project ID only in header
        $queryArray = [Query::select(['*'])->toString()];
        $clientWithQuery = $this->getWebsocketWithCustomQuery(
            [
                'channels' => ['project'],
                'project' => [
                    0 => [
                        0 => $queryArray[0]
                    ]
                ]
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = $this->assertConnectionStatusIfSupported($clientWithQuery);
        if ($response !== null) {
            $this->assertContains('project', $response['data']['channels']);
            $this->assertArrayHasKey('subscriptions', $response['data']);
            $this->assertIsArray($response['data']['subscriptions']);
            $this->assertNotEmpty($response['data']['subscriptions']);
        }

        $clientWithQuery->close();
    }

    /**
     * Same signature as `RealtimeBase::getWebsocket()`, but:
     * - never sends queries in the URL (avoids URL length limits)
     * - once connected, sends channel/query data using a `type: "subscribe"` message
     */
    private function getSubscribeMessageWebsocket(
        array $channels = [],
        array $headers = [],
        ?string $projectId = null,
        ?array $queries = null,
        int $timeout = 2
    ): WebSocketClient {
        if ($projectId === null) {
            $projectId = $this->getProject()['$id'];
        }

        $queryString = \http_build_query([
            'project' => $projectId,
        ]);

        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => $timeout,
            ]
        );
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        if (empty($channels)) {
            return $client;
        }

        if ($queries === []) {
            $queries = [Query::select(['*'])->toString()];
        }

        $payload = [[
            'channels' => $channels,
        ]];

        if ($queries !== null) {
            $payload[0]['queries'] = $queries;
        }

        $existingSubscriptions = $connected['data']['subscriptions'] ?? [];
        if (!empty($existingSubscriptions)) {
            $payload[0]['subscriptionId'] = $existingSubscriptions[\array_key_first($existingSubscriptions)];
        }

        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => $payload,
        ]));

        $response = \json_decode($client->receive(), true);
        $this->assertEquals('response', $response['type'] ?? null);
        $this->assertEquals('subscribe', $response['data']['to'] ?? null);
        $this->assertTrue($response['data']['success'] ?? false);
        $this->assertArrayHasKey('subscriptions', $response['data']);
        $this->assertIsArray($response['data']['subscriptions']);

        return $client;
    }

    /**
     * Connects (URL has no per-channel queries), then sends a subscribe message with the given query strings.
     * Used to assert server rejects unsupported query methods the same way as URL-based subscriptions.
     *
     * @param  array<int, string>  $queryStrings
     * @return array<string, mixed>
     */
    private function receiveSubscribeMessageResponse(
        array $channels,
        array $headers,
        array $queryStrings
    ): array {
        $projectId = $this->getProject()['$id'];
        $queryString = \http_build_query([
            'project' => $projectId,
        ]);

        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => 2,
            ]
        );
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => [[
                'channels' => $channels,
                'queries' => $queryStrings,
            ]],
        ]));

        $response = \json_decode($client->receive(), true);
        $client->close();

        return $response;
    }

    private function getSubscribeMessageWebsocketWithCustomQuery(array $queryParams, array $headers = [], int $timeout = 2): WebSocketClient
    {
        $queryString = \http_build_query($queryParams);

        return new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => $timeout,
            ]
        );
    }

    /**
     * @param  array<int, array<string, mixed>>  $payloadEntries
     * @return array<string, mixed>
     */
    private function sendSubscribeMessage(WebSocketClient $client, array $payloadEntries): array
    {
        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => $payloadEntries,
        ]));
        $response = \json_decode($client->receive(), true);
        $this->assertEquals('response', $response['type'] ?? null);
        $this->assertEquals('subscribe', $response['data']['to'] ?? null);
        $this->assertTrue($response['data']['success'] ?? false);
        $this->assertArrayHasKey('subscriptions', $response['data']);
        $this->assertIsArray($response['data']['subscriptions']);

        return $response;
    }

    /**
     * @param  array<int, array<string, mixed>>  $payloadEntries
     * @return array<string, mixed>
     */
    private function sendUnsubscribeMessage(WebSocketClient $client, array $payloadEntries): array
    {
        $client->send(\json_encode([
            'type' => 'unsubscribe',
            'data' => $payloadEntries,
        ]));

        return \json_decode($client->receive(), true);
    }

    /**
     * subscriptionId: update with id from connected, create by omitting id, explicit new id,
     * duplicate id in one bulk (last wins), mixed bulk, idempotent repeat, empty queries → select-all.
     */
    public function testSubscribeMessageUpsertCreateAndEdgeCases(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        $queryString = \http_build_query([
            'project' => $projectId,
        ]);
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => 30,
            ]
        );
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);
        $initialResponse = $this->sendSubscribeMessage($client, [[
            'channels' => ['documents'],
            'queries' => [Query::select(['*'])->toString()],
        ]]);
        $initialSubscriptionId = $initialResponse['data']['subscriptions'][0]['subscriptionId'] ?? '';
        $this->assertNotEmpty($initialSubscriptionId);

        $q1 = [Query::equal('status', ['q1'])->toString()];
        $r1 = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $initialSubscriptionId,
            'channels' => ['documents'],
            'queries' => $q1,
        ]]);
        $this->assertCount(1, $r1['data']['subscriptions']);
        $this->assertSame($initialSubscriptionId, $r1['data']['subscriptions'][0]['subscriptionId']);
        $this->assertSame($q1, $r1['data']['subscriptions'][0]['queries']);

        $q2 = [Query::equal('status', ['q2'])->toString()];
        $r2 = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $initialSubscriptionId,
            'channels' => ['documents'],
            'queries' => $q2,
        ]]);
        $this->assertSame($initialSubscriptionId, $r2['data']['subscriptions'][0]['subscriptionId']);
        $this->assertSame($q2, $r2['data']['subscriptions'][0]['queries']);

        $rOmit = $this->sendSubscribeMessage($client, [[
            'channels' => ['documents'],
            'queries' => [Query::equal('status', ['omitted-slot'])->toString()],
        ]]);
        $mintedId = $rOmit['data']['subscriptions'][0]['subscriptionId'];
        $this->assertNotSame($initialSubscriptionId, $mintedId);
        $this->assertNotEmpty($mintedId);

        $explicitNewId = Id::unique();
        $qExplicit = [Query::equal('status', ['explicit'])->toString()];
        $rExplicit = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $explicitNewId,
            'channels' => ['documents'],
            'queries' => $qExplicit,
        ]]);
        $this->assertSame($explicitNewId, $rExplicit['data']['subscriptions'][0]['subscriptionId']);
        $this->assertSame($qExplicit, $rExplicit['data']['subscriptions'][0]['queries']);

        $qFirst = [Query::equal('status', ['dup-a'])->toString()];
        $qSecond = [Query::equal('status', ['dup-b'])->toString()];
        $rDup = $this->sendSubscribeMessage($client, [
            [
                'subscriptionId' => $initialSubscriptionId,
                'channels' => ['documents'],
                'queries' => $qFirst,
            ],
            [
                'subscriptionId' => $initialSubscriptionId,
                'channels' => ['documents'],
                'queries' => $qSecond,
            ],
        ]);
        $this->assertCount(2, $rDup['data']['subscriptions']);
        $this->assertSame($initialSubscriptionId, $rDup['data']['subscriptions'][0]['subscriptionId']);
        $this->assertSame($initialSubscriptionId, $rDup['data']['subscriptions'][1]['subscriptionId']);
        $this->assertSame($qSecond, $rDup['data']['subscriptions'][1]['queries']);

        $rMixed = $this->sendSubscribeMessage($client, [
            [
                'subscriptionId' => $initialSubscriptionId,
                'channels' => ['documents'],
                'queries' => [Query::equal('status', ['mixed-update'])->toString()],
            ],
            [
                'channels' => ['documents'],
                'queries' => [Query::equal('status', ['mixed-new'])->toString()],
            ],
        ]);
        $this->assertCount(2, $rMixed['data']['subscriptions']);
        $this->assertSame($initialSubscriptionId, $rMixed['data']['subscriptions'][0]['subscriptionId']);
        $mixedSecondId = $rMixed['data']['subscriptions'][1]['subscriptionId'];
        $this->assertNotSame($initialSubscriptionId, $mixedSecondId);
        $this->assertNotEmpty($mixedSecondId);

        $rSame = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $initialSubscriptionId,
            'channels' => ['documents'],
            'queries' => [Query::equal('status', ['idempotent'])->toString()],
        ]]);
        $rSameAgain = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $initialSubscriptionId,
            'channels' => ['documents'],
            'queries' => [Query::equal('status', ['idempotent'])->toString()],
        ]]);
        $this->assertSame($rSame['data']['subscriptions'][0]['queries'], $rSameAgain['data']['subscriptions'][0]['queries']);

        $rEmpty = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $initialSubscriptionId,
            'channels' => ['documents'],
            'queries' => [],
        ]]);
        $this->assertCount(1, $rEmpty['data']['subscriptions']);
        $this->assertSame($initialSubscriptionId, $rEmpty['data']['subscriptions'][0]['subscriptionId']);

        $client->close();
    }

    /**
     * Update a subscription's queries/channels by reusing its subscriptionId.
     * Verifies the update takes effect on live event filtering (not just the response echo),
     * sibling subscriptions are untouched, unknown ids upsert as new, empty queries fall
     * back to select-all, and a removed id can be recreated by subscribing again.
     */
    public function testUpdateSubscriptionAndEdgeCases(): void
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        $queryString = \http_build_query(['project' => $projectId]);
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => 10,
            ]
        );
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        $triggerAccountEvent = function () use ($projectId, $session): void {
            $this->client->call(Client::METHOD_PATCH, '/account/name', \array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $session,
            ]), ['name' => 'Update Sub Test ' . \uniqid()]);
        };

        // subA matches current user, subB never matches
        $created = $this->sendSubscribeMessage($client, [
            [
                'channels' => ['account'],
                'queries' => [Query::equal('$id', [$userId])->toString()],
            ],
            [
                'channels' => ['account'],
                'queries' => [Query::equal('$id', ['no-match-initial'])->toString()],
            ],
        ]);
        $subA = $created['data']['subscriptions'][0]['subscriptionId'];
        $subB = $created['data']['subscriptions'][1]['subscriptionId'];
        $this->assertNotSame($subA, $subB);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertSame([$subA], $event['data']['subscriptions']);

        // Swap: A -> non-matching, B -> matching. Same ids returned, server-side filter swaps.
        $swap = $this->sendSubscribeMessage($client, [
            [
                'subscriptionId' => $subA,
                'channels' => ['account'],
                'queries' => [Query::equal('$id', ['no-match-swapped'])->toString()],
            ],
            [
                'subscriptionId' => $subB,
                'channels' => ['account'],
                'queries' => [Query::equal('$id', [$userId])->toString()],
            ],
        ]);
        $this->assertSame($subA, $swap['data']['subscriptions'][0]['subscriptionId']);
        $this->assertSame($subB, $swap['data']['subscriptions'][1]['subscriptionId']);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertSame([$subB], $event['data']['subscriptions']);

        // Sibling isolation: updating only subA must leave subB's matching filter intact.
        $isolation = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $subA,
            'channels' => ['account'],
            'queries' => [Query::equal('$id', [$userId])->toString()],
        ]]);
        $this->assertSame($subA, $isolation['data']['subscriptions'][0]['subscriptionId']);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subA, $subB], $event['data']['subscriptions']);

        // Empty queries on update -> select-all; subA still matches every event on the channel.
        $empty = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $subA,
            'channels' => ['account'],
            'queries' => [],
        ]]);
        $this->assertSame($subA, $empty['data']['subscriptions'][0]['subscriptionId']);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subA, $subB], $event['data']['subscriptions']);

        // Unknown subscriptionId upserts as a new subscription.
        $ghostId = Id::unique();
        $ghost = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $ghostId,
            'channels' => ['account'],
            'queries' => [Query::equal('$id', [$userId])->toString()],
        ]]);
        $this->assertSame($ghostId, $ghost['data']['subscriptions'][0]['subscriptionId']);
        $this->assertNotSame($subA, $ghostId);
        $this->assertNotSame($subB, $ghostId);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subA, $subB, $ghostId], $event['data']['subscriptions']);

        // Update after unsubscribe: subscribing with the removed id recreates it.
        $unsub = $this->sendUnsubscribeMessage($client, [['subscriptionId' => $subA]]);
        $this->assertTrue($unsub['data']['subscriptions'][0]['removed']);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subB, $ghostId], $event['data']['subscriptions']);

        $recreated = $this->sendSubscribeMessage($client, [[
            'subscriptionId' => $subA,
            'channels' => ['account'],
            'queries' => [Query::equal('$id', [$userId])->toString()],
        ]]);
        $this->assertSame($subA, $recreated['data']['subscriptions'][0]['subscriptionId']);

        $triggerAccountEvent();
        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subA, $subB, $ghostId], $event['data']['subscriptions']);

        $client->close();
    }

    public function testUnsubscribeRemovesOnlyMatchingSubscription(): void
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        $queryString = \http_build_query(['project' => $projectId]);
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => $headers,
                'timeout' => 10,
            ]
        );

        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        // Two subscriptions on the `account` channel, both matching the current user
        $r1 = $this->sendSubscribeMessage($client, [[
            'channels' => ['account'],
            'queries' => [Query::equal('$id', [$userId])->toString()],
        ]]);
        $subA = $r1['data']['subscriptions'][0]['subscriptionId'];

        $r2 = $this->sendSubscribeMessage($client, [[
            'channels' => ['account'],
            'queries' => [Query::select(['*'])->toString()],
        ]]);
        $subB = $r2['data']['subscriptions'][0]['subscriptionId'];

        $this->assertNotSame($subA, $subB);

        // Trigger an event -- both subscriptions should match
        $name = 'Unsubscribe Test ' . \uniqid();
        $this->client->call(Client::METHOD_PATCH, '/account/name', \array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), ['name' => $name]);

        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEqualsCanonicalizing([$subA, $subB], $event['data']['subscriptions']);

        // Unsubscribe subA only
        $unsubA = $this->sendUnsubscribeMessage($client, [['subscriptionId' => $subA]]);
        $this->assertEquals('response', $unsubA['type']);
        $this->assertEquals('unsubscribe', $unsubA['data']['to']);
        $this->assertTrue($unsubA['data']['success']);
        $this->assertCount(1, $unsubA['data']['subscriptions']);
        $this->assertSame($subA, $unsubA['data']['subscriptions'][0]['subscriptionId']);
        $this->assertTrue($unsubA['data']['subscriptions'][0]['removed']);

        // Trigger another event -- only subB should match now
        $name = 'Unsubscribe Test ' . \uniqid();
        $this->client->call(Client::METHOD_PATCH, '/account/name', \array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), ['name' => $name]);

        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertSame([$subB], $event['data']['subscriptions']);

        // Idempotent: unsubscribing subA again reports removed=false
        $unsubAgain = $this->sendUnsubscribeMessage($client, [['subscriptionId' => $subA]]);
        $this->assertTrue($unsubAgain['data']['success']);
        $this->assertFalse($unsubAgain['data']['subscriptions'][0]['removed']);

        // Connection is still alive -- ping still works
        $client->send(\json_encode(['type' => 'ping']));
        $pong = \json_decode($client->receive(), true);
        $this->assertEquals('pong', $pong['type']);

        // Invalid payloads are rejected
        $errNonString = $this->sendUnsubscribeMessage($client, [['subscriptionId' => 123]]);
        $this->assertEquals('error', $errNonString['type']);
        $this->assertStringContainsString('subscriptionId', (string) $errNonString['data']['message']);

        $errEmpty = $this->sendUnsubscribeMessage($client, [['subscriptionId' => '']]);
        $this->assertEquals('error', $errEmpty['type']);

        $errMissing = $this->sendUnsubscribeMessage($client, [['channels' => ['foo']]]);
        $this->assertEquals('error', $errMissing['type']);

        $errNonList = $this->sendUnsubscribeMessage($client, ['subscriptionId' => $subB]);
        $this->assertEquals('error', $errNonList['type']);

        // A batch with a valid id followed by an invalid one must be rejected atomically:
        // the valid id must remain subscribed, not be quietly removed before validation fails.
        $partial = $this->sendUnsubscribeMessage($client, [
            ['subscriptionId' => $subB],
            ['subscriptionId' => 999],
        ]);
        $this->assertEquals('error', $partial['type']);

        $name = 'Partial Rejection Test ' . \uniqid();
        $this->client->call(Client::METHOD_PATCH, '/account/name', \array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), ['name' => $name]);

        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertSame([$subB], $event['data']['subscriptions']);

        // Bulk unsubscribe: remaining subB plus a never-existed id -- response mirrors input order
        $bulk = $this->sendUnsubscribeMessage($client, [
            ['subscriptionId' => $subB],
            ['subscriptionId' => 'does-not-exist'],
        ]);
        $this->assertTrue($bulk['data']['success']);
        $this->assertCount(2, $bulk['data']['subscriptions']);
        $this->assertSame($subB, $bulk['data']['subscriptions'][0]['subscriptionId']);
        $this->assertTrue($bulk['data']['subscriptions'][0]['removed']);
        $this->assertSame('does-not-exist', $bulk['data']['subscriptions'][1]['subscriptionId']);
        $this->assertFalse($bulk['data']['subscriptions'][1]['removed']);

        $client->close();
    }

    public function testSubscribeLimits(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . \http_build_query(['project' => $projectId]),
            [
                'headers' => [
                    'origin' => 'http://localhost',
                    'cookie' => 'a_session_' . $projectId . '=' . $session,
                ],
                'timeout' => 10,
            ]
        );
        $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);

        $send = function (string $type, array $data) use ($client): array {
            $client->send(\json_encode(['type' => $type, 'data' => $data]));
            return \json_decode($client->receive(), true);
        };
        $select = Query::select(['*'])->toString();

        /**
         * Test for FAILURE
         */
        $tooManyChannels = $send('subscribe', [['channels' => \array_fill(0, APP_LIMIT_ARRAY_PARAMS_SIZE + 1, 'documents')]]);
        $this->assertSame('error', $tooManyChannels['type']);
        $this->assertSame(1003, $tooManyChannels['data']['code']);
        $this->assertStringContainsString('channels must contain at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' channels.', (string) $tooManyChannels['data']['message']);

        $tooManyQueries = $send('subscribe', [['channels' => ['documents'], 'queries' => \array_fill(0, APP_LIMIT_ARRAY_PARAMS_SIZE + 1, $select)]]);
        $this->assertSame('error', $tooManyQueries['type']);
        $this->assertStringContainsString('queries must contain at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' queries.', (string) $tooManyQueries['data']['message']);

        $tooManySubscriptions = $send('subscribe', \array_fill(0, APP_LIMIT_REALTIME_SUBSCRIPTIONS + 1, ['channels' => ['documents']]));
        $this->assertSame('error', $tooManySubscriptions['type']);
        $this->assertStringContainsString('Payload must contain at most ' . APP_LIMIT_REALTIME_SUBSCRIPTIONS . ' subscriptions.', (string) $tooManySubscriptions['data']['message']);

        $tooManyUnsubscribes = $send('unsubscribe', \array_fill(0, APP_LIMIT_REALTIME_SUBSCRIPTIONS + 1, ['subscriptionId' => 'sub']));
        $this->assertSame('error', $tooManyUnsubscribes['type']);
        $this->assertStringContainsString('Payload must contain at most ' . APP_LIMIT_REALTIME_SUBSCRIPTIONS . ' subscriptions.', (string) $tooManyUnsubscribes['data']['message']);

        /**
         * Test for SUCCESS
         */
        $full = $this->sendSubscribeMessage($client, \array_fill(0, APP_LIMIT_REALTIME_SUBSCRIPTIONS, ['channels' => ['documents']]));
        $this->assertCount(APP_LIMIT_REALTIME_SUBSCRIPTIONS, $full['data']['subscriptions']);
        $subscriptionId = $full['data']['subscriptions'][0]['subscriptionId'];

        /**
         * Test for FAILURE
         */
        $overLimit = $send('subscribe', [['channels' => ['documents']]]);
        $this->assertSame('error', $overLimit['type']);
        $this->assertSame(1003, $overLimit['data']['code']);
        $this->assertSame('Connection must have at most ' . APP_LIMIT_REALTIME_SUBSCRIPTIONS . ' subscriptions. Unsubscribe from some before subscribing to more.', $overLimit['data']['message']);

        /**
         * Test for SUCCESS
         */
        // The connection stays open, and unsubscribing makes room.
        $unsubscribed = $send('unsubscribe', [['subscriptionId' => $full['data']['subscriptions'][1]['subscriptionId']]]);
        $this->assertTrue($unsubscribed['data']['subscriptions'][0]['removed']);

        // Adding channels to an existing subscription does not count as a new one.
        $added = $this->sendSubscribeMessage($client, [['subscriptionId' => $subscriptionId, 'channels' => ['files']]]);
        $this->assertSame(['files'], $added['data']['subscriptions'][0]['channels']);

        /**
         * Test for FAILURE
         */
        // Channels added under the same id count towards that subscription's limit.
        $channels = \array_map(fn (int $i) => 'documents.' . $i, \range(1, APP_LIMIT_ARRAY_PARAMS_SIZE - 1));
        $tooManyAdded = $send('subscribe', [['subscriptionId' => $subscriptionId, 'channels' => $channels]]);
        $this->assertSame('error', $tooManyAdded['type']);
        $this->assertSame('Subscription "' . $subscriptionId . '" must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' channels.', $tooManyAdded['data']['message']);

        /**
         * Test for SUCCESS
         */
        $unsubscribed = $send('unsubscribe', [['subscriptionId' => $subscriptionId]]);
        $this->assertTrue($unsubscribed['data']['subscriptions'][0]['removed']);
        $this->sendSubscribeMessage($client, [['channels' => ['documents']]]);

        $client->close();
    }

    public function testSubscribeTotals(): void
    {
        $user = $this->getUser();
        $projectId = $this->getProject()['$id'];
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . \http_build_query(['project' => $projectId]),
            [
                'headers' => [
                    'origin' => 'http://localhost',
                    'cookie' => 'a_session_' . $projectId . '=' . ($user['session'] ?? ''),
                ],
                'timeout' => 10,
            ]
        );
        $this->assertSame('connected', \json_decode($client->receive(), true)['type'] ?? null);

        $send = function (array $data) use ($client): array {
            $client->send(\json_encode(['type' => 'subscribe', 'data' => $data]));
            return \json_decode($client->receive(), true);
        };
        $channels = fn (string $prefix, int $count) => \array_map(fn (int $i) => $prefix . $i, \range(1, $count));
        $equals = fn (int $count) => \array_map(fn (int $i) => Query::equal('f' . $i, ['x'])->toString(), \range(1, $count));
        // Split each total across two subscriptions, so the connection is exactly at its limits.
        $channelsA = \intdiv(APP_LIMIT_REALTIME_CHANNELS, 2);
        $queriesA = \intdiv(APP_LIMIT_REALTIME_QUERIES, 2);

        /**
         * Test for SUCCESS
         */
        $first = $this->sendSubscribeMessage($client, [
            ['subscriptionId' => 'a', 'channels' => $channels('documents.a', $channelsA), 'queries' => $equals($queriesA)],
            ['subscriptionId' => 'b', 'channels' => $channels('documents.b', APP_LIMIT_REALTIME_CHANNELS - $channelsA), 'queries' => $equals(APP_LIMIT_REALTIME_QUERIES - $queriesA)],
        ]);
        $this->assertCount(2, $first['data']['subscriptions']);

        /**
         * Test for FAILURE
         */
        $tooManyChannels = $send([['channels' => ['files']]]);
        $this->assertSame('error', $tooManyChannels['type']);
        $this->assertSame(1003, $tooManyChannels['data']['code']);
        $this->assertSame('Connection must have at most ' . APP_LIMIT_REALTIME_CHANNELS . ' channels across its subscriptions. Unsubscribe from some before subscribing to more.', $tooManyChannels['data']['message']);

        $tooManyQueries = $send([['subscriptionId' => 'b', 'channels' => [], 'queries' => $equals(APP_LIMIT_REALTIME_QUERIES - $queriesA + 1)]]);
        $this->assertSame('error', $tooManyQueries['type']);
        $this->assertSame('Connection must have at most ' . APP_LIMIT_REALTIME_QUERIES . ' queries across its subscriptions. Unsubscribe from some before subscribing to more.', $tooManyQueries['data']['message']);

        $tooManyValues = $send([['subscriptionId' => 'b', 'channels' => [], 'queries' => [Query::equal('id', $channels('v', APP_LIMIT_ARRAY_PARAMS_SIZE + 1))->toString()]]]);
        $this->assertSame('error', $tooManyValues['type']);
        $this->assertStringContainsString('A query must have at most ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' values.', (string) $tooManyValues['data']['message']);

        $tooLong = $send([['subscriptionId' => 'b', 'channels' => [], 'queries' => [Query::equal('id', [\str_repeat('x', APP_LIMIT_ARRAY_ELEMENT_SIZE)])->toString()]]]);
        $this->assertSame('error', $tooLong['type']);
        $this->assertStringContainsString('A query must be at most ' . APP_LIMIT_ARRAY_ELEMENT_SIZE . ' characters long.', (string) $tooLong['data']['message']);

        /**
         * Test for SUCCESS
         */
        // Subscribing again replaces a subscription's queries, so lowering one makes room in another.
        $this->sendSubscribeMessage($client, [['subscriptionId' => 'a', 'channels' => [], 'queries' => $equals(1)]]);
        $this->sendSubscribeMessage($client, [['subscriptionId' => 'b', 'channels' => [], 'queries' => $equals(APP_LIMIT_REALTIME_QUERIES - 1)]]);

        $client->close();
    }

    public function testInvalidQueryShouldNotSubscribeWithMessage(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        // Test 1: Simple invalid query method (contains is not allowed)
        $response = $this->receiveSubscribeMessageResponse(['documents'], $headers, [
            Query::contains('status', ['active'])->toString(),
        ]);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('contains', (string) $response['data']['message']);

        // Test 2: Invalid query method in nested AND query
        $response = $this->receiveSubscribeMessageResponse(['documents'], $headers, [
            Query::and([
                Query::equal('status', ['active']),
                Query::search('name', 'test'),
            ])->toString(),
        ]);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('search', (string) $response['data']['message']);

        // Test 3: Invalid query method in nested OR query
        $response = $this->receiveSubscribeMessageResponse(['documents'], $headers, [
            Query::or([
                Query::equal('status', ['active']),
                Query::endsWith('name', 'test'),
            ])->toString(),
        ]);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('endsWith', (string) $response['data']['message']);

        // Test 4: Deeply nested invalid query (AND -> OR -> invalid)
        $response = $this->receiveSubscribeMessageResponse(['documents'], $headers, [
            Query::and([
                Query::equal('status', ['active']),
                Query::or([
                    Query::greaterThan('score', 50),
                    Query::startsWith('name', 'test'),
                ]),
            ])->toString(),
        ]);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertStringContainsString('startsWith', (string) $response['data']['message']);

        // Test 5: Multiple invalid 'queries' in nested structure
        $response = $this->receiveSubscribeMessageResponse(['documents'], $headers, [
            Query::and([
                Query::contains('tags', ['important']),
                Query::or([
                    Query::endsWith('email', '@example.com'),
                    Query::equal('status', ['active']),
                ]),
            ])->toString(),
        ]);
        $this->assertEquals('error', $response['type']);
        $this->assertStringContainsString('not supported in Realtime queries', (string) $response['data']['message']);
        $this->assertTrue(
            \str_contains($response['data']['message'], 'contains') ||
            \str_contains($response['data']['message'], 'endsWith')
        );
    }

    public function testConnectionJWTWithMessage(): void
    {
        $user = $this->getUser();
        $userId = $user['$id'] ?? '';
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Mint a JWT for the authenticated user.
        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);
        $jwt = $response['body']['jwt'];

        /**
         * Test for SUCCESS - JWT via x-appwrite-jwt header.
         * Connection authenticates at handshake time; the `connected` payload carries the user.
         */
        $client = $this->getSubscribeMessageWebsocketWithCustomQuery([
            'project' => $projectId,
        ], [
            'origin' => 'http://localhost',
            'x-appwrite-jwt' => $jwt,
        ]);
        $connected = \json_decode($client->receive(), true);

        $this->assertEquals('connected', $connected['type'] ?? null);
        $this->assertNotEmpty($connected['data']['user']);
        $this->assertEquals($userId, $connected['data']['user']['$id']);

        // The authenticated user can subscribe to their account channel.
        $subscribe = $this->sendSubscribeMessage($client, [[
            'channels' => ['account'],
        ]]);
        $this->assertContains('account', $subscribe['data']['subscriptions'][0]['channels']);

        $client->close();

        /**
         * Test for SUCCESS - JWT via ?jwt= query string.
         */
        $client = $this->getSubscribeMessageWebsocketWithCustomQuery([
            'project' => $projectId,
            'jwt' => $jwt,
        ], [
            'origin' => 'http://localhost',
        ]);
        $connected = \json_decode($client->receive(), true);

        $this->assertEquals('connected', $connected['type'] ?? null);
        $this->assertNotEmpty($connected['data']['user']);
        $this->assertEquals($userId, $connected['data']['user']['$id']);

        $subscribe = $this->sendSubscribeMessage($client, [[
            'channels' => ['account'],
        ]]);
        $this->assertContains('account', $subscribe['data']['subscriptions'][0]['channels']);

        $client->close();

        /**
         * Test for FAILURE - invalid JWT via query string is rejected at handshake.
         */
        $client = $this->getSubscribeMessageWebsocketWithCustomQuery([
            'project' => $projectId,
            'jwt' => 'invalid-token',
        ], [
            'origin' => 'http://localhost',
        ]);
        $error = \json_decode($client->receive(), true);

        $this->assertEquals('error', $error['type'] ?? null);
        $this->assertEquals(401, $error['data']['code']); // USER_JWT_INVALID

        \usleep(250000); // 250ms
        $this->expectException(ConnectionException::class); // server should disconnect
        $client->close();
    }

    public function testProjectChannelWithHeaderOnlyWithMessage(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $client = $this->getSubscribeMessageWebsocketWithCustomQuery(
            [
                'project' => $projectId,
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = \json_decode($client->receive(), true);
        $this->assertSame('connected', $response['type']);
        $subscribeResponse = $this->sendSubscribeMessage($client, [[
            'channels' => ['project'],
            'queries' => [Query::select(['*'])->toString()],
        ]]);
        $this->assertCount(1, $subscribeResponse['data']['subscriptions']);
        $this->assertSame(['project'], $subscribeResponse['data']['subscriptions'][0]['channels']);

        $client->close();

        $clientWithQuery = $this->getSubscribeMessageWebsocketWithCustomQuery(
            [
                'project' => $projectId,
            ],
            [
                'origin' => 'http://localhost',
                'cookie' => 'a_session_' . $projectId . '=' . $session,
                'x-appwrite-project' => $projectId,
            ]
        );

        $response = \json_decode($clientWithQuery->receive(), true);
        $this->assertSame('connected', $response['type']);
        $subscribeResponseWithQuery = $this->sendSubscribeMessage($clientWithQuery, [[
            'channels' => ['project'],
            'queries' => [Query::select(['*'])->toString()],
        ]]);
        $this->assertCount(1, $subscribeResponseWithQuery['data']['subscriptions']);
        $this->assertSame(['project'], $subscribeResponseWithQuery['data']['subscriptions'][0]['channels']);

        $clientWithQuery->close();
    }

    public function testQueryMessageFiltersEvents(): void
    {
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $userId = $user['$id'] ?? '';
        $projectId = $this->getProject()['$id'];

        // Setup database and collection
        $database = $this->client->call(Client::METHOD_POST, '/databases', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'databaseId' => Id::unique(),
            'name' => 'Query Message Test DB',
        ]);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'collectionId' => Id::unique(),
            'name' => 'Query Message Test Collection',
            'permissions' => [
                Permission::create(Role::user($userId)),
            ],
            'documentSecurity' => true,
        ]);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'key' => 'status',
            'size' => 256,
            'required' => false,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $projectId) {
            $response = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/status', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));
            $this->assertEquals('available', $response['body']['status']);
        }, 30000, 250);

        $targetDocumentId = Id::unique();
        $otherDocumentId = Id::unique();

        $client = $this->getSubscribeMessageWebsocket(['documents'], [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], null, [
            Query::equal('$id', [$targetDocumentId])->toString(),
        ]);

        // Create matching document - should receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $targetDocumentId,
            'data' => [
                'status' => 'active',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $event = \json_decode($client->receive(), true);
        $this->assertEquals('event', $event['type']);
        $this->assertEquals($targetDocumentId, $event['data']['payload']['$id']);

        // Create non-matching document - should NOT receive event
        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'documentId' => $otherDocumentId,
            'data' => [
                'status' => 'inactive',
            ],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        try {
            $client->receive();
            $this->fail('Expected TimeoutException - event should be filtered by updated query');
        } catch (TimeoutException $e) {
            $this->addToAssertionCount(1);
        }

        $client->close();
    }

    /**
     * Create a database + collection (Role::any) with a string attribute, BEFORE the
     * tail connection opens, so the setup events don't appear in the tail.
     *
     * @return array{databaseId:string, collectionId:string}
     */
    private function setupTailCollection(): array
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Tail DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Actors',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);

        $this->assertEventually(function () use ($databaseId, $collectionId, $headers) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', $headers);
            $this->assertEquals(200, $attribute['headers']['status-code']);
            $this->assertEquals('available', $attribute['body']['status']);
        }, 120000, 500);

        return ['databaseId' => $databaseId, 'collectionId' => $collectionId];
    }

    /**
     * Open a console connection (root session, or a console JWT when given) in message
     * mode and subscribe to a `console.tail.<projectId>` channel with optional filter queries.
     *
     * @param array<int,string> $queries
     */
    private function openConsoleTail(string $targetProjectId, array $queries = [], string $subscriptionId = 'tail-1', ?string $jwt = null): WebSocketClient
    {
        $queryString = \http_build_query(['project' => 'console']);
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => [
                    'origin' => 'http://localhost',
                    ...($jwt === null
                        ? ['cookie' => 'a_session_console=' . $this->getRoot()['session']]
                        : ['x-appwrite-jwt' => $jwt]),
                ],
                'timeout' => 10,
            ]
        );

        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        $sub = ['channels' => ['console.tail.' . $targetProjectId], 'subscriptionId' => $subscriptionId];
        if (!empty($queries)) {
            $sub['queries'] = $queries;
        }

        $client->send(\json_encode(['type' => 'subscribe', 'data' => [$sub]]));

        $response = \json_decode($client->receive(), true);
        $this->assertEquals('response', $response['type'] ?? null);
        $this->assertEquals('subscribe', $response['data']['to'] ?? null);
        $this->assertTrue($response['data']['success'] ?? false);

        return $client;
    }

    /**
     * Receive frames until a `console.tail` event arrives, returning its payload (an
     * array of compact frames). Skips the periodic `console.tail.stats` counter frames.
     *
     * @return array<int,array<string,mixed>>
     */
    private function receiveTailFrames(WebSocketClient $client, int $maxFrames = 5): array
    {
        for ($i = 0; $i < $maxFrames; $i++) {
            $message = \json_decode($client->receive(), true);
            $this->assertEquals('event', $message['type']);
            if (($message['data']['events'][0] ?? null) === 'console.tail') {
                return $message['data']['payload'];
            }
        }
        $this->fail('No console.tail event frame received.');
    }

    public function testConsoleTailReceivesCompactMetadata(): void
    {
        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->setupTailCollection();

        $projectId = $this->getProject()['$id'];
        $client = $this->openConsoleTail($projectId);

        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'documentId' => Id::unique(),
            'data' => ['name' => 'Spiderman'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        $frames = $this->receiveTailFrames($client);

        $match = null;
        foreach ($frames as $frame) {
            if (($frame['resourceId'] ?? null) === $documentId) {
                $match = $frame;
                break;
            }
        }

        $this->assertNotNull($match, 'document.create not present in tail: ' . \json_encode($frames));
        $this->assertSame('databases', $match['type']);
        $this->assertSame('create', $match['action']);
        $this->assertSame($databaseId, $match['databaseId']);
        $this->assertSame($collectionId, $match['collectionId']);
        // Compact: no full document body, and no scope ids from other resource types.
        $this->assertArrayNotHasKey('name', $match);
        $this->assertArrayNotHasKey('functionId', $match);
        $this->assertArrayNotHasKey('bucketId', $match);

        $client->close();
    }

    public function testConsoleTailEndsWithJwt(): void
    {
        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->setupTailCollection();
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'duration' => 2,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $jwt = $response['body']['jwt'];

        $client = $this->openConsoleTail($projectId, jwt: $jwt);

        // Expiry fires no event; wait until the HTTP API refuses the JWT.
        $this->assertEventually(function () use ($jwt) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'x-appwrite-project' => 'console',
                'x-appwrite-jwt' => $jwt,
            ]);
            $this->assertEquals(401, $response['headers']['status-code']);
        });

        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'documentId' => Id::unique(),
            'data' => ['name' => 'Spiderman'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);

        /**
         * Test for FAILURE - no tail frames after expiry, then a 401 and the socket closes
         */
        $frames = [];
        while ($client->isConnected() && \count($frames) < 10) {
            try {
                $frames[] = \json_decode($client->receive(), true);
            } catch (TimeoutException) {
                $this->fail('Timed out waiting for the server to close the socket. Frames: ' . \json_encode($frames));
            } catch (ConnectionException) {
                // Socket closed by the server
                break;
            }
        }

        $this->assertFalse($client->isConnected(), 'Server did not close the socket. Frames: ' . \json_encode($frames));
        foreach ($frames as $frame) {
            $this->assertNotEquals('console.tail', $frame['data']['events'][0] ?? null, 'Tail delivered after expiry: ' . \json_encode($frames));
        }
        $last = \end($frames);
        $this->assertEquals('error', $last['type'] ?? null);
        $this->assertEquals(401, $last['data']['code'] ?? null);
    }

    public function testConsoleTailServerSideFilter(): void
    {
        ['databaseId' => $databaseId, 'collectionId' => $collectionId] = $this->setupTailCollection();

        $projectId = $this->getProject()['$id'];
        // Only deletes should reach this tail.
        $client = $this->openConsoleTail($projectId, [Query::equal('action', ['delete'])->toString()]);

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // create — must be filtered out (never reaches the token bucket).
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', $headers, [
            'documentId' => Id::unique(),
            'data' => ['name' => 'Ironman'],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        // delete — must pass the filter.
        $deleted = $this->client->call(Client::METHOD_DELETE, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents/' . $documentId, $headers);
        $this->assertEquals(204, $deleted['headers']['status-code']);

        $frames = $this->receiveTailFrames($client);

        foreach ($frames as $frame) {
            $this->assertSame('delete', $frame['action'], 'filter leaked a non-delete event: ' . \json_encode($frame));
        }
        $deleteFrames = \array_filter($frames, fn ($f) => ($f['resourceId'] ?? null) === $documentId);
        $this->assertNotEmpty($deleteFrames, 'expected the delete event in the tail');

        $client->close();
    }

    public function testConsoleTailUnauthorizedProjectIsRejected(): void
    {
        $queryString = \http_build_query(['project' => 'console']);
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => [
                    'origin' => 'http://localhost',
                    'cookie' => 'a_session_console=' . $this->getRoot()['session'],
                ],
                'timeout' => 10,
            ]
        );

        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        // A project the console user's team does not own (does not exist) → policy violation.
        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => [['channels' => ['console.tail.nonexistentproject'], 'subscriptionId' => 'tail-x']],
        ]));

        // A 1008 policy violation sends the error frame and then closes the connection.
        // Depending on flush/close timing the client may read the error frame, or the
        // socket may already be dead — both are valid rejections. What must NOT happen
        // is a successful `response` subscription.
        try {
            $response = \json_decode($client->receive(), true);
            $this->assertEquals('error', $response['type'] ?? null);
            $this->assertEquals(1008, $response['data']['code'] ?? null);
        } catch (ConnectionException) {
            $this->addToAssertionCount(1);
        }

        // close() can itself throw on an already-closed socket — best effort.
        try {
            $client->close();
        } catch (ConnectionException) {
            // already closed by the server
        }
    }

    public function testConsoleTailSeesEventsNotReadableByTheConsoleUser(): void
    {
        // The tail authorizes the *viewer* by team membership at subscribe time and then
        // forwards every project event regardless of the resource's read ACL. A document
        // readable only by some OTHER user (not `any`, not the console user) must still
        // appear in the console tail.
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $database = $this->client->call(Client::METHOD_POST, '/databases', $headers, [
            'databaseId' => Id::unique(),
            'name' => 'Tail ACL DB',
        ]);
        $this->assertEquals(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        // documentSecurity ON and NO read(any) at the collection level, so the only read
        // grant comes from the document's own (restricted) permission.
        $collection = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections', $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Secrets',
            'documentSecurity' => true,
            'permissions' => [Permission::create(Role::any())],
        ]);
        $this->assertEquals(201, $collection['headers']['status-code']);
        $collectionId = $collection['body']['$id'];

        $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/string', $headers, [
            'key' => 'name',
            'size' => 256,
            'required' => true,
        ]);
        $this->assertEventually(function () use ($databaseId, $collectionId, $headers) {
            $attribute = $this->client->call(Client::METHOD_GET, '/databases/' . $databaseId . '/collections/' . $collectionId . '/attributes/name', $headers);
            $this->assertEquals(200, $attribute['headers']['status-code']);
            $this->assertEquals('available', $attribute['body']['status']);
        }, 120000, 500);

        $client = $this->openConsoleTail($projectId);

        // Read restricted to a user that is NOT the console user → the console viewer
        // could never read this document directly, yet the tail must surface its event.
        $document = $this->client->call(Client::METHOD_POST, '/databases/' . $databaseId . '/collections/' . $collectionId . '/documents', $headers, [
            'documentId' => Id::unique(),
            'data' => ['name' => 'top secret'],
            'permissions' => [Permission::read(Role::user('not-the-console-user'))],
        ]);
        $this->assertEquals(201, $document['headers']['status-code']);
        $documentId = $document['body']['$id'];

        $frames = $this->receiveTailFrames($client);

        $match = null;
        foreach ($frames as $frame) {
            if (($frame['resourceId'] ?? null) === $documentId) {
                $match = $frame;
                break;
            }
        }

        $this->assertNotNull($match, 'restricted-read document.create not present in tail: ' . \json_encode($frames));
        $this->assertSame('databases', $match['type']);
        $this->assertSame('create', $match['action']);
        $this->assertArrayNotHasKey('name', $match); // still no document body

        $client->close();
    }

    public function testProjectConnectionCannotTail(): void
    {
        // A normal project websocket (not the console project) must not be able to tail,
        // even for a team member — only the console connection may. Expect a 1008 reject.
        $user = $this->getUser();
        $session = $user['session'] ?? '';
        $projectId = $this->getProject()['$id'];

        $queryString = \http_build_query(['project' => $projectId]); // NOT console
        $client = new WebSocketClient(
            'ws://appwrite.test/v1/realtime?' . $queryString,
            [
                'headers' => [
                    'origin' => 'http://localhost',
                    'cookie' => 'a_session_' . $projectId . '=' . $session,
                ],
                'timeout' => 10,
            ]
        );

        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? null);

        $client->send(\json_encode([
            'type' => 'subscribe',
            'data' => [['channels' => ['console.tail.' . $projectId], 'subscriptionId' => 'tail-proj']],
        ]));

        try {
            $response = \json_decode($client->receive(), true);
            $this->assertEquals('error', $response['type'] ?? null);
            $this->assertEquals(1008, $response['data']['code'] ?? null);
        } catch (ConnectionException) {
            $this->addToAssertionCount(1);
        }

        try {
            $client->close();
        } catch (ConnectionException) {
            // already closed by the server
        }
    }
}
