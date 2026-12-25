<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Account;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectConsole;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\Auth\Passkeys\Origin;
use Utopia\Auth\Tests\Passkeys\Authenticator;
use Utopia\Database\Id;

final class AccountConsoleClientTest extends Scope
{
    use AccountBase;
    use ProjectConsole;
    use SideClient;

    public function testCreateRecoveryEmailBranding(): void
    {
        $email = Id::unique() . '@appwrite.io';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Recovery User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email);

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertStringContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);
    }

    public function testQRTokensAreDisabled(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'url' => 'http://localhost/approve',
        ]);

        $this->assertEquals(501, $response['headers']['status-code']);
        $this->assertEquals('user_auth_method_unsupported', $response['body']['type']);
    }

    public function testCreateAccountDeniedMailServer(): void
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        /**
         * Test for FAILURE
         */
        foreach (['/account' => ['password' => 'password'], '/account/tokens/email' => [], '/account/tokens/magic-url' => []] as $path => $params) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers, [
                'userId' => Id::unique(),
                'email' => \uniqid() . '@temporary.webapp.com',
                ...$params,
            ]);

            $this->assertEquals(400, $response['headers']['status-code'], $path);
            $this->assertEquals('user_email_disposable', $response['body']['type'], $path);
        }

        /**
         * Test for SUCCESS
         */
        $email = \uniqid() . '@mailbox.webapp.com';
        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        /**
         * Test for FAILURE of a change to a denied mail server
         */
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', [
            ...$headers,
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session['cookies']['a_session_' . $this->getProject()['$id']],
        ], [
            'email' => \uniqid() . '@temporary.webapp.com',
            'password' => 'password',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('user_email_disposable', $response['body']['type']);
    }

    /**
     * Test that account deletion succeeds even with active team memberships.
     * When the user is the sole owner and only member of a team, the team
     * should be cleaned up automatically.
     */
    public function testDeleteAccountWithMembership(): void
    {
        $email = Id::unique() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        // Create team — user becomes sole owner and only member
        $team = $this->createTeamFixture([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ], [
            'teamId' => 'unique()',
            'name' => 'myteam'
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);

        // Account deletion should succeed even with active membership
        $response = $this->client->call(Client::METHOD_DELETE, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    /**
     * Test that account deletion works when the user has no team memberships.
     */
    public function testDeleteAccountWithoutMembership(): void
    {
        $email = Id::unique() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_DELETE, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testSessionAlert(): void
    {
        $email = uniqid() . 'session-alert@appwrite.io';
        $password = 'password123';
        $name = 'Session Alert Tester';

        // Create a new account
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        // Create first session for the new account
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'user-agent' => 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36',
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        // Create second session for the new account
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'user-agent' => 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36',
        ]), [
            'email' => $email,
            'password' => $password,
        ]);


        // Check the alert email
        $lastEmail = $this->getLastEmailByAddress($email);

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertStringContainsString('Security alert: new session', (string) $lastEmail['subject']);
        $this->assertStringContainsString($response['body']['ip'], (string) $lastEmail['text']); // IP Address
        $this->assertStringContainsString('Unknown', (string) $lastEmail['text']); // Country
        $this->assertStringContainsString($response['body']['clientName'], (string) $lastEmail['text']); // Client name
        $this->assertStringContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);

        // Verify no alert sent in OTP login
        $userId = Id::unique();
        $otpEmail = 'otpuser2-' . $userId . '@appwrite.io';
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'email' => $otpEmail
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertNotEmpty($response['body']['expire']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertStringContainsStringIgnoringCase('New login detected on '. $this->getProject()['name'], $lastEmail['text']);

        $lastEmail = $this->getLastEmailByAddress($otpEmail);

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $otpEmail);
        $this->assertEquals('OTP for ' . $this->getProject()['name'] . ' Login', $lastEmail['subject']);

        // Find 6 concurrent digits in email text - OTP
        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $code = $matches[0][0] ?? '';

        $this->assertNotEmpty($code);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'tokenId' => $userId,
            'secret' => $code
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['userId']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['expire']);
        $this->assertEmpty($response['body']['secret']);

        $lastEmailId = $lastEmail['id'];
        $lastEmail = $this->getLastEmailByAddress($otpEmail);
        $this->assertEquals($lastEmailId, $lastEmail['id']);
    }

    private const array GUEST = [
        'origin' => 'http://localhost',
        'content-type' => 'application/json',
        'x-appwrite-project' => 'console',
    ];

    public function testConsoleSignInWithPasskey(): void
    {
        [$email, $cookie] = $this->createConsoleSession();
        $session = self::GUEST + ['cookie' => 'a_session_console=' . $cookie];

        /**
         * Test for SUCCESS
         */
        $authenticator = new Authenticator();
        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $session, ['name' => 'Laptop']);
        $this->assertSame(201, $challenge['headers']['status-code'], \json_encode($challenge['body']));
        $this->assertSame($email, $challenge['body']['publicKey']['user']['name']);

        // The console's relying party is its own host, and that host is an allowed origin
        $rpId = $challenge['body']['publicKey']['rp']['id'];
        $origin = ($rpId === Origin::LOCALHOST ? 'http://' : 'https://') . $rpId;

        $passkey = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $session, [
            'credential' => $authenticator->register($challenge['body']['publicKey'], $origin),
        ]);
        $this->assertSame(200, $passkey['headers']['status-code'], \json_encode($passkey['body']));

        $token = $this->signIn($authenticator, $origin);
        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', self::GUEST, [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(201, $signedIn['headers']['status-code']);
        $this->assertSame('passkey', $signedIn['body']['provider']);

        $account = $this->client->call(Client::METHOD_GET, '/account', self::GUEST + [
            'cookie' => 'a_session_console=' . $signedIn['cookies']['a_session_console'],
        ]);
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($email, $account['body']['email']);

        /**
         * Test for FAILURE
         */
        // Only the console's own origins may use console passkeys
        $this->assertSame(401, $this->signIn($authenticator, 'https://evil.example.com')['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/passkeys/' . $passkey['body']['$id'], $session);
        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertSame(401, $this->signIn($authenticator, $origin)['headers']['status-code']);
    }

    /**
     * @return array<string, mixed>
     */
    private function signIn(Authenticator $authenticator, string $origin): array
    {
        $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', self::GUEST);
        $this->assertSame(201, $challenge['headers']['status-code'], \json_encode($challenge['body']));

        return $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', self::GUEST, [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $authenticator->authenticate($challenge['body']['publicKey'], $origin),
        ]);
    }

    /**
     * @return array{string, string} email and session cookie of a fresh console account
     */
    private function createConsoleSession(): array
    {
        $email = \uniqid('passkey', true) . \bin2hex(\random_bytes(4)) . '@appwrite.io';

        $user = $this->client->call(Client::METHOD_POST, '/account', self::GUEST, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Passkey User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', self::GUEST, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        return [$email, $session['cookies']['a_session_console']];
    }
}
