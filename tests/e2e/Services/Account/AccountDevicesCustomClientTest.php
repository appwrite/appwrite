<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Account;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\Database\Id;

final class AccountDevicesCustomClientTest extends Scope
{
    use ProjectCustom;
    use SideClient;

    private function createUserWithPassword(string $email, string $password, string $name = 'Switcher'): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    /**
     * @return array{id: string, cookie: string}
     */
    private function createDevice(): array
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;

        $response = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertArrayHasKey($deviceKey, $response['cookies']);

        return ['id' => $response['body']['$id'], 'cookie' => $response['cookies'][$deviceKey]];
    }

    private function signIn(string $deviceCookie, string $email, string $password, array $extra = []): array
    {
        $projectId = $this->getProject()['$id'];

        return $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_device_' . $projectId . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ], \array_merge([
            'email' => $email,
            'password' => $password,
        ], $extra));
    }

    private function getDevice(string $deviceCookie): array
    {
        $projectId = $this->getProject()['$id'];

        return $this->client->call(Client::METHOD_GET, '/account/devices/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_device_' . $projectId . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ]);
    }

    /**
     * Run the mock OAuth2 session flow as a browser would: the given cookies, plus the ones set when
     * the flow started, ride along on the Appwrite hops. Returns the final redirect.
     */
    private function followMockOAuth2Flow(string $cookie, array $params = []): array
    {
        $projectId = $this->getProject()['$id'];
        $headers = ['x-appwrite-project' => $projectId];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/mock', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $cookie,
        ], \array_merge([
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], $params), followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);

        $cookies = \array_filter([$cookie, ...\array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies'])]);
        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        for ($hop = 0; $hop < 3; $hop++) {
            $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $hop === 0 ? $headers : $headers + ['cookie' => \implode('; ', $cookies)], followRedirects: false);
            $this->assertEquals(301, $response['headers']['status-code']);
        }

        return $response;
    }

    private function setAccountDevicesPolicy(bool $enabled): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/account-devices', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'enabled' => $enabled,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testAccountSwitching(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;

        $emailOne = \uniqid() . 'switch1@localhost.test';
        $emailTwo = \uniqid() . 'switch2@localhost.test';
        $password = 'password';

        $this->createUserWithPassword($emailOne, $password, 'Switcher One');
        $this->createUserWithPassword($emailTwo, $password, 'Switcher Two');

        /**
         * Test for SUCCESS - create a device
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertArrayHasKey($deviceKey, $response['cookies']);
        $this->assertEquals('', $response['body']['activeSessionId']);
        $this->assertEquals([], $response['body']['sessions']);
        // The secret travels in the cookie; like a session secret it is a sensitive field, stripped for clients
        $this->assertEmpty($response['body']['secret'] ?? '');

        $deviceId = $response['body']['$id'];
        $deviceCookie = $response['cookies'][$deviceKey];
        $deviceExpire = $response['body']['expire'];

        /**
         * Test for SUCCESS - calling again returns the same device with 201 (DX)
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($deviceId, $response['body']['$id']);

        /**
         * Test for SUCCESS - first session joins the device and becomes active, synchronously:
         * the very next read already shows it.
         */
        $response = $this->signIn($deviceCookie, $emailOne, $password);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('Switcher One', $response['body']['userName']);
        $sessionOneId = $response['body']['$id'];
        $userOneId = $response['body']['userId'];

        // Joining a session rotates the device secret, so the browser carries the re-issued cookie on
        $deviceCookie = $response['cookies'][$deviceKey];

        $response = $this->getDevice($deviceCookie);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($sessionOneId, $response['body']['activeSessionId']);
        $this->assertTrue($response['body']['sessions'][0]['current']);
        $this->assertEquals('Switcher One', $response['body']['sessions'][0]['userName']);

        /**
         * Test for SUCCESS - a second session is allowed (no USER_SESSION_ALREADY_EXISTS) and becomes active
         */
        $response = $this->signIn($deviceCookie, $emailTwo, $password);

        $this->assertEquals(201, $response['headers']['status-code']);
        $sessionTwoId = $response['body']['$id'];
        $userTwoId = $response['body']['userId'];
        $this->assertNotEquals($userOneId, $userTwoId);

        $deviceCookie = $response['cookies'][$deviceKey];

        $response = $this->getDevice($deviceCookie);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['sessions']);
        $this->assertEquals($sessionTwoId, $response['body']['activeSessionId']);

        $names = \array_column($response['body']['sessions'], 'userName', '$id');
        $this->assertEquals('Switcher One', $names[$sessionOneId]);
        $this->assertEquals('Switcher Two', $names[$sessionTwoId]);

        /**
         * Test for SUCCESS - the device lives as long as its newest session: the expiry moved out
         */
        $this->assertGreaterThanOrEqual($deviceExpire, $response['body']['expire']);
        $deviceExpire = $response['body']['expire'];

        /**
         * Test for SUCCESS - switch the active account to the first session
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ], [
            'sessionId' => $sessionOneId,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($sessionOneId, $response['body']['$id']);
        $this->assertTrue($response['body']['current']);
        $this->assertEquals('Switcher One', $response['body']['userName']);
        $this->assertArrayHasKey($sessionKey, $response['cookies']);

        $switchedSessionCookie = $response['cookies'][$sessionKey];

        /**
         * Test for SUCCESS - the rotated session cookie now authenticates as the first user
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $switchedSessionCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userOneId, $response['body']['$id']);

        /**
         * Test for SUCCESS - device reflects the first session as active
         */
        $response = $this->getDevice($deviceCookie);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($sessionOneId, $response['body']['activeSessionId']);

        /**
         * Test for FAILURE - switching to a session the device does not hold
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ], [
            'sessionId' => 'nonexistent',
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_session_not_found', $response['body']['type']);

        /**
         * Test for FAILURE - reading a device without a device cookie
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/devices/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS - deleting the active session leaves the device with none active (by design)
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $sessionOneId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $switchedSessionCookie . '; ' . $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->getDevice($deviceCookie);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('', $response['body']['activeSessionId']);
        $this->assertCount(1, $response['body']['sessions']);

        /**
         * Test for SUCCESS - delete the device, signing out of everything
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/devices/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE - the device is gone
         */
        $response = $this->getDevice($deviceCookie);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_not_found', $response['body']['type']);
    }

    public function testDeviceSecretRotatesWhenASessionJoins(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;

        $emailOne = \uniqid() . 'rotate1@localhost.test';
        $emailTwo = \uniqid() . 'rotate2@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($emailOne, $password, 'Rotate One');
        $this->createUserWithPassword($emailTwo, $password, 'Rotate Two');

        // A device whose secret a third party knows, planted in the browser before anyone signs in
        $planted = $this->createDevice()['cookie'];

        /**
         * Test for SUCCESS - a session joining the device is handed a different device secret
         */
        $response = $this->signIn($planted, $emailOne, $password);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertArrayHasKey($deviceKey, $response['cookies']);
        $sessionOneId = $response['body']['$id'];
        $rotated = $response['cookies'][$deviceKey];
        $this->assertNotEquals($planted, $rotated);

        /**
         * Test for FAILURE - the secret known before the sign-in no longer resolves the device
         */
        $response = $this->getDevice($planted);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_not_found', $response['body']['type']);

        /**
         * Test for FAILURE - so it cannot mint a session cookie for the account that just signed in
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $planted,
            'x-appwrite-project' => $projectId,
        ], [
            'sessionId' => $sessionOneId,
        ]);

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS - the browser, which received the new secret, keeps the device
         */
        $response = $this->getDevice($rotated);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($sessionOneId, $response['body']['activeSessionId']);

        /**
         * Test for SUCCESS - and every later sign-in rotates again, retiring the previous secret
         */
        $response = $this->signIn($rotated, $emailTwo, $password);

        $this->assertEquals(201, $response['headers']['status-code']);
        $again = $response['cookies'][$deviceKey];
        $this->assertNotEquals($rotated, $again);

        $this->assertEquals(404, $this->getDevice($rotated)['headers']['status-code']);

        $response = $this->getDevice($again);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['sessions']);
    }

    public function testDeviceHoldsOneSessionPerUser(): void
    {
        $projectId = $this->getProject()['$id'];
        $sessionKey = 'a_session_' . $projectId;

        $email = \uniqid() . 'twice@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($email, $password);

        $device = $this->createDevice();

        $first = $this->signIn($device['cookie'], $email, $password);
        $this->assertEquals(201, $first['headers']['status-code']);
        $firstSessionId = $first['body']['$id'];
        $firstSessionCookie = $first['cookies'][$sessionKey];
        $device['cookie'] = $first['cookies']['a_device_' . $projectId];

        /**
         * Test for SUCCESS - signing in again as the same user replaces the session instead of adding one
         */
        $second = $this->signIn($device['cookie'], $email, $password);
        $this->assertEquals(201, $second['headers']['status-code']);
        $secondSessionId = $second['body']['$id'];
        $this->assertNotEquals($firstSessionId, $secondSessionId);
        $device['cookie'] = $second['cookies']['a_device_' . $projectId];

        $response = $this->getDevice($device['cookie']);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($secondSessionId, $response['body']['sessions'][0]['$id']);
        $this->assertEquals($secondSessionId, $response['body']['activeSessionId']);

        /**
         * Test for FAILURE - the replaced session is signed out
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $firstSessionCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for SUCCESS - the new session works
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $second['cookies'][$sessionKey],
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testDeviceHidesProviderTokens(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => 'mock',
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $device = $this->createDevice();
        $deviceCookie = $deviceKey . '=' . $device['cookie'];

        // Drive the mock provider back to the success URL, sending the device cookie on every hop as a browser would
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/mock', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $deviceCookie,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);

        // The cookies set when the flow started ride along on the Appwrite hops; the provider never sees them
        $headers = ['x-appwrite-project' => $projectId];
        $appwriteHeaders = $headers + ['cookie' => \implode('; ', [$deviceCookie, ...\array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies'])])];
        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        for ($hop = 0; $hop < 3; $hop++) {
            $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $hop === 0 ? $headers : $appwriteHeaders, followRedirects: false);
            $this->assertEquals(301, $response['headers']['status-code']);
        }
        $this->assertArrayHasKey($sessionKey, $response['cookies']);

        // The OAuth2 session joined the device, rotating its secret: keep the re-issued cookie
        $device['cookie'] = $response['cookies'][$deviceKey];

        // The OAuth2 session holds provider tokens, so the empty values below are redaction, not absence
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionKey . '=' . $response['cookies'][$sessionKey],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('123456', $response['body']['providerAccessToken']);
        $oauthSessionId = $response['body']['$id'];

        $email = \uniqid() . 'provider@localhost.test';
        $this->createUserWithPassword($email, 'password');
        $response = $this->signIn($device['cookie'], $email, 'password');
        $this->assertEquals(201, $response['headers']['status-code']);
        $device['cookie'] = $response['cookies'][$deviceKey];
        $deviceCookie = $deviceKey . '=' . $device['cookie'];

        /**
         * Test for SUCCESS - neither device response carries another account's provider tokens
         */
        $responses = [
            $this->getDevice($device['cookie']),
            $this->client->call(Client::METHOD_POST, '/account/devices', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => $deviceCookie,
            ]),
        ];

        foreach ($responses as $response) {
            $this->assertContains($response['headers']['status-code'], [200, 201]);
            $this->assertCount(2, $response['body']['sessions']);
            $this->assertContains($oauthSessionId, \array_column($response['body']['sessions'], '$id'));

            foreach ($response['body']['sessions'] as $session) {
                $this->assertSame('', $session['providerAccessToken']);
                $this->assertSame('', $session['providerRefreshToken']);
            }
        }
    }

    public function testDeviceAddsOAuth2AccountWithoutLink(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => 'mock',
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // The mock provider always returns the same identity: signing in with it while signed out finds its owner
        $response = $this->followMockOAuth2Flow('');
        $this->assertArrayHasKey($sessionKey, $response['cookies']);
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionKey . '=' . $response['cookies'][$sessionKey],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $ownerId = $response['body']['$id'];

        $email = \uniqid() . 'link@localhost.test';
        $userId = $this->createUserWithPassword($email, 'password');
        $device = $this->createDevice();
        $response = $this->signIn($device['cookie'], $email, 'password');
        $this->assertEquals(201, $response['headers']['status-code']);
        $sessionId = $response['body']['$id'];
        $session = $sessionKey . '=' . $response['cookies'][$sessionKey];
        $device['cookie'] = $response['cookies'][$deviceKey];

        /**
         * Test for FAILURE - by default the flow links the provider to the signed-in user, and another user owns it
         */
        $response = $this->followMockOAuth2Flow($deviceKey . '=' . $device['cookie'] . '; ' . $session);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);
        $this->assertStringContainsString('user_already_exists', \urldecode($response['headers']['location']));
        $this->assertArrayNotHasKey($sessionKey, $response['cookies']);

        /**
         * Test for SUCCESS - without linking, the owner signs in and joins the device next to the signed-in user
         */
        $response = $this->followMockOAuth2Flow($deviceKey . '=' . $device['cookie'] . '; ' . $session, ['link' => false]);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success', $response['headers']['location']);
        $this->assertArrayHasKey($sessionKey, $response['cookies']);
        $this->assertArrayHasKey($deviceKey, $response['cookies']);
        $device['cookie'] = $response['cookies'][$deviceKey];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionKey . '=' . $response['cookies'][$sessionKey],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($ownerId, $response['body']['userId']);
        $ownerSessionId = $response['body']['$id'];

        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($ownerSessionId, $response['body']['activeSessionId']);
        $this->assertEqualsCanonicalizing([$sessionId, $ownerSessionId], \array_column($response['body']['sessions'], '$id'));

        // The user who started the flow is still signed in, with no provider linked to them
        $response = $this->client->call(Client::METHOD_GET, '/account/identities', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $session,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $session,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);
    }

    public function testDeviceDropsSessionsDeletedElsewhere(): void
    {
        $projectId = $this->getProject()['$id'];
        $sessionKey = 'a_session_' . $projectId;

        $emailOne = \uniqid() . 'elsewhere1@localhost.test';
        $emailTwo = \uniqid() . 'elsewhere2@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($emailOne, $password);
        $userTwoId = $this->createUserWithPassword($emailTwo, $password);

        $device = $this->createDevice();

        $first = $this->signIn($device['cookie'], $emailOne, $password);
        $this->assertEquals(201, $first['headers']['status-code']);
        $firstSessionId = $first['body']['$id'];
        $device['cookie'] = $first['cookies']['a_device_' . $projectId];

        $second = $this->signIn($device['cookie'], $emailTwo, $password);
        $this->assertEquals(201, $second['headers']['status-code']);
        $secondSessionId = $second['body']['$id'];
        $device['cookie'] = $second['cookies']['a_device_' . $projectId];

        // Read the device once so it is cached holding both sessions
        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['sessions']);

        /**
         * Test for SUCCESS - user one signs out of the device's (inactive) session from another browser
         */
        $elsewhere = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $emailOne,
            'password' => $password,
        ]);
        $this->assertEquals(201, $elsewhere['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $firstSessionId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $elsewhere['cookies'][$sessionKey],
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for SUCCESS - the device no longer lists the deleted session
         */
        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($secondSessionId, $response['body']['sessions'][0]['$id']);
        $this->assertEquals($userTwoId, $response['body']['sessions'][0]['userId']);

        /**
         * Test for FAILURE - switching to the deleted session is a not-found, not a server error
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_device_' . $projectId . '=' . $device['cookie'],
            'x-appwrite-project' => $projectId,
        ], [
            'sessionId' => $firstSessionId,
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_session_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS - a session deleted through the Users API also leaves the device
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userTwoId . '/sessions/' . $secondSessionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([], $response['body']['sessions']);
    }

    public function testDeviceLivesAsLongAsItsNewestSession(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;

        $email = \uniqid() . 'expire@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($email, $password);

        $device = $this->createDevice();
        $created = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $created['headers']['status-code']);
        $deviceExpire = $created['body']['expire'];

        /**
         * Test for SUCCESS - a short session does not shorten the device
         */
        $short = $this->signIn($device['cookie'], $email, $password, ['duration' => 60]);
        $this->assertEquals(201, $short['headers']['status-code']);
        $this->assertLessThan($deviceExpire, $short['body']['expire']);
        $device['cookie'] = $short['cookies'][$deviceKey];

        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($deviceExpire, $response['body']['expire']);

        /**
         * Test for SUCCESS - a session that outlives the device extends it, and the cookie is re-issued
         * with the rotated secret to match
         */
        $long = $this->signIn($device['cookie'], $email, $password);
        $this->assertEquals(201, $long['headers']['status-code']);
        $this->assertGreaterThan($deviceExpire, $long['body']['expire']);
        $this->assertArrayHasKey($deviceKey, $long['cookies']);
        $this->assertNotEquals($device['cookie'], $long['cookies'][$deviceKey]);
        $device['cookie'] = $long['cookies'][$deviceKey];

        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($long['body']['expire'], $response['body']['expire']);
        $this->assertGreaterThan($deviceExpire, $response['body']['expire']);
        $deviceExpire = $response['body']['expire'];

        /**
         * Test for SUCCESS - refreshing a held session (updateSession) extends the device with it
         */
        $sessionKey = 'a_session_' . $projectId;
        $refreshed = $this->client->call(Client::METHOD_PATCH, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $long['cookies'][$sessionKey] . '; ' . $deviceKey . '=' . $device['cookie'],
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(200, $refreshed['headers']['status-code']);
        $this->assertGreaterThan($deviceExpire, $refreshed['body']['expire']);
        $this->assertArrayHasKey($deviceKey, $refreshed['cookies']);
        // No session joined the device, so the secret stands and only the expiry moved
        $this->assertEquals($device['cookie'], $refreshed['cookies'][$deviceKey]);

        $response = $this->getDevice($device['cookie']);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($refreshed['body']['expire'], $response['body']['expire']);
    }

    public function testDeviceRefusesInvalidatedSessions(): void
    {
        // Invalidating every session is project-wide, so this runs in a project of its own
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $email = \uniqid() . 'invalidated@localhost.test';
        $user = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $device = $this->client->call(Client::METHOD_POST, '/account/devices', $headers);
        $this->assertEquals(201, $device['headers']['status-code']);
        $deviceCookie = $device['cookies'][$deviceKey];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', \array_merge($headers, [
            'cookie' => $deviceKey . '=' . $deviceCookie,
        ]), [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $deviceCookie = $session['cookies'][$deviceKey];

        $invalidated = $this->client->call(Client::METHOD_DELETE, '/project/sessions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ]);
        $this->assertEquals(204, $invalidated['headers']['status-code']);

        /**
         * Test for FAILURE - the device still holds the session, but it can no longer be switched to
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', \array_merge($headers, [
            'cookie' => $deviceKey . '=' . $deviceCookie,
        ]), [
            'sessionId' => $session['body']['$id'],
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_session_not_found', $response['body']['type']);
    }

    public function testDeviceRefusesBlockedUsers(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $email = \uniqid() . 'blocked@localhost.test';
        $userId = $this->createUserWithPassword($email, 'password');
        $deviceCookie = $this->createDevice()['cookie'];

        $session = $this->signIn($deviceCookie, $email, 'password');
        $this->assertEquals(201, $session['headers']['status-code']);
        $deviceCookie = $session['cookies'][$deviceKey];

        $blocked = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'status' => false,
        ]);
        $this->assertEquals(200, $blocked['headers']['status-code']);

        /**
         * Test for FAILURE - the device still holds the session, but its user is blocked
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', \array_merge($headers, [
            'cookie' => $deviceKey . '=' . $deviceCookie,
        ]), [
            'sessionId' => $session['body']['$id'],
        ]);
        $this->assertEquals(403, $response['headers']['status-code']);
        $this->assertEquals('user_blocked', $response['body']['type']);
    }

    public function testAnonymousSessionOnDeviceStartsEmpty(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $email = \uniqid() . 'anonymous@localhost.test';
        $userId = $this->createUserWithPassword($email, 'password');

        $response = $this->client->call(Client::METHOD_PUT, '/users/' . $userId . '/labels', $serverHeaders, [
            'labels' => ['admin'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', $serverHeaders, [
            'number' => '+1' . \random_int(2000000000, 9999999999),
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/impersonator', $serverHeaders, [
            'impersonator' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $device = $this->createDevice();
        $session = $this->signIn($device['cookie'], $email, 'password');
        $this->assertEquals(201, $session['headers']['status-code']);

        /**
         * Test for SUCCESS - the device lets a signed-in caller add an anonymous account,
         * which must not inherit the caller's labels, phone or impersonator flag
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $session['cookies'][$deviceKey] . '; ' . $sessionKey . '=' . $session['cookies'][$sessionKey],
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $anonymousId = $response['body']['userId'];
        $this->assertNotEquals($userId, $anonymousId);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $anonymousId, $serverHeaders);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals([], $response['body']['labels']);
        $this->assertEmpty($response['body']['phone']);
        $this->assertFalse($response['body']['impersonator']);
        $this->assertEmpty($response['body']['email']);

        /**
         * Test for SUCCESS - the caller keeps their own attributes
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $serverHeaders);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(['admin'], $response['body']['labels']);
        $this->assertNotEmpty($response['body']['phone']);
        $this->assertTrue($response['body']['impersonator']);
    }

    public function testFallbackCookiesCarryTheDeviceAndTheSession(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;

        $email = \uniqid() . 'fallback@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($email, $password);

        // No origin: the request is treated as cross-site, so credentials travel in X-Fallback-Cookies
        // instead of cookies, as for a client that blocks third-party cookies
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        /**
         * Test for SUCCESS - the device is handed back through the fallback header
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/devices', $headers);

        $this->assertEquals(201, $response['headers']['status-code']);
        $fallback = \json_decode($response['headers']['x-fallback-cookies'] ?? '', true);
        $this->assertIsArray($fallback);
        $this->assertArrayHasKey($deviceKey, $fallback);
        $deviceFallback = $fallback[$deviceKey];

        /**
         * Test for SUCCESS - signing in on the device returns both the session and the device entries
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', \array_merge($headers, [
            'x-fallback-cookies' => \json_encode([$deviceKey => $deviceFallback]),
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $fallback = \json_decode($response['headers']['x-fallback-cookies'] ?? '', true);
        $this->assertIsArray($fallback);
        $this->assertArrayHasKey($sessionKey, $fallback);
        $this->assertArrayHasKey($deviceKey, $fallback);
        // Joining a session rotated the device secret, so the entry carries the new one
        $this->assertNotEquals($deviceFallback, $fallback[$deviceKey]);
        $deviceFallback = $fallback[$deviceKey];
        $sessionExpire = $response['body']['expire'];

        /**
         * Test for SUCCESS - refreshing the session re-issues the device entry without dropping the session entry
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/sessions/current', \array_merge($headers, [
            'x-fallback-cookies' => \json_encode($fallback),
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual($sessionExpire, $response['body']['expire']);
        $refreshed = \json_decode($response['headers']['x-fallback-cookies'] ?? '', true);
        $this->assertIsArray($refreshed);
        $this->assertArrayHasKey($sessionKey, $refreshed);
        $this->assertArrayHasKey($deviceKey, $refreshed);
        $this->assertEquals($fallback[$sessionKey], $refreshed[$sessionKey]);
        $this->assertEquals($deviceFallback, $refreshed[$deviceKey]);

        /**
         * Test for SUCCESS - a client that replaced its whole fallback set with that header is still signed in
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'x-fallback-cookies' => \json_encode($refreshed),
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($email, $response['body']['email']);

        $response = $this->client->call(Client::METHOD_GET, '/account/devices/current', \array_merge($headers, [
            'x-fallback-cookies' => \json_encode($refreshed),
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
    }

    /**
     * A JWT names the session it was minted from, but holding one is not proof of that
     * session's secret: it is a short-lived, non-exchangeable delegation that function
     * runtimes and app backends routinely hold. Adopting the named session would let any
     * holder trade the token for the device secret, and the device session endpoint would
     * then hand back a full, long-lived session secret for the account.
     */
    public function testDeviceDoesNotAdoptTheSessionNamedInAJwt(): void
    {
        $projectId = $this->getProject()['$id'];
        $deviceKey = 'a_device_' . $projectId;
        $sessionKey = 'a_session_' . $projectId;

        $email = \uniqid() . 'jwtdevice@localhost.test';
        $password = 'password';
        $this->createUserWithPassword($email, $password);

        // A plain sign-in, no device cookie: the session lands on no device, the default
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionId = $session['body']['$id'];
        $sessionCookie = $session['cookies'][$sessionKey];

        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $sessionCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $jwt['headers']['status-code']);
        $this->assertNotEmpty($jwt['body']['jwt']);

        /**
         * Test for SUCCESS - a JWT-only caller still gets a device, but the session the token
         * names is not adopted into it
         */
        $device = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-jwt' => $jwt['body']['jwt'],
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $device['headers']['status-code']);
        $this->assertEquals([], $device['body']['sessions']);
        $this->assertEquals('', $device['body']['activeSessionId']);
        $this->assertArrayHasKey($deviceKey, $device['cookies']);

        $deviceCookie = $device['cookies'][$deviceKey];

        /**
         * Test for FAILURE - so the device secret cannot be traded for a session cookie
         */
        $switch = $this->client->call(Client::METHOD_PATCH, '/account/devices/current/session', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $deviceKey . '=' . $deviceCookie,
            'x-appwrite-project' => $projectId,
        ], [
            'sessionId' => $sessionId,
        ]);

        $this->assertEquals(404, $switch['headers']['status-code']);
        $this->assertEquals('user_device_session_not_found', $switch['body']['type']);
        $this->assertArrayNotHasKey($sessionKey, $switch['cookies']);

        /**
         * Test for SUCCESS - and the session secret the browser holds was not rotated away
         */
        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $sessionCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);

        /**
         * Test for SUCCESS - the session secret itself does adopt, so signing in before the
         * device exists still puts that account on the device
         */
        $adopted = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => $sessionKey . '=' . $sessionCookie,
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $adopted['headers']['status-code']);
        $this->assertCount(1, $adopted['body']['sessions']);
        $this->assertEquals($sessionId, $adopted['body']['sessions'][0]['$id']);
        $this->assertEquals($sessionId, $adopted['body']['activeSessionId']);
    }

    public function testAccountDevicesPolicy(): void
    {
        $projectId = $this->getProject()['$id'];
        $existing = $this->createDevice();

        /**
         * Test for FAILURE - devices cannot be created while the policy is off
         */
        $this->setAccountDevicesPolicy(false);

        // A device created before the policy went off stops resolving with it
        $response = $this->getDevice($existing['cookie']);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_device_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/project/policies/account-devices', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);

        $response = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(501, $response['headers']['status-code']);
        $this->assertEquals('user_auth_method_unsupported', $response['body']['type']);

        /**
         * Test for SUCCESS - and can again once it is back on
         */
        $this->setAccountDevicesPolicy(true);

        $response = $this->client->call(Client::METHOD_POST, '/account/devices', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
    }
}
