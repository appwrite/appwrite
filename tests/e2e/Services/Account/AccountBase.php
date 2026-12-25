<?php

namespace Tests\E2E\Services\Account;

use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\System\System;

trait AccountBase
{
    public function testCreateAccount(): array
    {
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        /**
         * Test for SUCCESS
         */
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

        $id = $response['body']['$id'];

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);
        $this->assertEquals($response['body']['name'], $name);
        $this->assertEquals($response['body']['labels'], []);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertNotEmpty($response['body']['accessedAt']);
        $this->assertArrayHasKey('targets', $response['body']);
        $this->assertEquals($email, $response['body']['targets'][0]['identifier']);
        $this->assertEquals($email, $response['body']['emailCanonical']);
        $this->assertIsBool($response['body']['emailIsFree']);
        $this->assertIsBool($response['body']['emailIsDisposable']);
        $this->assertIsBool($response['body']['emailIsCorporate']);
        $this->assertIsBool($response['body']['emailIsCanonical']);

        // An explicit null for an optional param must fall back to its default, not 500.
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'user@localhost.test',
            'password' => $password,
            'name' => null,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['name']);

        /**
         * Test for FAILURE
         */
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

        $this->assertEquals($response['headers']['status-code'], 409);

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => '',
            'password' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => '',
            'password' => $password,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $shortPassword = 'short';
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => 'shortpass@appwrite.io',
            'password' => $shortPassword
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $longPassword = '';
        for ($i = 0; $i < 257; $i++) { // 256 is the limit
            $longPassword .= 'p';
        }

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => 'longpass@appwrite.io',
            'password' => $longPassword,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        return [
            'id' => $id,
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ];
    }

    /**
     * Regression: the abuse hook stringifies every request param into the
     * rate-limit key. An empty JSON object in the body decodes to a stdClass,
     * which used to be passed straight to the string-only setParam() and threw
     * a TypeError before the action ran. The request must succeed instead of
     * returning a 500.
     */
    public function testCreateAccountWithObjectParam(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => uniqid() . 'objectparam@localhost.test',
            'password' => 'password',
            'name' => 'User Name',
            'metadata' => (object) [], // serializes to `{}`, decoded as stdClass
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
    }

    public function testEmailOTPSession(): void
    {
        $isConsoleProject = $this->getProject()['$id'] === 'console';

        // Use unique email to avoid parallel test collisions
        $otpEmail = 'otpuser-' . uniqid() . '@appwrite.io';

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $otpEmail // userId is optional: the new account gets a random ID
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertNotEmpty($response['body']['expire']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);

        // userId carries the token's ID too, for clients that still redeem with it
        $tokenId = $response['body']['$id'];
        $this->assertSame($tokenId, $response['body']['userId']);

        $lastEmail = $this->getLastEmailByAddress($otpEmail);

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $otpEmail);
        $this->assertEquals('OTP for ' . $this->getProject()['name'] . ' Login', $lastEmail['subject']);

        // FInd 6 concurrent digits in email text - OTP
        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $code = $matches[0][0] ?? '';

        $this->assertNotEmpty($code);
        $this->assertStringContainsStringIgnoringCase('Use OTP ' . $code . ' to sign in to '. $this->getProject()['name'] . '. Expires in 15 minutes.', $lastEmail['text']);

        // The code is bound to the requesting origin for mail clients and autofill
        $this->assertEquals('"' . $code . '"; origin="http://localhost"', $lastEmail['headers']['otp-token'] ?? '');

        // Only Console project has branded logo in email.
        if ($isConsoleProject) {
            $this->assertStringContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);
        } else {
            $this->assertStringNotContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'tokenId' => $tokenId,
            'secret' => $code
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['userId'];
        $this->assertNotSame($tokenId, $userId);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['expire']);
        $this->assertEmpty($response['body']['secret']);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);
        $this->assertEquals($userId, $response['body']['$id']);
        $this->assertTrue($response['body']['emailVerification']);
        $this->assertArrayHasKey('targets', $response['body']);
        $this->assertEquals($otpEmail, $response['body']['targets'][0]['identifier']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'tokenId' => $tokenId,
            'secret' => $code
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        // The email now has an account: the response must not reveal it, so it carries a fresh token ID, not the account's or the caller's
        $alias = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $alias,
            'email' => $otpEmail,
            'phrase' => true
        ]);

        $this->assertEquals($response['headers']['status-code'], 201);
        $this->assertNotEmpty($response['body']['phrase']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertNotSame($userId, $response['body']['$id']);
        $this->assertNotSame($alias, $response['body']['$id']);
        $this->assertSame($response['body']['$id'], $response['body']['userId']);
        $aliasTokenId = $response['body']['$id'];

        $phrase = $response['body']['phrase'];

        $lastEmail = $this->getLastEmailByAddress($otpEmail, function ($email) use ($phrase) {
            $this->assertStringContainsStringIgnoringCase('security phrase', $email['text']);
            $this->assertStringContainsStringIgnoringCase($phrase, $email['text']);
        });
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $otpEmail);
        $this->assertEquals('OTP for ' . $this->getProject()['name'] . ' Login', $lastEmail['subject']);
        $this->assertStringContainsStringIgnoringCase('security phrase', $lastEmail['text']);
        $this->assertStringContainsStringIgnoringCase($phrase, $lastEmail['text']);

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $codeOf = fn (array $email): string => \substr($email['text'], \strpos($email['text'], 'Use OTP ') + \strlen('Use OTP '), 6);

        // Older SDKs send the returned userId, which is the token's ID; the request filter renames it to tokenId
        $legacy = \array_merge($headers, ['x-appwrite-response-format' => '2.7.2']);
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $legacy, [
            'userId' => $aliasTokenId,
            'secret' => $codeOf($lastEmail),
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($userId, $response['body']['userId']);

        // A token ID redeems only its own code, while the account's ID still redeems any of its codes
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', $headers, ['email' => $otpEmail]);
        $this->assertSame(201, $response['headers']['status-code']);
        // The lookup falls back to older mail when the newest has not arrived, so skip every code already seen
        $seen = [$code, $codeOf($lastEmail)];
        $firstCode = $codeOf($this->getLastEmailByAddress($otpEmail, function ($email) use ($seen, $codeOf) {
            $this->assertNotContains($codeOf($email), $seen);
        }));
        $seen[] = $firstCode;

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', $headers, ['email' => $otpEmail]);
        $this->assertSame(201, $response['headers']['status-code']);
        $second = $response['body']['$id'];
        $this->getLastEmailByAddress($otpEmail, function ($email) use ($seen, $codeOf) {
            $this->assertNotContains($codeOf($email), $seen);
        });

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $headers, ['tokenId' => $second, 'secret' => $firstCode]);
        $this->assertSame(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $legacy, ['userId' => $userId, 'secret' => $firstCode]);
        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($userId, $response['body']['userId']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => 'wrongemail'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => 'wrongId$',
            'email' => 'email@appwrite.io'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);
    }

    public function testDeleteAccount(): void
    {
        $email = uniqid() . 'user@localhost.test';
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

        $this->assertEquals($response['headers']['status-code'], 201);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals($response['headers']['status-code'], 201);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_DELETE, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals($response['headers']['status-code'], 204);
    }

    public function testFallbackForTrustedIp(): void
    {
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        // call appwrite directly to avoid proxy stripping the headers
        $this->client->setEndpoint('http://localhost/v1');

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '191.0.113.195',
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals($response['headers']['status-code'], 201);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => '191.0.113.195',
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals($response['headers']['status-code'], 201);
        $this->assertEquals('191.0.113.195', $response['body']['clientIp'] ?? $response['body']['ip'] ?? '');
    }

    #[Group('abuseEnabled')]
    public function testAccountAbuseReset(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'disabled') {
            $this->markTestSkipped('Abuse checks are disabled.');
        }

        $email = 'abuse.reset.' . bin2hex(random_bytes(8)) . '@example.com';
        $password = 'password';
        $abuseIp = '203.0.113.' . random_int(1, 254);
        $baseHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-for' => $abuseIp,
        ];
        $account = $this->client->call(Client::METHOD_POST, '/account', $baseHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Abuse Reset Test',
        ]);

        $this->assertEquals($account['headers']['status-code'], 201);

        // 20 successful requests won't get blocked
        for ($i = 0; $i < 20; $i++) {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $baseHeaders, [
                'email' => $email,
                'password' => $password,
            ]);

            $this->assertEquals($session['headers']['status-code'], 201);
        }

        // 10 failures are OK
        for ($i = 0; $i < 10; $i++) {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $baseHeaders, [
                'email' => $email,
                'password' => 'wrongPassword',
            ]);

            $this->assertEquals($session['headers']['status-code'], 401);
        }

        // Next failure(s) should be rate limited
        $rateLimited = false;
        for ($i = 0; $i < 10; $i++) {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $baseHeaders, [
                'email' => $email,
                'password' => 'wrongPassword',
            ]);

            if ($session['headers']['status-code'] === 429) {
                $rateLimited = true;
                break;
            }

            $this->assertEquals($session['headers']['status-code'], 401);
        }

        $this->assertTrue($rateLimited, 'Expected a rate limited response after repeated failures.');

        // Even correct password is now blocked, correctness doesn't matter
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $baseHeaders, [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals($session['headers']['status-code'], 429);
    }

    #[Group('abuseEnabled')]
    public function testAccountCreateLimitPerInbox(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') === 'disabled') {
            $this->markTestSkipped('Abuse checks are disabled.');
        }

        // Gmail ignores dots and anything after a plus, so each of these reaches one inbox
        $inbox = 'inbox' . bin2hex(random_bytes(6));
        $aliases = [];
        for ($i = 0; $i < 2; $i++) {
            $local = $i % 2 === 0 ? $inbox : \implode('.', \str_split($inbox, 3));
            $aliases[] = $local . '+' . $i . ($i % 3 === 0 ? '@googlemail.com' : '@gmail.com');
        }

        $create = fn (string $email, string $password = 'password'): array => $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            // Inbox aliases share a count on the console only
            'x-appwrite-project' => 'console',
            // A fresh address each time, so only the per-inbox limit can refuse
            'x-forwarded-for' => '198.51.100.' . random_int(1, 254),
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        // Test for SUCCESS
        // A failed signup costs nothing: only accounts created count
        $this->assertEquals(400, $create($aliases[1], 'short')['headers']['status-code']);
        $this->assertEquals(201, $create($aliases[0])['headers']['status-code']);

        // Test for FAILURE
        $this->assertEquals(429, $create($aliases[1])['headers']['status-code']);

        // Another inbox keeps its own count
        $this->assertEquals(201, $create('other' . bin2hex(random_bytes(6)) . '@gmail.com')['headers']['status-code']);
    }

    /**
     * Configure the mock OAuth2 provider on the project under test: the
     * browser flow through the console endpoint, native sign-in through the
     * mock route that stands in for the console form mock providers lack.
     */
    protected function updateMockProvider(bool $enabled, bool $nativeEnabled = true, array $clientIds = [], string $provider = 'mock'): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => $enabled,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/mock/tests/general/oauth2/native', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'projectId' => $this->getProject()['$id'],
            'provider' => $provider,
            'enabled' => $nativeEnabled,
            'clientIds' => $clientIds,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    protected function createIdTokenSession(array $body, array $headers = []): array
    {
        return $this->client->call(Client::METHOD_POST, '/account/sessions/id-token', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $headers), $body);
    }

    /**
     * Mint an ID token signed by the mock provider's test key. Claim and
     * header overrides allow producing deliberately invalid tokens.
     */
    protected function mintIdToken(array $claims, array $header = []): string
    {
        $response = $this->client->call(Client::METHOD_GET, '/mock/tests/general/oauth2/id-token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'claims' => \json_encode(array_merge([
                'iss' => 'https://localhost/v1/mock',
                'aud' => '1',
                'iat' => \time(),
                'exp' => \time() + 3600,
            ], $claims)),
            'header' => empty($header) ? '' : \json_encode($header),
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        return $response['body']['token'];
    }
}
