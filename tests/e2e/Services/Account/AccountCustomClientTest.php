<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Account;

use Appwrite\Extend\Exception;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Tests\Retry;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Services\Realtime\RealtimeBase;
use Utopia\Auth\Tests\Passkeys\Authenticator;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\System\System;
use WebSocket\TimeoutException;

use function sleep;
use function Swoole\Coroutine\run;

final class AccountCustomClientTest extends Scope
{
    use AccountBase;
    use ProjectCustom;
    use SideClient;
    use RealtimeBase {
        testConnection as protected;
        testConnectionSuccessMissingChannels as protected;
        testConnectionFailureUnknownProject as protected;
        testConnectionFailureInvalidChannels as protected;
        testConnectionFailureWrongRegion as protected;
        testConnectionRegionCheck as protected;
    }

    /**
     * Static cache for account data across tests
     */
    private static array $accountData = [];
    private static array $sessionData = [];
    private static array $updatedNameData = [];
    private static array $updatedPasswordData = [];
    private static array $updatedEmailData = [];
    private static array $updatedPrefsData = [];
    private static array $verificationData = [];
    private static array $verifiedData = [];
    private static array $recoveryData = [];
    private static array $phoneData = [];
    private static array $phoneSessionData = [];
    private static array $phonePasswordData = [];
    private static array $phoneUpdatedData = [];
    private static array $phoneVerificationData = [];
    private static array $magicUrlData = [];
    private static array $magicUrlSessionData = [];

    /**
     * Helper to set up an account with session
     */
    protected function setupAccountWithSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$sessionData[$cacheKey])) {
            return self::$sessionData[$cacheKey];
        }

        // First create an account
        $accountData = $this->setupAccount();

        $email = $accountData['email'];
        $password = $accountData['password'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $projectId];

        self::$sessionData[$cacheKey] = array_merge($accountData, [
            'sessionId' => $sessionId,
            'session' => $session,
        ]);

        return self::$sessionData[$cacheKey];
    }

    /**
     * Helper to create a fresh account with session (bypasses cache).
     * Use this when you need a predictable session/log count for testing.
     */
    protected function createFreshAccountWithSession(): array
    {
        $projectId = $this->getProject()['$id'];

        // Use more entropy to avoid collisions in parallel test execution
        $email = uniqid('', true) . getmypid() . bin2hex(random_bytes(4)) . '@localhost.test';
        $password = 'password';
        $name = 'User Name';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $id = $response['body']['$id'];

        // Create session
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $projectId];

        return [
            'id' => $id,
            'email' => $email,
            'password' => $password,
            'name' => $name,
            'sessionId' => $sessionId,
            'session' => $session,
        ];
    }

    protected function getNextTOTP(\OTPHP\TOTP $totp, string $previousOtp): string
    {
        $deadline = time() + 35;

        do {
            sleep(1);
            $otp = $totp->now();

            if ($otp !== $previousOtp) {
                return $otp;
            }
        } while (time() < $deadline);

        $this->fail('TOTP did not rotate within the expected time window.');
    }

    private function extractEmailCode(string $text): string
    {
        $marker = 'Use OTP ';
        $offset = strpos($text, $marker);
        if ($offset !== false) {
            $code = substr($text, $offset + strlen($marker), 6);
            if (strlen($code) === 6 && ctype_digit($code)) {
                return $code;
            }
        }

        $length = strlen($text);
        for ($i = 0; $i <= $length - 6; $i++) {
            $candidate = substr($text, $i, 6);
            if (!ctype_digit($candidate)) {
                continue;
            }
            if ($i > 0 && ctype_digit($text[$i - 1])) {
                continue;
            }
            if ($i + 6 < $length && ctype_digit($text[$i + 6])) {
                continue;
            }
            return $candidate;
        }

        return '';
    }

    /**
     * Helper to set up a basic account
     */
    protected function setupAccount(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$accountData[$cacheKey])) {
            return self::$accountData[$cacheKey];
        }

        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $id = $response['body']['$id'];

        self::$accountData[$cacheKey] = [
            'id' => $id,
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ];

        return self::$accountData[$cacheKey];
    }

    /**
     * Helper to set up account with updated name
     */
    protected function setupAccountWithUpdatedName(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$updatedNameData[$cacheKey])) {
            return self::$updatedNameData[$cacheKey];
        }

        $data = $this->setupAccountWithSession();
        $session = $data['session'];
        $newName = 'Lorem';

        $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'name' => $newName
        ]);

        self::$updatedNameData[$cacheKey] = array_merge($data, ['name' => $newName]);

        return self::$updatedNameData[$cacheKey];
    }

    /**
     * Helper to set up account with updated password
     */
    protected function setupAccountWithUpdatedPassword(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$updatedPasswordData[$cacheKey])) {
            return self::$updatedPasswordData[$cacheKey];
        }

        $data = $this->setupAccountWithUpdatedName();
        $session = $data['session'];
        $password = $data['password'];

        $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'password' => 'new-password',
            'oldPassword' => $password,
        ]);

        self::$updatedPasswordData[$cacheKey] = array_merge($data, ['password' => 'new-password']);

        return self::$updatedPasswordData[$cacheKey];
    }

    /**
     * Helper to set up account with updated email
     */
    protected function setupAccountWithUpdatedEmail(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$updatedEmailData[$cacheKey])) {
            return self::$updatedEmailData[$cacheKey];
        }

        $data = $this->setupAccountWithUpdatedPassword();
        $session = $data['session'];
        $newEmail = uniqid() . 'new@localhost.test';

        $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'email' => $newEmail,
            'password' => 'new-password',
        ]);

        self::$updatedEmailData[$cacheKey] = array_merge($data, ['email' => $newEmail]);

        return self::$updatedEmailData[$cacheKey];
    }

    /**
     * Helper to set up account with updated prefs
     */
    protected function setupAccountWithUpdatedPrefs(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$updatedPrefsData[$cacheKey])) {
            return self::$updatedPrefsData[$cacheKey];
        }

        $data = $this->setupAccountWithUpdatedEmail();
        $session = $data['session'];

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

        self::$updatedPrefsData[$cacheKey] = $data;

        return self::$updatedPrefsData[$cacheKey];
    }

    /**
     * Helper to set up account with verification created
     */
    protected function setupAccountWithVerification(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$verificationData[$cacheKey])) {
            return self::$verificationData[$cacheKey];
        }

        $data = $this->setupAccountWithUpdatedPrefs();
        $email = $data['email'];
        $session = $data['session'];

        $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'url' => 'http://localhost/verification',
        ]);

        $lastEmail = $this->getLastEmailByAddress($email);
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $verification = $tokens['secret'];

        self::$verificationData[$cacheKey] = array_merge($data, ['verification' => $verification]);

        return self::$verificationData[$cacheKey];
    }

    /**
     * Helper to set up account with verified email
     */
    protected function setupAccountWithVerifiedEmail(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$verifiedData[$cacheKey])) {
            return self::$verifiedData[$cacheKey];
        }

        $data = $this->setupAccountWithVerification();
        $id = $data['id'];
        $session = $data['session'];
        $verification = $data['verification'];

        $this->client->call(Client::METHOD_PUT, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $id,
            'secret' => $verification,
        ]);

        self::$verifiedData[$cacheKey] = $data;

        return self::$verifiedData[$cacheKey];
    }

    /**
     * Helper to set up account with recovery token
     */
    protected function setupAccountWithRecovery(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$recoveryData[$cacheKey])) {
            return self::$recoveryData[$cacheKey];
        }

        $data = $this->setupAccountWithVerifiedEmail();
        $email = $data['email'];

        $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $recovery = $tokens['secret'];

        self::$recoveryData[$cacheKey] = array_merge($data, ['recovery' => $recovery]);

        return self::$recoveryData[$cacheKey];
    }

    /**
     * Helper to set up phone account
     */
    protected function setupPhoneAccount(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$phoneData[$cacheKey])) {
            return self::$phoneData[$cacheKey];
        }

        // Ensure phone auth is enabled (may have been disabled by testPhoneVerification in parallel)
        $this->ensurePhoneAuthEnabled();

        // Use a truly unique phone number for parallel test safety
        // Combine microtime, PID, and random digits to avoid collisions across parallel processes
        $number = '+1' . substr(str_replace('.', '', (string) microtime(true)) . getmypid() . random_int(100, 999), -9);

        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $userId,
            'phone' => $number,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $smsRequest = $this->getLastRequestForProject(
            $projectId,
            Scope::REQUEST_TYPE_SMS,
            [
                'header_X-Username' => 'username',
                'header_X-Key' => 'password',
                'method' => 'POST',
            ],
            probe: function (array $request) use ($number) {
                $this->assertEquals($number, $request['data']['to'] ?? null);
            }
        );

        $this->assertNotEmpty($smsRequest, 'SMS request not found for phone number: ' . $number);

        self::$phoneData[$cacheKey] = [
            'token' => $smsRequest['data']['message'],
            'id' => $userId,
            'number' => $number,
        ];

        return self::$phoneData[$cacheKey];
    }

    /**
     * Helper to set up phone session
     */
    protected function setupPhoneSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$phoneSessionData[$cacheKey])) {
            return self::$phoneSessionData[$cacheKey];
        }

        // Try up to 3 times with fresh phone accounts if session creation fails
        $maxRetries = 3;
        $lastError = '';

        for ($attempt = 0; $attempt < $maxRetries; $attempt++) {
            // Force fresh phone account on retry
            if ($attempt > 0) {
                unset(self::$phoneData[$cacheKey]);
                \usleep(500000); // 500ms between retries
            }

            $data = $this->setupPhoneAccount();
            $id = $data['id'];
            // Extract OTP token - try the raw message first, then first word
            $rawMessage = $data['token'];
            $token = \trim($rawMessage);
            if (\str_contains($token, ' ')) {
                $token = \explode(' ', $token)[0];
            }

            $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ]), [
                'userId' => $id,
                'secret' => $token,
            ]);

            if ($response['headers']['status-code'] === 201) {
                $session = $response['cookies']['a_session_' . $projectId];
                self::$phoneSessionData[$cacheKey] = array_merge($data, ['session' => $session]);
                return self::$phoneSessionData[$cacheKey];
            }

            $lastError = 'Attempt ' . ($attempt + 1) . ': Phone session creation failed (status ' . $response['headers']['status-code'] . '). Token: "' . $token . '", Raw message: "' . $rawMessage . '", UserId: ' . $id;
        }

        $this->fail($lastError);
    }

    /**
     * Helper to set up phone account converted to password
     */
    protected function setupPhoneConvertedToPassword(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$phonePasswordData[$cacheKey])) {
            return self::$phonePasswordData[$cacheKey];
        }

        $data = $this->setupPhoneSession();
        $session = $data['session'];
        $email = uniqid() . 'new@localhost.test';
        $password = 'new-password';

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Re-login with email to get a fresh session after credential change
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $projectId];

        self::$phonePasswordData[$cacheKey] = array_merge($data, [
            'email' => $email,
            'password' => $password,
            'session' => $session,
        ]);

        return self::$phonePasswordData[$cacheKey];
    }

    /**
     * Helper to set up phone account with updated phone
     */
    protected function setupPhoneUpdated(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$phoneUpdatedData[$cacheKey])) {
            return self::$phoneUpdatedData[$cacheKey];
        }

        $data = $this->setupPhoneConvertedToPassword();
        $session = $data['session'];
        // Use a truly unique phone number to avoid target conflicts across parallel test runs
        $newPhone = '+456' . substr(str_replace('.', '', (string) microtime(true)) . getmypid() . random_int(100, 999), -8);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'phone' => $newPhone,
            'password' => 'new-password'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        self::$phoneUpdatedData[$cacheKey] = array_merge($data, ['phone' => $newPhone]);

        return self::$phoneUpdatedData[$cacheKey];
    }

    /**
     * Helper to set up phone verification
     */
    protected function setupPhoneVerification(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$phoneVerificationData[$cacheKey])) {
            return self::$phoneVerificationData[$cacheKey];
        }

        $data = $this->setupPhoneUpdated();
        $session = $data['session'];
        $phone = $data['phone'];

        $response = $this->client->call(Client::METHOD_POST, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));

        $this->assertEquals(201, $response['headers']['status-code']);

        $tokenCreatedAt = $response['body']['$createdAt'];

        $smsRequest = $this->getLastRequestForProject(
            $projectId,
            Scope::REQUEST_TYPE_SMS,
            [
                'header_X-Username' => 'username',
                'header_X-Key' => 'password',
                'method' => 'POST',
            ],
            probe: function (array $request) use ($tokenCreatedAt, $phone) {
                if (!empty($phone)) {
                    $this->assertEquals($phone, $request['data']['to'] ?? null);
                }
                $tokenRecievedAt = $request['time'];
                $this->assertGreaterThan($tokenCreatedAt, $tokenRecievedAt);
            }
        );

        $this->assertNotEmpty($smsRequest, 'SMS request not found for phone verification');

        self::$phoneVerificationData[$cacheKey] = array_merge($data, [
            'token' => \substr($smsRequest['data']['message'], 0, 6)
        ]);

        return self::$phoneVerificationData[$cacheKey];
    }

    /**
     * Helper to set up magic URL account
     */
    protected function setupMagicUrl(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$magicUrlData[$cacheKey])) {
            return self::$magicUrlData[$cacheKey];
        }

        $email = \time() . 'user@appwrite.io';

        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $userId,
            'email' => $email,
        ]);

        $lastEmail = $this->getLastEmailByAddress($email);
        $token = substr($lastEmail['text'], strpos($lastEmail['text'], '&secret=', 0) + 8, 64);

        self::$magicUrlData[$cacheKey] = [
            'token' => $token,
            'id' => $userId,
            'email' => $email,
        ];

        return self::$magicUrlData[$cacheKey];
    }

    /**
     * Helper to set up magic URL session
     */
    protected function setupMagicUrlSession(): array
    {
        $projectId = $this->getProject()['$id'];
        $cacheKey = $projectId;

        if (!empty(self::$magicUrlSessionData[$cacheKey])) {
            return self::$magicUrlSessionData[$cacheKey];
        }

        $data = $this->setupMagicUrl();
        $id = $data['id'];
        $token = $data['token'];

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $id,
            'secret' => $token,
        ]);

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $projectId];

        self::$magicUrlSessionData[$cacheKey] = array_merge($data, [
            'sessionId' => $sessionId,
            'session' => $session,
        ]);

        return self::$magicUrlSessionData[$cacheKey];
    }

    /**
     * Helper to create an anonymous session (returns new session each time)
     */
    protected function createAnonymousSession(): string
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);

        return $response['cookies']['a_session_' . $projectId];
    }

    /**
     * Helper to delete any existing user with the given email.
     * Used to prevent parallel test conflicts when tests share
     * hardcoded emails (e.g. from mock OAuth providers).
     */
    protected function deleteUserByEmail(string $email): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'queries' => [
                Query::equal('email', [$email])->toString(),
            ],
        ]);

        if ($response['headers']['status-code'] === 200) {
            foreach ($response['body']['users'] ?? [] as $user) {
                $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'], [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $projectId,
                    'x-appwrite-key' => $apiKey,
                ]);
            }
        }
    }

    /**
     * Helper to ensure phone auth is enabled for the project.
     * Needed because testPhoneVerification disables it and other
     * parallel tests may need it.
     */
    protected function ensurePhoneAuthEnabled(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.1',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'status' => true,
        ]);
    }

    public function testCreateAccountSession(): void
    {
        $data = $this->setupAccount();
        $email = $data['email'];
        $password = $data['password'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $accountResponse = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $accountResponse['headers']['status-code']);
        $this->assertEquals($email, $accountResponse['body']['email']);

        // apiKey is only available in custom client test
        $apiKey = $this->getProject()['apiKey'];
        if (!empty($apiKey)) {
            $userId = $response['body']['userId'];
            $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $apiKey,
            ]));
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertArrayHasKey('accessedAt', $response['body']);
            $this->assertNotEmpty($response['body']['accessedAt']);
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email . 'x',
            'password' => $password,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password . 'x',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => '',
            'password' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateAccountWithSession(): void
    {
        $projectId = $this->getProject()['$id'];
        $data = $this->createFreshAccountWithSession();

        $response = $this->client->call(Client::METHOD_PUT, '/users/' . $data['id'] . '/labels', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'labels' => ['admin'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/phone', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'number' => '+1' . \random_int(2000000000, 9999999999),
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/mfa', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/prefs', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'prefs' => ['theme' => 'dark'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $email = uniqid('', true) . getmypid() . bin2hex(random_bytes(4)) . '@localhost.test';
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEquals($data['id'], $response['body']['$id']);
        $this->assertEquals($email, $response['body']['email']);
        $this->assertEmpty($response['body']['labels']);
        $this->assertEmpty($response['body']['phone']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $response['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['labels']);
        $this->assertEmpty($response['body']['phone']);
        $this->assertFalse($response['body']['mfa']);
        $this->assertEmpty($response['body']['prefs']);
        $this->assertCount(1, $response['body']['targets']);
        $this->assertEquals($email, $response['body']['targets'][0]['identifier']);

        // The caller stays signed in as themselves
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($data['id'], $response['body']['$id']);
    }

    public function testGetAccount(): void
    {
        $data = $this->setupAccountWithSession();
        $email = $data['email'];
        $name = $data['name'];
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);
        $this->assertEquals($response['body']['name'], $name);
        $this->assertArrayHasKey('accessedAt', $response['body']);
        $this->assertNotEmpty($response['body']['accessedAt']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'content-type' => 'application/json',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session . 'xx',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testGetAccountPrefs(): void
    {
        $data = $this->setupAccountWithSession();
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertEmpty($response['body']);
        $this->assertCount(0, $response['body']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testGetAccountSessions(): void
    {
        // Use fresh account for predictable session count
        $data = $this->createFreshAccountWithSession();
        $session = $data['session'];
        $sessionId = $data['sessionId'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertEquals($sessionId, $response['body']['sessions'][0]['$id']);
        $this->assertEmpty($response['body']['sessions'][0]['secret']);

        $this->assertEquals('Windows', $response['body']['sessions'][0]['osName']);
        $this->assertEquals('WIN', $response['body']['sessions'][0]['osCode']);
        $this->assertEquals('10', $response['body']['sessions'][0]['osVersion']);

        $this->assertEquals('browser', $response['body']['sessions'][0]['clientType']);
        $this->assertEquals('Chrome', $response['body']['sessions'][0]['clientName']);
        $this->assertEquals('CH', $response['body']['sessions'][0]['clientCode']);
        $this->assertEquals('70.0', $response['body']['sessions'][0]['clientVersion']);
        $this->assertEquals('Blink', $response['body']['sessions'][0]['clientEngine']);
        $this->assertEquals('desktop', $response['body']['sessions'][0]['deviceName']);
        $this->assertEquals('', $response['body']['sessions'][0]['deviceBrand']);
        $this->assertEquals('', $response['body']['sessions'][0]['deviceModel']);
        $this->assertEquals($response['body']['sessions'][0]['ip'], filter_var($response['body']['sessions'][0]['ip'], FILTER_VALIDATE_IP));

        $this->assertEquals('--', $response['body']['sessions'][0]['countryCode']);
        $this->assertEquals('Unknown', $response['body']['sessions'][0]['countryName']);

        $this->assertEquals(true, $response['body']['sessions'][0]['current']);

        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['sessions'][0]['expire']));
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testListAccountSessionsTotal(): void
    {
        $data = $this->createFreshAccountWithSession();
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $data['session'],
        ];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', $headers, ['total' => true]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['sessions']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', $headers, ['total' => false]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
        $this->assertCount(1, $response['body']['sessions']);
    }

    public function testCreateEmailPasswordSessionWithDuration(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $credentials = [
            'email' => $data['email'],
            'password' => $data['password'],
        ];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, $credentials + ['duration' => 300]);
        $this->assertEquals(201, $session['headers']['status-code']);

        // The client keeps the last Set-Cookie header, which is the main session cookie.
        $setCookie = $session['headers']['set-cookie'];
        $this->assertStringStartsWith('a_session_' . $projectId . '=', $setCookie);
        $expires = '';
        foreach (\explode(';', $setCookie) as $part) {
            if (\str_starts_with(\strtolower(\trim($part)), 'expires=')) {
                $expires = \substr(\trim($part), 8);
            }
        }
        $this->assertNotEmpty($expires);
        $cookieRemaining = \strtotime($expires) - \time();
        $this->assertGreaterThan(240, $cookieRemaining);
        $this->assertLessThanOrEqual(300, $cookieRemaining);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', $headers + [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($session['body']['$id'], $response['body']['$id']);

        $remaining = (new \DateTime($response['body']['expire']))->getTimestamp() - \time();
        $this->assertGreaterThan(240, $remaining);
        $this->assertLessThanOrEqual(300, $remaining);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, $credentials + ['duration' => 30]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $policyHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/session-duration', $policyHeaders);
        $this->assertEquals(200, $policy['headers']['status-code']);
        $originalMax = $policy['body']['duration'];

        try {
            $policy = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $policyHeaders, ['duration' => 3600]);
            $this->assertEquals(200, $policy['headers']['status-code']);

            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, $credentials + ['duration' => 7200]);
            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('general_argument_invalid', $response['body']['type']);

            // Without a duration, the session falls back to the project maximum.
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, $credentials);
            $this->assertEquals(201, $response['headers']['status-code']);
            $remaining = (new \DateTime($response['body']['expire']))->getTimestamp() - \time();
            $this->assertGreaterThan(3540, $remaining);
            $this->assertLessThanOrEqual(3600, $remaining);
        } finally {
            $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $policyHeaders, ['duration' => $originalMax]);
        }
    }

    // TODO Add tests for OAuth2 session creation

    public function testUpdateAccountName(): void
    {
        $data = $this->setupAccountWithSession();
        $email = $data['email'];
        $session = $data['session'];
        $newName = 'Lorem';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'name' => $newName
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);
        $this->assertEquals($response['body']['name'], $newName);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), []);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/name', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'name' => 'ocSRq1d3QphHivJyUmYY7WMnrxyjdk5YvVwcDqx2zS0coxESN8RmsQwLWw5Whnf0WbVohuFWTRAaoKgCOO0Y0M7LwgFnZmi8881Y72222222222222222222222222222'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    #[Retry(count: 1)]
    public function testUpdateAccountPassword(): void
    {
        $data = $this->setupAccountWithUpdatedName();
        $email = $data['email'];
        $password = $data['password'];
        $session = $data['session'];

        for ($i = 0; $i < 5; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'email' => $email,
                'password' => $password,
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            usleep(500000);
        }

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $allSessions = array_map(fn ($sessionDetails) => $sessionDetails['$id'], $response['body']['sessions']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password',
            'oldPassword' => $password,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);

        $currentSessionId = $data['sessionId'] ?? '';
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        // checking the current session or not
        $this->assertEquals($currentSessionId, $response['body']['sessions'][0]['$id']);
        $this->assertTrue($response['body']['sessions'][0]['current']);

        // checking for all non active sessions are cleared
        foreach ($allSessions as $sessionId) {
            if ($currentSessionId === $sessionId) {
                $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
                ]));

                $this->assertEquals(200, $response['headers']['status-code']);
            } else {
                $response = $this->client->call(Client::METHOD_GET, '/account/sessions/'.$sessionId, array_merge([
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
                ]));

                $this->assertEquals(404, $response['headers']['status-code']);
            }
        }

        $newPassword = 'new-password';
        // updating the invalidateSession to false to check sessions are not invalidated
        $this->updateProjectinvalidateSessionsProperty(false);
        for ($i = 0; $i < 5; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'email' => $email,
                'password' => $newPassword,
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            usleep(500000);
        }

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $allSessions = array_map(fn ($sessionDetails) => $sessionDetails['$id'], $response['body']['sessions']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => $newPassword,
            'oldPassword' => $newPassword,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        foreach ($allSessions as $sessionId) {
            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/'.$sessionId, headers: array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
            ]));

            $this->assertEquals(200, $response['headers']['status-code']);
        }

        // setting invalidateSession to true to check the sessions are cleared or not
        $this->updateProjectinvalidateSessionsProperty(true);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => $newPassword,
            'oldPassword' => $newPassword,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $allSessions = array_map(fn ($sessionDetails) => $sessionDetails['$id'], $response['body']['sessions']);

        foreach ($allSessions as $sessionId) {
            if ($currentSessionId !== $sessionId) {
                $response = $this->client->call(Client::METHOD_GET, '/account/sessions/'.$sessionId, array_merge([
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
                ]));

                $this->assertEquals(404, $response['headers']['status-code']);
            }
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $newPassword,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);


        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), []);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Existing user tries to update password by passing wrong old password -> SHOULD FAIL
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password',
            'oldPassword' => $password,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Existing user tries to update password without passing old password -> SHOULD FAIL
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password'
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testUpdateAccountEmail(): void
    {
        $data = $this->setupAccountWithUpdatedPassword();
        $newEmail = uniqid() . 'new@localhost.test';
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'email' => $newEmail,
            'password' => 'new-password',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $newEmail);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), []);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Test if we can create a new account with the old email

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $data['email'],
            'password' => $data['password'],
            'name' => $data['name'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $data['email']);
        $this->assertEquals($response['body']['name'], $data['name']);
    }

    public function testUpdateAccountEmailUnchanged(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'unchanged@localhost.test';
        $password = 'password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => ID::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = $session['cookies']['a_session_' . $projectId];

        /**
         * Test for SUCCESS
         */
        // The account's own address, in any case, is not taken
        foreach ([$email, \strtoupper($email)] as $value) {
            $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge($headers, [
                'cookie' => 'a_session_' . $projectId . '=' . $cookie,
            ]), [
                'email' => $value,
                'password' => $password,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals($email, $response['body']['email']);
        }
    }

    #[Retry(count: 1)]
    public function testUpdateAccountEmailClearsRecovery(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'recovery-email@localhost.test';
        $newEmail = uniqid() . 'recovery-email-new@localhost.test';
        $password = 'password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => ID::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Recovery Email User',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = $session['cookies']['a_session_' . $projectId];

        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $recovery['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($mail) {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $secret = $tokens['secret'] ?? '';
        $this->assertNotEmpty($secret);

        $update = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookie,
        ]), [
            'email' => $newEmail,
            'password' => $password,
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals($newEmail, $update['body']['email']);

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookie,
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($newEmail, $account['body']['email']);

        $stale = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $secret,
            'password' => 'new-password',
        ]);
        $this->assertEquals(401, $stale['headers']['status-code']);

        $newRecovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $newEmail,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $newRecovery['headers']['status-code']);

        $newMail = $this->getLastEmailByAddress($newEmail, function ($mail) {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $newTokens = $this->extractQueryParamsFromEmailLink($newMail['html']);
        $this->assertNotEmpty($newTokens['secret'] ?? '');

        $complete = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $newTokens['secret'],
            'password' => 'new-password',
        ]);
        $this->assertEquals(200, $complete['headers']['status-code']);
    }

    #[Retry(count: 1)]
    public function testUpdateAccountEmailClearsEmailTokens(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'email-tokens@localhost.test';
        $newEmail = uniqid() . 'email-tokens-new@localhost.test';
        $password = 'password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Email Tokens User',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = $session['cookies']['a_session_' . $projectId];
        $sessionHeaders = array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookie,
        ]);

        $projectName = $this->getProject()['name'];

        $verification = $this->client->call(Client::METHOD_POST, '/account/verification', $sessionHeaders, [
            'url' => 'http://localhost/verification',
        ]);
        $this->assertEquals(201, $verification['headers']['status-code']);
        $verificationMail = $this->getLastEmailByAddress($email, function ($mail) use ($projectName) {
            $this->assertSame('Account Verification for ' . $projectName, (string) $mail['subject']);
        });
        $verificationSecret = $this->extractQueryParamsFromEmailLink($verificationMail['html'])['secret'] ?? '';
        $this->assertNotEmpty($verificationSecret);

        $verificationOtp = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', $sessionHeaders);
        $this->assertEquals(201, $verificationOtp['headers']['status-code']);
        $verificationOtpMail = $this->getLastEmailByAddress($email, function ($mail) use ($projectName) {
            $this->assertSame('Verify your email for ' . $projectName, (string) $mail['subject']);
        });
        $verificationOtpSecret = $this->extractEmailCode((string) $verificationOtpMail['text']);
        $this->assertNotEmpty($verificationOtpSecret);
        $this->assertSame('"' . $verificationOtpSecret . '"; origin="http://localhost"', $verificationOtpMail['headers']['otp-token'] ?? '');

        $magicUrl = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => $userId,
            'email' => $email,
        ]);
        $this->assertEquals(201, $magicUrl['headers']['status-code']);
        $magicMail = $this->getLastEmailByAddress($email, function ($mail) use ($projectName) {
            $this->assertSame($projectName . ' Login', (string) $mail['subject']);
        });
        $magicSecret = substr($magicMail['text'], strpos($magicMail['text'], '&secret=', 0) + 8, 64);
        $this->assertNotEmpty($magicSecret);

        $emailOtp = $this->client->call(Client::METHOD_POST, '/account/tokens/email', $headers, [
            'userId' => $userId,
            'email' => $email,
        ]);
        $this->assertEquals(201, $emailOtp['headers']['status-code']);
        $emailOtpMail = $this->getLastEmailByAddress($email, function ($mail) use ($projectName) {
            $this->assertSame('OTP for ' . $projectName . ' Login', (string) $mail['subject']);
        });
        $emailOtpSecret = $this->extractEmailCode((string) $emailOtpMail['text']);
        $this->assertNotEmpty($emailOtpSecret);

        $recoveryOtp = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', $headers, [
            'email' => $email,
        ]);
        $this->assertEquals(201, $recoveryOtp['headers']['status-code']);
        $recoveryOtpMail = $this->getLastEmailByAddress($email, function ($mail) use ($projectName) {
            $this->assertSame('Password Reset for ' . $projectName, (string) $mail['subject']);
        });
        $recoveryOtpSecret = $this->extractEmailCode((string) $recoveryOtpMail['text']);
        $this->assertNotEmpty($recoveryOtpSecret);
        $this->assertSame('"' . $recoveryOtpSecret . '"; origin="http://localhost"', $recoveryOtpMail['headers']['otp-token'] ?? '');

        $update = $this->client->call(Client::METHOD_PATCH, '/account/email', $sessionHeaders, [
            'email' => $newEmail,
            'password' => $password,
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals($newEmail, $update['body']['email']);

        $staleVerification = $this->client->call(Client::METHOD_PUT, '/account/verification', $sessionHeaders, [
            'userId' => $userId,
            'secret' => $verificationSecret,
        ]);
        $this->assertEquals(401, $staleVerification['headers']['status-code']);

        $staleVerificationOtp = $this->client->call(Client::METHOD_PUT, '/account/verifications/email/otp', $sessionHeaders, [
            'userId' => $userId,
            'secret' => $verificationOtpSecret,
        ]);
        $this->assertEquals(401, $staleVerificationOtp['headers']['status-code']);

        $staleMagicUrl = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', $headers, [
            'userId' => $userId,
            'secret' => $magicSecret,
        ]);
        $this->assertEquals(401, $staleMagicUrl['headers']['status-code']);

        $staleEmailOtp = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $headers, [
            'tokenId' => $userId,
            'secret' => $emailOtpSecret,
        ]);
        $this->assertEquals(401, $staleEmailOtp['headers']['status-code']);

        $staleRecoveryOtp = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', $headers, [
            'tokenId' => $userId,
            'secret' => $recoveryOtpSecret,
            'password' => 'new-password',
        ]);
        $this->assertEquals(401, $staleRecoveryOtp['headers']['status-code']);
    }

    /**
     * Request a recovery link for the address and return its secret. Secrets in `$previous`
     * belong to links sent earlier, so their emails are skipped.
     *
     * @param array<string> $previous
     */
    private function requestRecoveryLink(string $email, array $previous = []): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($email, function ($mail) use ($previous) {
            $secret = $this->extractQueryParamsFromEmailLink((string) $mail['html'])['secret'] ?? '';
            $this->assertNotEmpty($secret);
            $this->assertNotContains($secret, $previous);
        });

        return $this->extractQueryParamsFromEmailLink((string) $mail['html'])['secret'];
    }

    /**
     * Request a recovery code for the address and return it. Codes in `$previous`
     * were sent earlier, so their emails are skipped.
     *
     * @param array<string> $previous
     */
    private function requestRecoveryCode(string $email, array $previous = []): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'email' => $email,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($email, function ($mail) use ($previous) {
            $this->assertArrayHasKey('otp-token', $mail['headers'] ?? []);
            $code = $this->extractEmailCode((string) $mail['text']);
            $this->assertNotEmpty($code);
            $this->assertNotContains($code, $previous);
        });

        return $this->extractEmailCode((string) $mail['text']);
    }

    /**
     * Assert that neither the recovery link secret nor the recovery code resets the password.
     */
    private function assertRecoveryRejected(string $userId, string $secret, string $code): void
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $link = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $userId,
            'secret' => $secret,
            'password' => 'recovered-password',
        ]);
        $this->assertEquals(401, $link['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $link['body']['type']);

        $otp = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', $headers, [
            'tokenId' => $userId,
            'secret' => $code,
            'password' => 'recovered-password',
        ]);
        $this->assertEquals(401, $otp['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $otp['body']['type']);
    }

    public function testUpdateAccountPasswordClearsRecovery(): void
    {
        $data = $this->createFreshAccountWithSession();
        $secret = $this->requestRecoveryLink($data['email']);
        $code = $this->requestRecoveryCode($data['email']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $data['session'],
        ], [
            'password' => 'new-password',
            'oldPassword' => $data['password'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($data['id'], $secret, $code);

        /**
         * Test for SUCCESS
         */
        $fresh = $this->requestRecoveryLink($data['email'], [$secret]);
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => $data['id'],
            'secret' => $fresh,
            'password' => 'recovered-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testUpdateUserPasswordClearsRecovery(): void
    {
        $data = $this->createFreshAccountWithSession();
        $secret = $this->requestRecoveryLink($data['email']);
        $code = $this->requestRecoveryCode($data['email']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/password', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'password' => 'server-set-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($data['id'], $secret, $code);
    }

    public function testUpdateRecoveryClearsOtherRecovery(): void
    {
        $data = $this->createFreshAccountWithSession();

        // Recovering an unverified account already revokes every token, so verify it first
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/verification', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $secret = $this->requestRecoveryLink($data['email']);
        $code = $this->requestRecoveryCode($data['email']);
        $used = $this->requestRecoveryLink($data['email'], [$secret]);

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => $data['id'],
            'secret' => $used,
            'password' => 'first-recovered-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($data['id'], $secret, $code);
    }

    public function testUpdateRecoveryOTPClearsOtherRecovery(): void
    {
        $data = $this->createFreshAccountWithSession();

        // Recovering an unverified account already revokes every token, so verify it first
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/verification', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $secret = $this->requestRecoveryLink($data['email']);
        $code = $this->requestRecoveryCode($data['email']);
        $used = $this->requestRecoveryCode($data['email'], [$code]);

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $data['id'],
            'secret' => $used,
            'password' => 'first-recovered-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($data['id'], $secret, $code);
    }

    public function testUpdatePhoneFirstPasswordClearsRecovery(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid('', true) . bin2hex(random_bytes(4)) . '@localhost.test';
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // A user without a password, such as one who signs in with magic URLs
        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/tokens', $serverHeaders);
        $this->assertEquals(201, $token['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'tokenId' => $userId,
            'secret' => $token['body']['secret'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        $secret = $this->requestRecoveryLink($email);
        $code = $this->requestRecoveryCode($email);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ], [
            'phone' => '+1202' . \random_int(1000000, 9999999),
            'password' => 'first-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['passwordUpdate']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($userId, $secret, $code);
    }

    public function testUpdateEmailFirstPasswordClearsRecovery(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid('', true) . bin2hex(random_bytes(4)) . '@localhost.test';
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // A user without a password, such as one who signs in with magic URLs
        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        // Without its email target, the account can keep its address while it sets a first password
        $targets = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/targets', $serverHeaders);
        $this->assertEquals(200, $targets['headers']['status-code']);
        foreach ($targets['body']['targets'] as $target) {
            $deleted = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId . '/targets/' . $target['$id'], $serverHeaders);
            $this->assertEquals(204, $deleted['headers']['status-code']);
        }

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/tokens', $serverHeaders);
        $this->assertEquals(201, $token['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'tokenId' => $userId,
            'secret' => $token['body']['secret'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        $secret = $this->requestRecoveryLink($email);
        $code = $this->requestRecoveryCode($email);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ], [
            'email' => $email,
            'password' => 'first-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($email, $response['body']['email']);
        $this->assertNotEmpty($response['body']['passwordUpdate']);

        /**
         * Test for FAILURE
         */
        $this->assertRecoveryRejected($userId, $secret, $code);
    }

    public function testUpdateAccountPrefs(): void
    {
        $data = $this->setupAccountWithUpdatedEmail();
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => [
                'prefKey1' => 'prefValue1',
                'prefKey2' => 'prefValue2',
            ]
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertEquals('prefValue1', $response['body']['prefs']['prefKey1']);
        $this->assertEquals('prefValue2', $response['body']['prefs']['prefKey2']);

        // An empty JSON object clears the prefs, the same as an empty array
        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => new \stdClass(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['prefs']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => '{}'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);


        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => '[]'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => '{"test": "value"}'
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Prefs size exceeded
         */
        $prefsObject = ["longValue" => str_repeat("🍰", 100000)];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => $prefsObject
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        // Now let's test the same thing, but with normal symbol instead of multi-byte cake emoji
        $prefsObject = ["longValue" => str_repeat("-", 100000)];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/prefs', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'prefs' => $prefsObject
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateAccountVerification(): void
    {
        $data = $this->setupAccountWithUpdatedPrefs();
        $email = $data['email'];
        $name = $data['name'];
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,

        ]), [
            'url' => 'http://localhost/verification',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));

        $lastEmail = $this->getLastEmailByAddress($email);

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertEquals($name, $lastEmail['to'][0]['name']);
        $this->assertEquals('Account Verification for ' . $this->getProject()['name'], $lastEmail['subject']);
        $this->assertStringContainsStringIgnoringCase('Verify your email to activate your ' . $this->getProject()['name'] . ' account.', $lastEmail['text']);

        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);
        $verification = $tokens['secret'];
        $expectedExpire = DateTime::formatTz($response['body']['expire']);
        $this->assertEquals($expectedExpire, $tokens['expire']);

        // Secret check
        $this->assertArrayHasKey('secret', $tokens);
        $this->assertNotEmpty($tokens['secret']);

        // User ID check
        $this->assertArrayHasKey('userId', $tokens);
        $this->assertNotEmpty($tokens['userId']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'url' => 'localhost/verification',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'url' => 'http://remotehost/verification',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateAccountVerification(): void
    {
        $data = $this->setupAccountWithVerification();
        $id = $data['id'];
        $session = $data['session'];
        $verification = $data['verification'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => $id,
            'secret' => $verification,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => Id::custom('ewewe'),
            'secret' => $verification,
        ]);

        // An unknown user answers like a wrong secret, so the route doesn't reveal which accounts exist
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => $id,
            'secret' => 'sdasdasdasd',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteAccountSession(): void
    {
        $data = $this->setupAccountWithVerifiedEmail();
        $email = $data['email'];
        $password = $data['password'];
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $sessionNewId = $response['body']['$id'];
        $sessionNew = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $sessionNewId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteAccountSessionCurrent(): void
    {
        $data = $this->setupAccountWithVerifiedEmail();
        $email = $data['email'];
        $password = $data['password'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $sessionNew = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $sessionNew,
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteAccountSessions(): void
    {
        $data = $this->setupAccountWithVerifiedEmail();
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

    }

    public function testDeleteAccountSessionsWithJWT(): void
    {
        $data = $this->setupAccountWithVerifiedEmail();

        // testDeleteAccountSessions deletes every session on the shared cached
        // account, so sign in again rather than reusing $data['session'].
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $data['email'],
            'password' => $data['password'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $jwt = $response['body']['jwt'];

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        // The JWT was issued for a session that is gone now, so it signs nobody in.
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testDeleteAccountSessionsKeepCurrent(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        [$sessionA, $sessionB, $sessionC] = $this->withExtraSessions($data, 2);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionC['secret'],
        ], [
            'current' => false,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertArrayNotHasKey('x-fallback-cookies', $response['headers']);

        foreach ([$sessionA, $sessionB] as $deleted) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $deleted['secret'],
            ]);

            $this->assertEquals(401, $response['headers']['status-code']);
        }

        $cookieC = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionC['secret'],
        ];

        $response = $this->client->call(Client::METHOD_GET, '/account', $cookieC);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', $cookieC);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($sessionC['id'], $response['body']['sessions'][0]['$id']);
        $this->assertTrue($response['body']['sessions'][0]['current']);
    }

    public function testDeleteAccountSessionsKeepCurrentWithJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        [$sessionA, $sessionB, $sessionC] = $this->withExtraSessions($data, 2);

        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionC['secret'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $jwtHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-jwt' => $response['body']['jwt'],
        ];

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions', $jwtHeaders, [
            'current' => false,
        ]);

        $this->assertEquals(204, $response['headers']['status-code']);

        foreach ([$sessionA, $sessionB] as $deleted) {
            $response = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $deleted['secret'],
            ]);

            $this->assertEquals(401, $response['headers']['status-code']);
        }

        // The JWT is backed by session C, so it only keeps working if C survived.
        $response = $this->client->call(Client::METHOD_GET, '/account', $jwtHeaders);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', $jwtHeaders);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['sessions']);
        $this->assertEquals($sessionC['id'], $response['body']['sessions'][0]['$id']);
        $this->assertTrue($response['body']['sessions'][0]['current']);
    }

    private function withExtraSessions(array $data, int $count): array
    {
        $sessions = [['id' => $data['sessionId'], 'secret' => $data['session']]];

        for ($i = 0; $i < $count; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'email' => $data['email'],
                'password' => $data['password'],
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $sessions[] = [
                'id' => $response['body']['$id'],
                'secret' => $response['cookies']['a_session_' . $this->getProject()['$id']],
            ];
        }

        return $sessions;
    }

    public function testCreateAccountRecovery(): void
    {
        $data = $this->setupAccountWithVerifiedEmail();
        $email = $data['email'];
        $name = $data['name'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });

        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertEquals($name, $lastEmail['to'][0]['name']);
        $this->assertEquals('Password Reset for ' . $this->getProject()['name'], $lastEmail['subject']);
        $this->assertStringContainsStringIgnoringCase('Reset your ' . $this->getProject()['name'] . ' password using the link.', $lastEmail['text']);
        // Spam filters count direction marks (U+200E, U+200F) in the preview padding as hidden text
        $this->assertStringContainsString('&#x200C;&nbsp;', (string) $lastEmail['html']);
        $this->assertStringNotContainsStringIgnoringCase('&#x200E;', $lastEmail['html']);
        $this->assertStringNotContainsStringIgnoringCase('&#x200F;', $lastEmail['html']);
        $this->assertStringNotContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);


        $tokens = $this->extractQueryParamsFromEmailLink($lastEmail['html']);

        // Secret check
        $this->assertArrayHasKey('secret', $tokens);
        $this->assertNotEmpty($tokens['secret']);
        $this->assertNotFalse($response['body']['secret']);

        // User ID check: the emailed link carries the account's ID, the response must not
        $this->assertArrayHasKey('userId', $tokens);
        $this->assertNotEmpty($tokens['userId']);
        $this->assertNotSame($tokens['userId'], $response['body']['userId']);

        // Expire check
        $this->assertArrayHasKey('expire', $tokens);
        $this->assertNotEmpty($tokens['expire']);
        $this->assertEquals(
            DateTime::formatTz($response['body']['expire']),
            $tokens['expire']
        );

        // Hash-routed apps read the params from the fragment
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://localhost/#/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('#/recovery?', (string) $email['html']);
        });

        $html = (string) $lastEmail['html'];
        $fragmentStart = strpos($html, '#/recovery?') + strlen('#/recovery?');
        $fragment = substr($html, $fragmentStart, strpos($html, '"', $fragmentStart) - $fragmentStart);
        parse_str(html_entity_decode($fragment), $fragmentParams);

        $this->assertSame($tokens['userId'], $fragmentParams['userId'] ?? null);
        $this->assertNotEmpty($fragmentParams['secret'] ?? null);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'localhost/recovery',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://remotehost/recovery',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://remotehost\@localhost/recovery',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'url' => 'http://user@localhost/recovery',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => 'not-found@localhost.test',
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));

        $blockedEmail = uniqid() . 'blocked@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $blockedEmail,
            'password' => 'password',
            'name' => 'Blocked User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $blockedId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $blockedId . '/status', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'status' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $blockedEmail,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));
    }

    #[Retry(count: 1)]
    public function testUpdateAccountRecovery(): void
    {
        $data = $this->setupAccountWithRecovery();
        $id = $data['id'];
        $recovery = $data['recovery'];
        $newPassword = 'test-recovery';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => $recovery,
            'password' => $newPassword,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $reuse = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => $recovery,
            'password' => $newPassword . '-reuse',
        ]);

        $this->assertEquals(401, $reuse['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::custom('ewewe'),
            'secret' => $recovery,
            'password' => $newPassword,
        ]);

        // An unknown user answers like a wrong secret, so the route doesn't reveal which accounts exist
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => 'sdasdasdasd',
            'password' => $newPassword,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testUpdateAccountRecoveryConcurrently(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $email = uniqid() . 'concurrent-recovery@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink($lastEmail['html'])['secret'];

        $responses = $this->client->callConcurrently(array_map(fn (int $attempt): array => [
            Client::METHOD_PUT,
            '/account/recovery',
            $headers,
            [
                'userId' => $userId,
                'secret' => $secret,
                'password' => 'concurrent-recovery-' . $attempt,
            ],
        ], range(1, 8)));

        $statuses = array_map(fn (array $response): int => $response['headers']['status-code'], $responses);
        $counts = array_count_values($statuses);

        $this->assertSame(1, $counts[200] ?? 0, 'Exactly one concurrent reset may consume the recovery token: ' . json_encode($statuses));
        $this->assertSame(7, $counts[401] ?? 0, 'Every other concurrent reset must be rejected: ' . json_encode($statuses));
    }

    #[Retry(count: 1)]
    public function testUpdateEmailVerificationConcurrently(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'concurrent-verification@localhost.test';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $sessionHeaders = $this->createVerifiableAccount($email, $headers);

        $verification = $this->client->call(Client::METHOD_POST, '/account/verifications/email', $sessionHeaders, [
            'url' => 'http://localhost/verification',
        ]);
        $this->assertEquals(201, $verification['headers']['status-code']);
        $userId = $verification['body']['userId'];

        $mail = $this->getLastEmailByAddress($email, function ($mail) {
            $this->assertStringContainsString('Account Verification', (string) $mail['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink((string) $mail['html'])['secret'] ?? '';
        $this->assertNotEmpty($secret);

        $responses = $this->client->callConcurrently(array_fill(0, 8, [
            Client::METHOD_PUT,
            '/account/verifications/email',
            $sessionHeaders,
            [
                'userId' => $userId,
                'secret' => $secret,
            ],
        ]));

        $statuses = array_map(fn (array $response): int => $response['headers']['status-code'], $responses);
        $counts = array_count_values($statuses);

        $this->assertSame(1, $counts[200] ?? 0, 'Exactly one concurrent confirmation may consume the verification token: ' . json_encode($statuses));
        $this->assertSame(7, $counts[401] ?? 0, 'Every other concurrent confirmation must be rejected: ' . json_encode($statuses));
    }

    #[Retry(count: 1)]
    public function testUpdateEmailVerificationOTPConcurrently(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'concurrent-verification-otp@localhost.test';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $sessionHeaders = $this->createVerifiableAccount($email, $headers);

        $verification = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', $sessionHeaders);
        $this->assertEquals(201, $verification['headers']['status-code']);
        $userId = $verification['body']['userId'];

        $mail = $this->getLastEmailByAddress($email, function ($mail) {
            $this->assertStringContainsString('Verify your email', (string) $mail['subject']);
        });
        $code = $this->extractEmailCode((string) $mail['text']);
        $this->assertNotEmpty($code);

        $responses = $this->client->callConcurrently(array_fill(0, 8, [
            Client::METHOD_PUT,
            '/account/verifications/email/otp',
            $sessionHeaders,
            [
                'userId' => $userId,
                'secret' => $code,
            ],
        ]));

        $statuses = array_map(fn (array $response): int => $response['headers']['status-code'], $responses);
        $counts = array_count_values($statuses);

        $this->assertSame(1, $counts[200] ?? 0, 'Exactly one concurrent confirmation may consume the verification code: ' . json_encode($statuses));
        $this->assertSame(7, $counts[401] ?? 0, 'Every other concurrent confirmation must be rejected: ' . json_encode($statuses));
    }

    /**
     * Register an unverified account for the address and return headers carrying its session.
     *
     * @param array<string, string> $headers
     * @return array<string, string>
     */
    private function createVerifiableAccount(string $email, array $headers): array
    {
        $password = 'password';

        $account = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        return array_merge($headers, [
            'cookie' => 'a_session_' . $headers['x-appwrite-project'] . '=' . $session['cookies']['a_session_' . $headers['x-appwrite-project']],
        ]);
    }

    public function testSessionAlert(): void
    {
        $email = uniqid() . 'session-alert@appwrite.io';
        $password = 'password123';
        $name = 'Session Alert Tester';

        // Enable session alerts
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/session-alerts', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.1',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'alerts' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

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
        $this->assertStringNotContainsStringIgnoringCase('Appwrite logo', $lastEmail['html']);

        // Verify no alert sent in OTP login
        $userId = Id::unique();
        $otpEmail = 'otpuser3-' . $userId . '@appwrite.io';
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
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));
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
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));
        $this->assertEmpty($response['body']['secret']);

        $lastEmailId = $lastEmail['id'];
        $lastEmail = $this->getLastEmailByAddress($otpEmail);
        $this->assertEquals($lastEmailId, $lastEmail['id']);
    }

    public function testCreateOAuth2AccountSession(): void
    {
        // Just ensure we have a session set up
        $this->setupAccountWithSession();

        $provider = 'mock';
        $appId = '1';
        $secret = '123456';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2', $response['headers']['location']);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them; the provider never sees them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/callback/mock/' . $this->getProject()['$id'] . '?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/mock/redirect?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $this->assertArrayHasKey('a_session_' . $this->getProject()['$id'] . '_legacy', $response['cookies']);
        $this->assertArrayHasKey('a_session_' . $this->getProject()['$id'], $response['cookies']);

        $oauthUserCookie = $response['cookies']['a_session_' . $this->getProject()['$id']];
        $this->assertNotEmpty($oauthUserCookie);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);

        // Ensure user is authenticated
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $oauthUserCookie,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('useroauth@localhost.test', $response['body']['email']);

        $oauthUserId = $response['body']['$id'];
        $this->assertNotEmpty($oauthUserId);

        // Ensure session looks as expected
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $oauthUserCookie,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($oauthUserId, $response['body']['userId']);
        $this->assertEquals('mock', $response['body']['provider']);

        // Same sign-in again, but this time with oauth2 token flow
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2', $response['headers']['location']);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them; the provider never sees them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/callback/mock/' . $this->getProject()['$id'] . '?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/mock/redirect?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?secret=', $response['headers']['location']);

        $oauthParamsString = \parse_url($response['headers']['location'], PHP_URL_QUERY);
        $oauthParams = [];
        \parse_str($oauthParamsString, $oauthParams);

        $this->assertNotEmpty($oauthParams['secret']);
        // Apps built before tokenId read userId from this redirect, so it keeps carrying both
        $this->assertNotEmpty($oauthParams['userId']);
        $this->assertNotEmpty($oauthParams['tokenId']);
        $this->assertNotSame($oauthParams['userId'], $oauthParams['tokenId']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);

        // Claim session
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $oauthParams['userId'],
            'secret' => $oauthParams['secret'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);

        $this->assertArrayHasKey('a_session_' . $this->getProject()['$id'] . '_legacy', $response['cookies']);
        $this->assertArrayHasKey('a_session_' . $this->getProject()['$id'], $response['cookies']);

        $oauthUserCookie = $response['cookies']['a_session_' . $this->getProject()['$id']];
        $this->assertNotEmpty($oauthUserCookie);

        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $oauthUserCookie,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('useroauth@localhost.test', $response['body']['email']);

        $oauthUserId = $response['body']['$id'];
        $this->assertNotEmpty($oauthUserId);

        // Ensure session looks as expected
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $oauthUserCookie,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($oauthUserId, $response['body']['userId']);
        $this->assertEquals('mock', $response['body']['provider']);

        /**
         * Test for Failure when disabled
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(412, $response['headers']['status-code']);
    }

    public function testCreateOAuth2AccountSessionLoopback(): void
    {
        $this->setupAccountWithSession();

        $provider = 'mock';

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         *
         * Loopback redirects are allowed without a registered platform.
         */
        $hosts = [
            'localhost',
            'localhost:3000',
            '127.0.0.1',
            '127.0.0.1:5173',
            '[::1]',
            '[::1]:3000',
        ];

        foreach ($hosts as $host) {
            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'success' => 'http://' . $host . '/v1/mock/tests/general/oauth2/success',
                'failure' => 'http://' . $host . '/v1/mock/tests/general/oauth2/failure',
            ], followRedirects: false);

            $this->assertEquals(301, $response['headers']['status-code'], 'Host ' . $host . ' was not allowed');
            $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2', $response['headers']['location']);
        }

        /**
         * Test for FAILURE
         *
         * Hostnames that only look like loopback must not be allowed.
         */
        $hosts = [
            '127.0.0.1.example.com',
            'localhost.example.com',
            '128.0.0.1',
            '[2001:db8::1]',
            // Only the exact loopback spellings are hardcoded
            '127.0.0.2',
            '[0:0:0:0:0:0:0:1]',
        ];

        foreach ($hosts as $host) {
            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'success' => 'http://' . $host . '/v1/mock/tests/general/oauth2/success',
                'failure' => 'http://' . $host . '/v1/mock/tests/general/oauth2/failure',
            ], followRedirects: false);

            $this->assertEquals(400, $response['headers']['status-code'], 'Host ' . $host . ' was unexpectedly allowed');
        }

        /**
         * Walk the whole token flow to prove the loopback success URL survives
         * the provider round trip and the callback validation.
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, array_merge([
            'origin' => 'http://127.0.0.1',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://127.0.0.1/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://127.0.0.1/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them; the provider never sees them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/callback/mock/' . $this->getProject()['$id'] . '?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/mock/redirect?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://127.0.0.1/v1/mock/tests/general/oauth2/success?secret=', $response['headers']['location']);

        $oauthParams = [];
        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $oauthParams);

        $this->assertNotEmpty($oauthParams['secret']);
        $this->assertNotEmpty($oauthParams['userId']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://127.0.0.1',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $oauthParams['userId'],
            'secret' => $oauthParams['secret'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);
    }

    public function testOAuth2TokenSessionProviderAccessToken(): void
    {
        // Just ensure we have a session set up
        $this->setupAccountWithSession();

        $provider = 'mock';
        $appId = '1';
        $secret = '123456';

        // Enable the mock OAuth2 provider
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Start the OAuth2 *token* flow (createOAuth2Token), NOT createOAuth2Session
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2', $response['headers']['location']);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them; the provider never sees them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/callback/mock/' . $this->getProject()['$id'] . '?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/mock/redirect?code=', $response['headers']['location']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?secret=', $response['headers']['location']);

        $oauthParamsString = \parse_url($response['headers']['location'], PHP_URL_QUERY);
        $oauthParams = [];
        \parse_str($oauthParamsString, $oauthParams);

        $this->assertNotEmpty($oauthParams['secret']);
        $this->assertNotEmpty($oauthParams['userId']);

        // Exchange the token for a session via createSession (POST /account/sessions/token)
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $oauthParams['userId'],
            'secret' => $oauthParams['secret'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);

        $sessionCookieKey = 'a_session_' . $this->getProject()['$id'];
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        $oauthUserCookie = $response['cookies'][$sessionCookieKey];
        $this->assertNotEmpty($oauthUserCookie);

        // Get the current session and ensure the provider access token was persisted
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => $sessionCookieKey . '=' . $oauthUserCookie,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);

        // The bug: session created via createOAuth2Token + createSession has an empty
        // providerAccessToken, whereas createOAuth2Session persists it (see mock provider '123456').
        $this->assertNotEmpty($response['body']['providerAccessToken']);
        $this->assertEquals('123456', $response['body']['providerAccessToken']);
    }

    /**
     * An account can hold several identities with one provider. A token is issued
     * for the one that signed in, and the session it is traded for is that one's.
     */
    public function testCreateSessionFromOAuth2TokenKeepsIdentity(): void
    {
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $first = 'first' . \bin2hex(\random_bytes(8));
        $second = 'second' . \bin2hex(\random_bytes(8));

        // The mock provider signs in the provider account named after the canonical- prefix
        $signInAs = function (string $account) use ($projectId): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ], [
                'provider' => 'mock',
                'appId' => 'canonical-' . $account,
                'secret' => '123456',
                'enabled' => true,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
        };

        try {
            // Someone signs in with one account at the provider...
            $signInAs($first);
            $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock');
            $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
            $cookie = $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey];

            // ...and, signed in, links a second account at the same provider
            $signInAs($second);
            $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock', ['cookie' => $cookie]);
            $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
            $cookie = $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey];

            $response = $this->client->call(Client::METHOD_GET, '/account/identities', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => $cookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEqualsCanonicalizing([$first, $second], \array_column($response['body']['identities'], 'providerUid'));
            $userId = $response['body']['identities'][0]['userId'];

            /**
             * Test for SUCCESS - whichever identity signs in, the session is that identity's
             */
            foreach ([$second, $first] as $account) {
                $signInAs($account);
                $response = $this->followMockOAuth2Flow('/account/tokens/oauth2/mock');
                $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?', $response['headers']['location']);

                $token = [];
                \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $token);
                $this->assertEquals($userId, $token['userId']);

                $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
                    'origin' => 'http://localhost',
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $projectId,
                ], [
                    'tokenId' => $token['userId'],
                    'secret' => $token['secret'],
                ]);

                $this->assertEquals(201, $response['headers']['status-code']);
                $this->assertEquals('mock', $response['body']['provider']);
                $this->assertEquals($account, $response['body']['providerUid']);

                $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
                    'x-appwrite-project' => $projectId,
                    'cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey],
                ]);

                $this->assertEquals(200, $response['headers']['status-code']);
                $this->assertEquals($account, $response['body']['providerUid']);
                $this->assertEquals('canonical-' . $account, $response['body']['providerAccessToken']);
            }
        } finally {
            $this->updateMockProvider(true);
        }
    }

    public function testCreateOAuth2SessionWithLegacySecret(): void
    {
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        // Before 1.9 each provider secret was stored encrypted on its own, which the API can no longer write
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $secret = [
            'data' => OpenSSL::encrypt('123456', OpenSSL::CIPHER_AES_128_GCM, System::getEnv('_APP_OPENSSL_KEY_V1'), 0, $iv, $tag),
            'method' => OpenSSL::CIPHER_AES_128_GCM,
            'iv' => \bin2hex($iv),
            'tag' => \bin2hex($tag),
            'version' => '1',
        ];

        $this->updateMockProvider(true);

        try {
            $store = function () use ($projectId, $secret): void {
                global $register;
                $authorization = new Authorization();
                $dbForPlatform = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization)->platform();

                $authorization->skip(function () use ($dbForPlatform, $projectId, $secret): void {
                    $providers = $dbForPlatform->getDocument('projects', $projectId)->getAttribute('oAuthProviders', []);
                    $providers['mockSecret'] = $secret;
                    $dbForPlatform->updateDocument('projects', $projectId, new Document(['oAuthProviders' => $providers]));
                });
            };

            if (Coroutine::getCid() >= 0) {
                $store();
            } else {
                run($store);
            }

            // The mock provider only issues tokens for the decrypted secret
            $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock');
            $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success', $response['headers']['location']);
            $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);

            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
                'x-appwrite-project' => $projectId,
                'cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey],
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals('mock', $response['body']['provider']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    public function testDeleteIdentity(): void
    {
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $account = 'identity' . \bin2hex(\random_bytes(8));

        try {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ], [
                'provider' => 'mock',
                'appId' => 'canonical-' . $account,
                'secret' => '123456',
                'enabled' => true,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);

            $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock');
            $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        } finally {
            $this->updateMockProvider(true);
        }

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey],
        ];

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(1, $response['body']['total']);
        $this->assertEquals($account, $response['body']['identities'][0]['providerUid']);
        $identityId = $response['body']['identities'][0]['$id'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/identities/' . $identityId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/identities/unknown', $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_identity_not_found', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/account/identities/' . $identityId, $headers);
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', $headers);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/identities/' . $identityId, $headers);
        $this->assertEquals(404, $response['headers']['status-code']);
    }

    /**
     * Drive the mock provider from an Appwrite OAuth2 entry route back to the
     * app's success URL. The headers (a session cookie) ride along on every
     * hop, like a browser would send them. Returns the final redirect response.
     */
    private function followMockOAuth2Flow(string $path, array $headers = [], array $params = [
        'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
        'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
    ]): array
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_GET, $path, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $headers), $params, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        // The cookies set when the flow started join the headers on the Appwrite hops,
        // as a browser would send them; the provider never sees them.
        $appwriteHeaders = $headers;
        $appwriteHeaders['cookie'] = \trim(($headers['cookie'] ?? '') . '; ' . \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies'])), '; ');

        // Provider consent, Appwrite callback, Appwrite redirect: follow each
        // Location as given rather than asserting the internal routes.
        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        for ($hop = 0; $hop < 3; $hop++) {
            $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $hop === 0 ? $headers : $appwriteHeaders, followRedirects: false);
            $this->assertEquals(301, $response['headers']['status-code']);
        }

        return $response;
    }

    public function testCreateOAuth2TokenKeepsCurrentSession(): void
    {
        // Just ensure we have a session set up
        $this->setupAccountWithSession();

        $provider = 'mock';
        $appId = '1';
        $secret = '123456';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        // Sign in through the session flow so the browser holds a session.
        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/' . $provider);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        $firstCookie = $response['cookies'][$sessionCookieKey];
        $this->assertNotEmpty($firstCookie);
        $firstCookieHeader = ['cookie' => $sessionCookieKey . '=' . $firstCookie];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'x-appwrite-project' => $projectId,
        ], $firstCookieHeader));
        $this->assertEquals(200, $response['headers']['status-code']);
        $firstSessionId = $response['body']['$id'];
        $userId = $response['body']['userId'];

        // Run the token flow while signed in. It creates no session of its own,
        // so unlike the session flow it must not remove the current one.
        $response = $this->followMockOAuth2Flow('/account/tokens/oauth2/' . $provider, $firstCookieHeader);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?secret=', $response['headers']['location']);
        $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies']);

        $oauthParams = [];
        \parse_str(\parse_url($response['headers']['location'], PHP_URL_QUERY), $oauthParams);
        $this->assertNotEmpty($oauthParams['secret']);
        $this->assertEquals($userId, $oauthParams['userId']);

        // The caller is still signed in with the session it started from.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'x-appwrite-project' => $projectId,
        ], $firstCookieHeader));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($firstSessionId, $response['body']['$id']);

        // Exchanging the token adds a session next to the existing one.
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'tokenId' => $oauthParams['userId'],
            'secret' => $oauthParams['secret'],
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);
        $this->assertNotEquals($firstSessionId, $response['body']['$id']);
        $secondSessionId = $response['body']['$id'];
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        $secondCookieHeader = ['cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey]];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', array_merge([
            'x-appwrite-project' => $projectId,
        ], $secondCookieHeader));
        $this->assertEquals(200, $response['headers']['status-code']);
        $sessionIds = \array_column($response['body']['sessions'], '$id');
        $this->assertContains($firstSessionId, $sessionIds);
        $this->assertContains($secondSessionId, $sessionIds);

        // The session flow keeps replacing the current session with the new one.
        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/' . $provider, $secondCookieHeader);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'x-appwrite-project' => $projectId,
        ], $secondCookieHeader));
        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreateOAuth2SessionRejectsPlantedNonceCookie(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $nonceCookieKey = 'a_oauth2_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $email = \uniqid() . 'planted@localhost.test';
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $signedInCookie = $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey];

        // Another browser starts a flow and stops at the provider's redirect back to Appwrite
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertArrayHasKey($nonceCookieKey, $response['cookies']);
        $plantedCookie = $nonceCookieKey . '=' . $response['cookies'][$nonceCookieKey];

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $callbackUrl = $response['headers']['location'];

        /**
         * Test for FAILURE - the signed-in browser carries that nonce, planted by a sibling site
         */
        $headers = ['cookie' => $signedInCookie . '; ' . $plantedCookie];
        $response = $oauthClient->call(Client::METHOD_GET, $callbackUrl, $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);

        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $failureParams);
        $this->assertSame('user_oauth2_state_invalid', \json_decode($failureParams['error'], true)['type']);

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', [
            'x-appwrite-project' => $projectId,
            'cookie' => $signedInCookie,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);

        // A flow started before states carried a binding
        $callback = \parse_url($callbackUrl);
        \parse_str($callback['query'], $callbackParams);
        $legacyState = \json_decode($callbackParams['state'], true);
        $this->assertArrayHasKey('binding', $legacyState);
        unset($legacyState['binding']);
        $callbackParams['state'] = \json_encode($legacyState);
        $legacyCallbackUrl = $callback['scheme'] . '://' . $callback['host'] . (isset($callback['port']) ? ':' . $callback['port'] : '') . $callback['path'] . '?' . \http_build_query($callbackParams);

        /**
         * Test for FAILURE - a signed-in browser still needs the binding
         */
        $response = $oauthClient->call(Client::METHOD_GET, $legacyCallbackUrl, $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);

        /**
         * Test for SUCCESS - a guest holding the nonce finishes it
         */
        $headers = ['cookie' => $plantedCookie];
        $response = $oauthClient->call(Client::METHOD_GET, $legacyCallbackUrl, $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $headers, followRedirects: false);
        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success', $response['headers']['location']);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
    }

    public function testCreateOAuth2SessionRejectsCallbackFromAnotherBrowser(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // One browser holds an email and password session for an account with no identities.
        $email = \uniqid() . 'user@localhost.test';
        $password = 'password';

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $signedInUserId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $signedInSessionId = $response['body']['$id'];
        $signedInCookieHeader = ['cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey]];

        // Another browser starts a flow and stops at the provider's redirect back to Appwrite,
        // so that URL, code and state included, can be opened elsewhere.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertNotEmpty($response['cookies']);
        $starterNonceCookieHeader = ['cookie' => \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']))];

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $callbackUrl = $response['headers']['location'];

        // The signed-in browser opens that URL. A top-level navigation sends its session
        // cookie, but it never held the nonce cookie of the flow it is completing.
        $response = $oauthClient->call(Client::METHOD_GET, $callbackUrl, $signedInCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $signedInCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);
        $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies']);

        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $failureParams);
        $error = \json_decode($failureParams['error'], true);
        $this->assertEquals('user_oauth2_state_invalid', $error['type']);
        $this->assertEquals(401, $error['code']);

        // A state written by hand, with no nonce at all, fares no better.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider . '/redirect', array_merge([
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader), [
            'code' => 'abcdef',
            'state' => \json_encode([
                'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
                'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
                'token' => false,
            ]),
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);
        $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies']);

        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $failureParams);
        $error = \json_decode($failureParams['error'], true);
        $this->assertEquals('user_oauth2_state_invalid', $error['type']);

        // A state that cannot be read is a bad request: JSON for an SDK, the error page for a browser.
        foreach (['not-json', '5', '{"success":["a"]}', '{"success":"http://localhost","failure":{"a":"b"}}'] as $unreadable) {
            foreach ([['x-sdk-name' => 'web'], []] as $sdk) {
                $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider . '/redirect', array_merge([
                    'origin' => 'http://localhost',
                    'x-appwrite-project' => $projectId,
                ], $signedInCookieHeader, $sdk), [
                    'code' => 'abcdef',
                    'state' => $unreadable,
                ], followRedirects: false);

                $this->assertSame(400, $response['headers']['status-code']);
                $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies']);

                if ($sdk === []) {
                    $this->assertStringStartsWith('text/html', $response['headers']['content-type']);
                } else {
                    $this->assertSame('general_argument_invalid', $response['body']['type']);
                }
            }
        }

        // The signed-in browser keeps the session it had and gained no identity.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($signedInSessionId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', array_merge([
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        // The browser that started the flow completes it, and the provider identity lands on
        // its own account, not the signed-in one.
        $response = $oauthClient->call(Client::METHOD_GET, $callbackUrl, $starterNonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $starterNonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success', $response['headers']['location']);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        $starterCookieHeader = ['cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey]];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'x-appwrite-project' => $projectId,
        ], $starterCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEquals($signedInUserId, $response['body']['$id']);
        $this->assertEquals('useroauth@localhost.test', $response['body']['email']);

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', array_merge([
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        // A client with a cookie jar that follows the redirects like a browser gets the cookie
        // back on the callback host by itself and completes the flow with no hand-carried header.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
    }

    public function testCreateOAuth2SessionKeepsConcurrentFlows(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Two flows start in the same browser, say two tabs; the second start sends back what the first one set.
        $first = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $first['headers']['status-code']);

        $second = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($first['cookies']), $first['cookies'])),
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $second['headers']['status-code']);
        $nonceCookieHeader = ['cookie' => \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($second['cookies']), $second['cookies']))];

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        // The first flow completes although it is not the one started last.
        $response = $oauthClient->call(Client::METHOD_GET, $first['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $nonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $nonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success', $response['headers']['location']);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);

        // The second flow completes as well.
        $response = $oauthClient->call(Client::METHOD_GET, $second['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $nonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $nonceCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?secret=', $response['headers']['location']);
    }

    public function testCreateOAuth2SessionReplacesCurrentSessionOnce(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $success = 'http://localhost/v1/mock/tests/general/oauth2/success';
        $failure = 'http://localhost/v1/mock/tests/general/oauth2/failure';

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // The provider always signs in the same user, and earlier tests leave it sessions. At the project's
        // session limit a sign-in deletes the user's oldest session, which would change the sessions this
        // test expects untouched; it runs under the highest limit and puts the project's back after.
        $console = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-response-format' => '1.9.1',
        ];
        $response = $this->client->call(Client::METHOD_GET, '/projects/' . $projectId, $console);
        $this->assertEquals(200, $response['headers']['status-code']);
        // 0 when the project never set one: the default, 10.
        $sessionLimit = $response['body']['authSessionsLimit'] ?: 10;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/auth/max-sessions', $console, [
            'limit' => 100,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        try {
            // The project's own requests may read a cached copy of the project for a moment.
            $this->assertEventually(function () use ($projectId) {
                $response = $this->client->call(Client::METHOD_GET, '/project/policies/session-limit', [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $projectId,
                    'x-appwrite-mode' => 'admin',
                    'cookie' => 'a_session_console=' . $this->getRoot()['session'],
                ]);
                $this->assertEquals(200, $response['headers']['status-code']);
                $this->assertEquals(100, $response['body']['total']);
            });

            // The browser signs in through the provider, so it holds the session both callbacks will ride.
            $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/' . $provider);
            $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
            $currentCookie = $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey];

            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
                'x-appwrite-project' => $projectId,
                'cookie' => $currentCookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $currentSessionId = $response['body']['$id'];

            // Earlier tests may have left the provider's user other sessions; only the current one may change.
            $response = $this->client->call(Client::METHOD_GET, '/account/sessions', [
                'x-appwrite-project' => $projectId,
                'cookie' => $currentCookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $otherSessionIds = \array_values(\array_diff(\array_column($response['body']['sessions'], '$id'), [$currentSessionId]));

            // Two flows start from that session, say two tabs; the second start sends back the nonce the first one set.
            $first = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => $currentCookie,
            ], [
                'success' => $success,
                'failure' => $failure,
            ], followRedirects: false);

            $this->assertEquals(301, $first['headers']['status-code']);

            $second = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => $currentCookie . '; ' . \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($first['cookies']), $first['cookies'])),
            ], [
                'success' => $success,
                'failure' => $failure,
            ], followRedirects: false);

            $this->assertEquals(301, $second['headers']['status-code']);
            $browserCookie = $currentCookie . '; ' . \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($second['cookies']), $second['cookies']));

            $oauthClient = new Client();
            $oauthClient->setEndpoint('');

            // Each flow goes through provider consent and the Appwrite callback, and stops at the redirect that persists the sign-in.
            $redirects = [];
            foreach ([$first, $second] as $start) {
                $response = $oauthClient->call(Client::METHOD_GET, $start['headers']['location'], followRedirects: false);
                $this->assertEquals(301, $response['headers']['status-code']);

                $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $browserCookie], followRedirects: false);
                $this->assertEquals(301, $response['headers']['status-code']);
                $this->assertStringStartsWith($this->endpoint . '/account/sessions/oauth2/' . $provider . '/redirect?code=', $response['headers']['location']);

                $redirects[] = $response['headers']['location'];
            }

            // Both callbacks land together, each carrying the same current session.
            $responses = $oauthClient->callConcurrently(\array_map(fn (string $redirect): array => [
                Client::METHOD_GET,
                $redirect,
                ['cookie' => $browserCookie],
                [],
            ], $redirects), followRedirects: false);

            $succeeded = [];
            $failed = [];
            foreach ($responses as $response) {
                $this->assertEquals(301, $response['headers']['status-code']);

                if (\str_starts_with($response['headers']['location'], $success)) {
                    $succeeded[] = $response;
                } else {
                    $failed[] = $response;
                }
            }

            // Only one replaces the current session. The other finds it gone, whether it read the session before
            // the winner committed and fails the lock or after and is no longer signed in, and is sent to failure.
            $this->assertCount(1, $succeeded);
            $this->assertCount(1, $failed);
            $this->assertArrayHasKey($sessionCookieKey, $succeeded[0]['cookies']);
            $this->assertStringStartsWith($failure . '?', $failed[0]['headers']['location']);
            $this->assertArrayNotHasKey($sessionCookieKey, $failed[0]['cookies']);

            \parse_str((string) \parse_url($failed[0]['headers']['location'], PHP_URL_QUERY), $failureParams);
            $error = \json_decode($failureParams['error'], true);
            $this->assertContains($error['type'], ['general_bad_request', 'user_oauth2_state_invalid']);

            // The session both started from is gone and exactly one replacement took its place.
            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
                'x-appwrite-project' => $projectId,
                'cookie' => $currentCookie,
            ]);

            $this->assertEquals(401, $response['headers']['status-code']);

            $replacementCookie = $sessionCookieKey . '=' . $succeeded[0]['cookies'][$sessionCookieKey];

            $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', [
                'x-appwrite-project' => $projectId,
                'cookie' => $replacementCookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $replacementSessionId = $response['body']['$id'];
            $this->assertNotEquals($currentSessionId, $replacementSessionId);

            $response = $this->client->call(Client::METHOD_GET, '/account/sessions', [
                'x-appwrite-project' => $projectId,
                'cookie' => $replacementCookie,
            ]);

            $this->assertEquals(200, $response['headers']['status-code']);
            $sessionIds = \array_column($response['body']['sessions'], '$id');
            $this->assertNotContains($currentSessionId, $sessionIds);
            $this->assertEqualsCanonicalizing([...$otherSessionIds, $replacementSessionId], $sessionIds);
        } finally {
            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/auth/max-sessions', $console, [
                'limit' => $sessionLimit,
            ]);
            $this->assertEquals(200, $response['headers']['status-code']);
        }
    }

    public function testCreateOAuth2SessionMatchesExactEmail(): void
    {
        $projectId = $this->getProject()['$id'];
        $local = 'oauth.exact.' . \bin2hex(\random_bytes(8));

        $existing = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $local . '@outlook.com',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $existing['headers']['status-code']);

        // The mock provider returns the address after the canonical- prefix as a verified email
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => 'mock',
            'appId' => 'canonical-' . $local . '@hotmail.com',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        try {
            /**
             * Test for FAILURE - an address on another domain of the same mail provider is a different account
             */
            $response = $this->followMockOAuth2Flow('/account/tokens/oauth2/mock');

            $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?', $response['headers']['location']);

            $params = [];
            \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $params);

            $this->assertNotEmpty($params['userId']);
            $this->assertNotEquals($existing['body']['$id'], $params['userId']);

            $user = $this->client->call(Client::METHOD_GET, '/users/' . $params['userId'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(200, $user['headers']['status-code']);
            $this->assertEquals($local . '@hotmail.com', $user['body']['email']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    public function testCreateOAuth2TokenStartedByServer(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // The browser is signed in to another account, which has no identities.
        $email = \uniqid() . 'user@localhost.test';
        $password = 'password';

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $signedInUserId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $signedInSessionId = $response['body']['$id'];
        $signedInCookieHeader = ['cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey]];

        // The app's server starts the flow, as a server SDK does, and keeps only the Location;
        // the nonce cookie set on that response never reaches the browser.
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
            'state' => 'app-state-123',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $callbackUrl = $response['headers']['location'];

        // The browser completes the flow with its session cookie but no nonce cookie.
        $response = $oauthClient->call(Client::METHOD_GET, $callbackUrl, $signedInCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], $signedInCookieHeader, followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/success?', $response['headers']['location']);

        // The token belongs to the provider identity's own account, not the signed-in one.
        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $successParams);
        $this->assertNotEmpty($successParams['userId']);
        $this->assertNotEmpty($successParams['secret']);
        $this->assertNotEquals($signedInUserId, $successParams['userId']);
        $this->assertSame('app-state-123', $successParams['state']);

        // The app exchanges the token for a session.
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'tokenId' => $successParams['userId'],
            'secret' => $successParams['secret'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($successParams['userId'], $response['body']['userId']);

        // The signed-in account keeps its session and gained no identity.
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($signedInSessionId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', array_merge([
            'x-appwrite-project' => $projectId,
        ], $signedInCookieHeader));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);
    }

    public function testCreateOAuth2TokenReturnsStateOnFailure(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Outside printable ASCII is refused up front, so the callback's state limit always fits.
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
            'state' => \str_repeat('😀', 256),
        ], followRedirects: false);

        $this->assertEquals(400, $response['headers']['status-code']);

        // The longest allowed state, made of characters JSON escaping doubles, still round-trips.
        $state = \str_repeat('"/\\', 85) . 'x';

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
            'state' => $state,
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        // The provider sends the user back with an error instead of a code.
        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $providerParams);

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $response = $oauthClient->call(Client::METHOD_GET, 'http://localhost/v1/account/sessions/oauth2/callback/' . $provider . '/' . $projectId . '?' . \http_build_query([
            'error' => 'access_denied',
            'state' => $providerParams['state'],
        ]), followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $response['headers']['location']);

        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $failureParams);
        $this->assertSame($state, $failureParams['state']);
        $this->assertSame('user_oauth2_provider_error', \json_decode($failureParams['error'], true)['type']);
    }

    public function testCreateOidcOAuth2Token(): void
    {
        $provider = 'oidc';
        $appId = '1';

        // Valid well-known configuration
        $secret = '{
            "wellKnownEndpoint": "https://accounts.google.com/.well-known/openid-configuration",
            "authorizationEndpoint": "https://accounts.google.com/o/oauth2/v2/auth",
            "tokenEndpoint": "https://oauth2.googleapis.com/token",
            "userinfoEndpoint": "https://openidconnect.googleapis.com/v1/userinfo"
        }';

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'provider' => $provider,
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], true, false);

        $this->assertEquals(301, $response['headers']['status-code']);

        // Invalid well-known configuration
        $secret = '{}';

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'provider' => $provider,
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(500, $response['headers']['status-code']);

        // Clean up - disable the OIDC provider to avoid polluting other parallel tests
        $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'enabled' => false,
        ]);
    }

    public function testBlockedAccount(): void
    {
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name (blocked)';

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

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $id . '/status', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'status' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(403, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(403, $response['headers']['status-code']);
    }


    public function testSelfBlockedAccount(): void
    {
        $email = uniqid() . 'user55@localhost.test';
        $password = 'password';
        $name = 'User Name (self blocked)';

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

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/status', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ], [
            'status' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('a_session_' . $this->getProject()['$id'] . '=deleted', (string) $response['headers']['set-cookie']);
        $this->assertEquals('[]', $response['headers']['x-fallback-cookies']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(403, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(403, $response['headers']['status-code']);
    }

    public function testCreateJWT(): void
    {
        $email = uniqid() . 'user@localhost.test';
        $password = 'password';
        $name = 'User Name (JWT)';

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

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals(119, $response['headers']['x-ratelimit-remaining']);
        $this->assertNotEmpty($response['body']['jwt']);
        $this->assertIsString($response['body']['jwt']);

        $jwt = $response['body']['jwt'];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => 'wrong-token',
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Ensure a JWT cannot be created from a request authorized with a JWT
        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]));

        $this->assertEquals(403, $response['headers']['status-code']);
        $this->assertEquals('user_jwt_creation_denied', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/sessions/' . $sessionId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $this->assertJwtRefused([
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ], 'general_unauthorized_scope');

        // Test JWT with custom duration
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

        $response = $this->client->call(Client::METHOD_POST, '/account/jwt', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'duration' => 5
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['jwt']);

        $jwt = $response['body']['jwt'];

        // Ensure JWT works before expiration
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        // Wait for JWT to expire
        \sleep(6);

        // Ensure JWT no longer works after expiration
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-jwt' => $jwt,
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertJwtRefused(['x-appwrite-jwt' => $jwt], 'user_jwt_invalid');

        // Header parameters that are not strings are refused like any other invalid token
        [, $payload, $signature] = \explode('.', $jwt);
        foreach ([['alg' => 'HS256', 'kid' => ['key']], ['alg' => ['HS256']]] as $header) {
            $header = \rtrim(\strtr(\base64_encode(\json_encode($header)), '+/', '-_'), '=');
            $this->assertJwtRefused(['x-appwrite-jwt' => "$header.$payload.$signature"], 'user_jwt_invalid');
        }
    }

    /** @param array<string, string> $headers */
    private function assertJwtRefused(array $headers, string $reason): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', $headers + [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame($reason, $response['body']['type']);
        $this->assertNotContains('jwt', \array_keys($response['body']));
    }

    public function testCreateAnonymousAccount(): void
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        \usleep(1000 * 30); // wait for 30ms to let the shutdown update accessedAt

        $apiKey = $this->getProject()['apiKey'];
        $userId = $response['body']['userId'];
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $apiKey,
        ]));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('accessedAt', $response['body']);

        $this->assertNotEmpty($response['body']['accessedAt']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreateAnonymousAccountVerification(): void
    {
        $session = $this->createAnonymousSession();
        $response = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'url' => 'http://localhost/verification',
        ]);

        $this->assertEquals(400, $response['body']['code']);
        $this->assertEquals('user_email_not_found', $response['body']['type']);
    }

    public function testUpdateAnonymousAccountPassword(): void
    {
        $session = $this->createAnonymousSession();
        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'oldPassword' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateAnonymousAccountEmail(): void
    {
        $session = $this->createAnonymousSession();
        $email = uniqid() . 'new@localhost.test';

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'email' => $email,
            'password' => '',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testConvertAnonymousAccount(): void
    {
        $session = $this->createAnonymousSession();
        $email = uniqid() . 'new@localhost.test';
        $password = 'new-password';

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
            'password' => $password
        ]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $email = uniqid() . 'new@localhost.test';

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/verification', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'url' => 'http://localhost'
        ]);


        $this->assertEquals(201, $response['headers']['status-code']);
    }

    public function testConvertAnonymousAccountMagicURL(): void
    {
        $projectId = $this->getProject()['$id'];
        $session = $this->createAnonymousSession();
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ];

        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertEquals(200, $account['headers']['status-code']);
        $userId = $account['body']['$id'];
        $this->assertEmpty($account['body']['email']);

        /**
         * Test for SUCCESS
         */
        $email = uniqid() . 'magic@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'url' => 'http://localhost/auth/magic-url',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($email);
        $text = (string) ($mail['text'] ?? '');
        $start = strpos($text, '/auth/magic-url?');
        $this->assertNotFalse($start, 'The magic URL email must carry the link');
        $link = strtok(substr($text, $start), "\r\n ");
        $params = [];
        \parse_str((string) \parse_url((string) $link, PHP_URL_QUERY), $params);
        $this->assertSame($userId, $params['userId'] ?? null, 'The magic link must belong to the signed-in anonymous account');
        $firstLink = $params;

        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertSame($userId, $account['body']['$id']);
        $this->assertSame($email, $account['body']['email']);
        $this->assertSame([$email], \array_column($account['body']['targets'], 'identifier'), 'The attached email must be registered as a target');

        // A retry with a corrected address replaces the unverified one on the same account
        $corrected = uniqid() . 'magic-corrected@localhost.test';
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => Id::unique(),
            'email' => $corrected,
            'url' => 'http://localhost/auth/magic-url',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($corrected);
        $text = (string) ($mail['text'] ?? '');
        $start = strpos($text, '/auth/magic-url?');
        $this->assertNotFalse($start, 'The magic URL email must carry the link');
        $link = strtok(substr($text, $start), "\r\n ");
        $params = [];
        \parse_str((string) \parse_url((string) $link, PHP_URL_QUERY), $params);
        $this->assertSame($userId, $params['userId'] ?? null, 'The corrected magic link must belong to the same account');

        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertSame($userId, $account['body']['$id']);
        $this->assertSame($corrected, $account['body']['email']);
        $this->assertSame([$corrected], \array_column($account['body']['targets'], 'identifier'), 'The replaced address must not stay a target');

        // The link sent to the replaced address no longer signs in
        $stale = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $firstLink['userId'],
            'secret' => $firstLink['secret'],
        ]);
        $this->assertEquals(401, $stale['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $params['userId'],
            'secret' => $params['secret'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertSame($userId, $session['body']['userId']);
    }

    public function testConvertAnonymousAccountOAuth2(): void
    {
        // Clean up any existing user with the mock OAuth email to prevent
        // conflicts with parallel tests that also use the mock provider
        $this->deleteUserByEmail('useroauth@localhost.test');

        $session = $this->createAnonymousSession();
        $provider = 'mock';
        $appId = '1';
        $secret = '123456';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);

        $userId = $response['body']['$id'] ?? '';

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Delete any user with the mock OAuth email right before the OAuth call
        // to minimize the race window with parallel tests
        $this->deleteUserByEmail('useroauth@localhost.test');

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $sessionCookieKey = 'a_session_' . $this->getProject()['$id'];
        $this->assertArrayHasKey(
            $sessionCookieKey,
            $response['cookies'],
            "Failed asserting that session cookie '$sessionCookieKey' is set. Cookies: " . json_encode($response['cookies'])
        );
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($response['body']['$id'], $userId);
        $this->assertEquals('User Name', $response['body']['name']);
        $this->assertEquals('useroauth@localhost.test', $response['body']['email']);

        // Since we only support one oauth user, let's also check updateSession here

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEquals('123456', $response['body']['providerAccessToken']);
        $this->assertEquals('tuvwxyz', $response['body']['providerRefreshToken']);
        $this->assertGreaterThan(DateTime::addSeconds(new \DateTime(), 14400 - 5), $response['body']['providerAccessTokenExpiry']); // 5 seconds allowed networking delay

        $initialExpiry = $response['body']['providerAccessTokenExpiry'];

        // Fetch initial avatar photo before session update
        $initialPhotoResponse = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ], [
            'width' => 64,
            'height' => 64,
        ]);
        $this->assertEquals(200, $initialPhotoResponse['headers']['status-code']);
        $initialPhoto = $initialPhotoResponse['body'];

        sleep(3);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['providerAccessToken']);
        $this->assertEquals('tuvwxyz', $response['body']['providerRefreshToken']);
        $this->assertNotEquals($initialExpiry, $response['body']['providerAccessTokenExpiry']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['providerAccessTokenExpiry']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        // Verify that updateSession refetched the photo and the served avatar content changed
        $refreshedPhotoResponse = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ], [
            'width' => 64,
            'height' => 64,
        ]);

        $this->assertEquals(200, $refreshedPhotoResponse['headers']['status-code']);
        $this->assertEquals('image/png', $refreshedPhotoResponse['headers']['content-type']);
        $this->assertNotEquals($initialPhoto, $refreshedPhotoResponse['body']);

        // Clean up - delete the user
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $userId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testOAuthUnverifiedEmailCannotLinkToExistingAccount(): void
    {
        $provider = 'mock-unverified';
        $appId = '1';
        $secret = '123456';

        // First, create a user with the same email that the unverified OAuth will try to use
        $email = 'useroauthunverified@localhost.test';
        $password = 'password';

        // Clean up any existing user with this email from parallel tests
        $this->deleteUserByEmail($email);

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $existingUserId = $response['body']['$id'];

        // Enable the mock-unverified provider
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Attempt OAuth login with unverified email - should fail because existing user has same email
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('failure', $response['body']['result']);

        // Clean up - delete the user
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $existingUserId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testCreateAccountAfterOAuth2AccountDelete(): void
    {
        // A fresh project keeps the fixed mock OAuth email away from parallel tests.
        $projectId = $this->getProject(true)['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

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

        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock', ['x-appwrite-project' => $projectId]);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => 'useroauth@localhost.test',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
    }

    /**
     * The default OAuth success URL redirects straight to appwrite-callback-{project}://,
     * carrying the session the native SDKs store.
     */
    public function testOAuthDefaultSuccessRedirectsToApp(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Omit success and failure so Appwrite uses the default relay URLs
        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/' . $provider, params: []);

        $location = $response['headers']['location'];
        $this->assertStringStartsWith('appwrite-callback-' . $projectId . '://?', $location);

        // parse_url() rejects a scheme with no host, so read the query directly
        $query = [];
        \parse_str(\explode('?', $location, 2)[1], $query);

        // Native SDKs store the handoff as their session cookie
        $response = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => ($query['key'] ?? '') . '=' . ($query['secret'] ?? ''),
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    /**
     * The default OAuth failure URL redirects straight to appwrite-callback-{project}://,
     * carrying `project` and the real OAuth error.
     */
    public function testOAuthDefaultFailureRedirectIncludesProject(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Omit failure so Appwrite uses the default relay URL (/auth/oauth2/failure)
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2', $response['headers']['location']);

        $mockQuery = [];
        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $mockQuery);
        $this->assertNotEmpty($mockQuery['state'] ?? null);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        // Simulate provider returning an error (same path as a real OAuth denial)
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/callback/' . $provider . '/' . $projectId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $startCookies,
        ], [
            'error' => 'access_denied',
            'error_description' => 'The user denied the request',
            'state' => $mockQuery['state'],
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringContainsString('/account/sessions/oauth2/' . $provider . '/redirect?', (string) $response['headers']['location']);

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $location = $response['headers']['location'];
        $this->assertStringStartsWith('appwrite-callback-' . $projectId . '://?', $location);

        // parse_url() rejects a scheme with no host, so read the query directly
        $query = [];
        \parse_str(\explode('?', $location, 2)[1], $query);
        $this->assertEquals($projectId, $query['project'] ?? null);
        $this->assertNotEmpty($query['error'] ?? null);

        $error = \json_decode($query['error'], true);
        $this->assertIsArray($error);
        $this->assertArrayHasKey('message', $error);
        $this->assertArrayHasKey('type', $error);
        $this->assertStringContainsString('access_denied', (string) $error['message']);
    }

    /**
     * Custom failure URLs must not have `project` forced onto them — only the default
     * Appwrite failure relay path gets that query param (mirrors success-path gating).
     */
    public function testOAuthCustomFailureRedirectOmitsProject(): void
    {
        $provider = 'mock';
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $mockQuery = [];
        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $mockQuery);
        $this->assertNotEmpty($mockQuery['state'] ?? null);

        // The cookies set when the flow started go to the Appwrite hops, as a browser would send them.
        $startCookies = \implode('; ', \array_map(fn (string $name, string $value): string => $name . '=' . $value, \array_keys($response['cookies']), $response['cookies']));

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/callback/' . $provider . '/' . $projectId, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $startCookies,
        ], [
            'error' => 'access_denied',
            'error_description' => 'The user denied the request',
            'state' => $mockQuery['state'],
        ], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $oauthClient = new Client();
        $oauthClient->setEndpoint('');
        $response = $oauthClient->call(Client::METHOD_GET, $response['headers']['location'], ['cookie' => $startCookies], followRedirects: false);

        $this->assertEquals(301, $response['headers']['status-code']);

        $location = $response['headers']['location'];
        $this->assertStringStartsWith('http://localhost/v1/mock/tests/general/oauth2/failure?', $location);

        $query = [];
        \parse_str((string) \parse_url($location, PHP_URL_QUERY), $query);

        $this->assertArrayNotHasKey('project', $query);
        $this->assertNotEmpty($query['error'] ?? null);
        $this->assertStringContainsString('access_denied', (string) \json_decode($query['error'], true)['message']);
    }

    public function testOAuthVerifiedEmailCanLinkToExistingAccount(): void
    {
        $provider = 'mock';
        $appId = '1';
        $secret = '123456';
        $email = 'useroauth@localhost.test';

        // Clean up any existing user with this email from parallel tests
        $this->deleteUserByEmail($email);

        // Create a user with the same email that the verified OAuth will try to use
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $existingUserId = $response['body']['$id'];

        // Enable the mock provider
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // Attempt OAuth login with verified email - should succeed and link to existing account
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);

        // Verify the OAuth identity was linked to the existing user
        $sessionCookieKey = 'a_session_' . $this->getProject()['$id'];
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($existingUserId, $response['body']['$id']);
        $this->assertEquals($email, $response['body']['email']);
        // The provider vouched for the address, so the adopted account needs no verification email
        $this->assertTrue($response['body']['emailVerification']);

        // Clean up - delete the user
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $existingUserId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]));

        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testOAuthVerifiedEmailDoesNotAdoptMfaAccount(): void
    {
        // A fresh project keeps the fixed mock OAuth email away from parallel tests.
        $project = $this->getProject(true);
        $provider = 'mock';
        $email = 'useroauth@localhost.test';

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $existingUserId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $existingUserId . '/verification', $serverHeaders, [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $existingUserId . '/mfa', $serverHeaders, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $project['$id'] . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // The provider vouching for the address does not stand in for the account's second factor
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('failure', $response['body']['result']);

        // Nothing was linked, so the provider identity cannot sign in on its own later
        $identities = $this->client->call(Client::METHOD_GET, '/users/identities', $serverHeaders, [
            'queries' => [Query::equal('userId', [$existingUserId])->toString()],
        ]);
        $this->assertEquals(200, $identities['headers']['status-code']);
        $this->assertSame(0, $identities['body']['total']);
    }

    public function testOAuthVerifiedEmailRevokesUnverifiedAccountCredentials(): void
    {
        // A fresh project keeps the fixed mock OAuth email away from parallel tests.
        $projectId = $this->getProject(true)['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $email = 'useroauth@localhost.test';
        $password = 'password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $existingUserId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $existingSession = $response['cookies'][$sessionCookieKey];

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

        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock', ['x-appwrite-project' => $projectId]);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);
        $session = $response['cookies'][$sessionCookieKey];

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => $sessionCookieKey . '=' . $session,
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($existingUserId, $account['body']['$id']);
        $this->assertTrue($account['body']['emailVerification']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => $sessionCookieKey . '=' . $existingSession,
        ]));
        $this->assertEquals(401, $account['headers']['status-code']);

        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(401, $login['headers']['status-code']);
    }

    public function testOAuthVerifiedEmailClaimsUnverifiedMfaAccount(): void
    {
        // A fresh project keeps the fixed mock OAuth email away from parallel tests.
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        // Someone registers the mock provider's address without proving it, then turns on MFA with a phone they do control
        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => 'useroauth@localhost.test',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $squatterId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatterId . '/phone', $serverHeaders, [
            'number' => '+1' . \random_int(2000000000, 9999999999),
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatterId . '/verification/phone', $serverHeaders, [
            'phoneVerification' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatterId . '/mfa', $serverHeaders, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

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

        // The address's real owner still claims the account; the squatter's MFA does not keep them out
        $response = $this->followMockOAuth2Flow('/account/sessions/oauth2/mock', ['x-appwrite-project' => $projectId]);
        $this->assertArrayHasKey($sessionCookieKey, $response['cookies']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => $sessionCookieKey . '=' . $response['cookies'][$sessionCookieKey],
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($squatterId, $account['body']['$id']);
        $this->assertTrue($account['body']['emailVerification']);
        $this->assertFalse($account['body']['mfa']);
    }

    public function testNativeAppIdIsNoWebHost(): void
    {
        $project = $this->getProject(true);
        // Read as a DNS name, an app ID is a public domain someone else may register.
        $applicationId = 'com.acme' . \bin2hex(\random_bytes(4)) . '.app';

        $platform = $this->client->call(Client::METHOD_POST, '/project/platforms/android', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'platformId' => Id::unique(),
            'name' => 'Android',
            'applicationId' => $applicationId,
        ]);
        $this->assertSame(201, $platform['headers']['status-code'], \json_encode($platform['body']));

        $magicUrl = fn (string $origin, string $url) => $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', [
            'origin' => $origin,
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => 'native-' . \uniqid() . '@appwrite.io',
            'url' => $url,
        ]);

        /**
         * Test for SUCCESS
         */
        // The Android SDK sends its app ID on its own scheme.
        $response = $magicUrl('appwrite-android://' . $applicationId, 'http://localhost/magic');
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));

        /**
         * Test for FAILURE
         */
        // A web origin on the app ID is not the app, so it gets neither credentialed CORS nor a pass.
        $response = $magicUrl('https://' . $applicationId, 'http://localhost/magic');
        $this->assertSame(403, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame(Exception::GENERAL_UNKNOWN_ORIGIN, $response['body']['type']);
        $this->assertArrayNotHasKey('access-control-allow-origin', $response['headers']);

        // And a link carrying the secret is never sent to it.
        $response = $magicUrl('http://localhost', 'https://' . $applicationId . '/magic');
        $this->assertSame(400, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testCreateMagicURLSessionRevokesUnverifiedAccountCredentials(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => $data['id'],
            'email' => $data['email'],
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($data['email']);
        $secret = substr($mail['text'], strpos($mail['text'], '&secret=', 0) + 8, 64);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', $headers, [
            'userId' => $data['id'],
            'secret' => $secret,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertTrue($account['body']['emailVerification']);

        /**
         * Test for FAILURE
         * The registrant's session and password no longer reach the claimed account.
         */
        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ]));
        $this->assertEquals(401, $account['headers']['status-code']);

        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $data['email'],
            'password' => $data['password'],
        ]);
        $this->assertEquals(401, $login['headers']['status-code']);
    }

    public function testUpdateRecoveryRevokesUnverifiedAccountCredentials(): void
    {
        $data = $this->createFreshAccountWithSession();
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', \array_merge($headers, [
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $data['session'],
        ]), [
            'phone' => '+1202' . \random_int(1000000, 9999999),
            'password' => $data['password'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $data['email'],
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $secret = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($data['email'], function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        })['html'])['secret'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $data['id'],
            'secret' => $secret,
            'password' => 'recovered-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->createSessionCookie($data['email'], 'recovered-password')['headers']);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertTrue($account['body']['emailVerification']);

        /**
         * Test for FAILURE
         * The phone the registrant added is no longer a way in.
         */
        $this->assertEmpty($account['body']['phone']);
    }

    public function testClaimingUnverifiedEmailKeepsMFAInForce(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $serverHeaders = \array_merge($headers, ['x-appwrite-key' => $this->getProject()['apiKey']]);
        $ownerHeaders = \array_merge($headers, ['cookie' => 'a_session_' . $projectId . '=' . $data['session']]);

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $ownerHeaders);
        $this->assertSame(200, $authenticator['headers']['status-code']);
        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $ownerHeaders, [
            'otp' => $totp->now(),
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $mfa = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $ownerHeaders, ['mfa' => true]);
        $this->assertSame(200, $mfa['headers']['status-code']);
        $this->assertFalse($mfa['body']['emailVerification']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $headers, [
            'userId' => $data['id'],
            'email' => $data['email'],
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $mail = $this->getLastEmailByAddress($data['email']);
        $secret = substr($mail['text'], strpos($mail['text'], '&secret=', 0) + 8, 64);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', $headers, [
            'userId' => $data['id'],
            'secret' => $secret,
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        // The mailbox alone is one factor, the session must still pass the TOTP challenge
        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]));
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['id'], $serverHeaders);
        $this->assertTrue($user['body']['mfa']);
        $this->assertFalse($user['body']['emailVerification']);
        $factors = $this->client->call(Client::METHOD_GET, '/users/' . $data['id'] . '/mfa/factors', $serverHeaders);
        $this->assertTrue($factors['body']['totp']);
        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $data['email'],
            'password' => $data['password'],
        ]);
        $this->assertSame(201, $login['headers']['status-code']);

        // A recovery email resets the password but cannot discard the second factor either
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $data['email'],
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);
        $secret = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($data['email'], function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        })['html'])['secret'];
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $data['id'],
            'secret' => $secret,
            'password' => 'recovered-password',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->createSessionCookie($data['email'], 'recovered-password')['headers']);
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $data['id'], $serverHeaders);
        $this->assertTrue($user['body']['mfa']);
        $this->assertFalse($user['body']['emailVerification']);
        $factors = $this->client->call(Client::METHOD_GET, '/users/' . $data['id'] . '/mfa/factors', $serverHeaders);
        $this->assertTrue($factors['body']['totp']);
    }

    public function testCreatePhoneSessionRevokesUnverifiedAccountCredentials(): void
    {
        $this->ensurePhoneAuthEnabled();

        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $sessionHeaders = \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ]);

        // The registrant verifies their own email, then adds a phone they do not own
        $response = $this->client->call(Client::METHOD_POST, '/account/verification', $sessionHeaders, [
            'url' => 'http://localhost/verification',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $secret = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($data['email'])['html'])['secret'];
        $response = $this->client->call(Client::METHOD_PUT, '/account/verification', $sessionHeaders, [
            'userId' => $data['id'],
            'secret' => $secret,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $number = '+1' . substr(str_replace('.', '', (string) microtime(true)) . getmypid() . random_int(100, 999), -9);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $sessionHeaders, [
            'phone' => $number,
            'password' => $data['password'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['emailVerification']);
        $this->assertFalse($response['body']['phoneVerification']);

        // The phone's owner signs in by OTP, and the response carries a fresh token ID rather than the account's or the caller's
        $alias = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $headers, [
            'userId' => $alias,
            'phone' => $number,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $tokenId = $response['body']['$id'];
        $this->assertSame($tokenId, $response['body']['userId']);
        $this->assertNotSame($alias, $tokenId);
        $this->assertNotSame($data['id'], $tokenId);

        $sms = $this->getLastRequestForProject(
            $projectId,
            Scope::REQUEST_TYPE_SMS,
            [
                'header_X-Username' => 'username',
                'header_X-Key' => 'password',
                'method' => 'POST',
            ],
            probe: function (array $request) use ($number) {
                $this->assertEquals($number, $request['data']['to'] ?? null);
            }
        );

        /**
         * Test for SUCCESS
         */
        // The deprecated route takes the returned userId, which is the token's ID
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $headers, [
            'userId' => $tokenId,
            'secret' => \explode(' ', $sms['data']['message'])[0],
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertSame($data['id'], $response['body']['userId']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($number, $account['body']['phone']);
        $this->assertTrue($account['body']['phoneVerification']);

        /**
         * Test for FAILURE
         * The registrant's session, password and email no longer reach the claimed account.
         */
        $registrant = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders);
        $this->assertEquals(401, $registrant['headers']['status-code']);

        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $data['email'],
            'password' => $data['password'],
        ]);
        $this->assertEquals(401, $login['headers']['status-code']);

        $this->assertEmpty($account['body']['email']);
        $this->assertFalse($account['body']['emailVerification']);
    }

    public function testCreateOAuth2SessionWithoutEmail(): void
    {
        $provider = 'mock-no-email';
        $appId = '1';
        $secret = '123456';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;

        // Enable the mock-no-email provider
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => $provider,
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        // A provider that returns no email can still create an account
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['email']);
        $this->assertFalse($response['body']['emailVerification']);
        $this->assertEquals('User Name NoEmail', $response['body']['name']);
        $userId = $response['body']['$id'];

        // A repeated login with the same provider identity connects to the same account
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);

        // Linking a provider that returns an email backfills the account email and creates a messaging target
        $backfillEmail = 'useroauthunverified@localhost.test';
        $this->deleteUserByEmail($backfillEmail);

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'provider' => 'mock-unverified',
            'appId' => $appId,
            'secret' => $secret,
            'enabled' => true,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/mock-unverified', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $session,
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['$id']);
        $this->assertEquals($backfillEmail, $response['body']['email']);
        $this->assertFalse($response['body']['emailVerification']);
        $emailTargets = \array_filter(
            $response['body']['targets'],
            fn ($target) => $target['providerType'] === 'email' && $target['identifier'] === $backfillEmail
        );
        $this->assertCount(1, $emailTargets);

        // Another user cannot link an identity that is already connected to a different account
        $email = uniqid() . 'oauthnoemail@localhost.test';
        $password = 'password';

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $secondUserId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $secondSession = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => $sessionCookieKey . '=' . $secondSession,
        ]), [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('failure', $response['body']['result']);

        // Clean up - delete both users
        foreach ([$userId, $secondUserId] as $id) {
            $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $id, array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            $this->assertEquals(204, $response['headers']['status-code']);
        }
    }

    /**
     * A link-only provider names something people share (Bird names a workspace), so its identity must never sign
     * anyone in: a signed-out caller is refused even once a signed-in user has linked the same identity.
     */
    public function testCreateOAuth2SessionLinkOnlyProviderNeverSignsIn(): void
    {
        $provider = 'mock-link-only';
        $projectId = $this->getProject()['$id'];
        $sessionCookieKey = 'a_session_' . $projectId;
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $urls = [
            'success' => 'http://localhost/v1/mock/tests/general/oauth2/success',
            'failure' => 'http://localhost/v1/mock/tests/general/oauth2/failure',
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/oauth2', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'provider' => $provider,
            'appId' => '1',
            'secret' => '123456',
            'enabled' => true,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        // Signed out, neither the session nor the token flow creates an account
        foreach (['/account/sessions/oauth2/', '/account/tokens/oauth2/'] as $route) {
            $response = $this->client->call(Client::METHOD_GET, $route . $provider, $headers, $urls);
            $this->assertEquals(400, $response['headers']['status-code'], $route);
            $this->assertEquals('failure', $response['body']['result'], $route);
            $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies'], $route);
        }

        // Signed in, the identity links to the caller's account
        $email = uniqid() . 'oauthlinkonly@localhost.test';
        $password = 'password';
        $response = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, array_merge($headers, [
            'cookie' => $sessionCookieKey . '=' . $session,
        ]), $urls);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('success', $response['body']['result']);
        $session = $response['cookies'][$sessionCookieKey];

        $response = $this->client->call(Client::METHOD_GET, '/account/identities', array_merge($headers, [
            'cookie' => $sessionCookieKey . '=' . $session,
        ]));
        $this->assertEquals(200, $response['headers']['status-code']);
        $linked = \array_values(\array_filter($response['body']['identities'], fn (array $identity) => $identity['provider'] === $provider));
        $this->assertCount(1, $linked);
        $this->assertEquals($userId, $linked[0]['userId']);

        // Signed out again, the linked identity still does not sign anyone in as that user
        foreach (['/account/sessions/oauth2/', '/account/tokens/oauth2/'] as $route) {
            $response = $this->client->call(Client::METHOD_GET, $route . $provider, $headers, $urls);
            $this->assertEquals(400, $response['headers']['status-code'], $route);
            $this->assertEquals('failure', $response['body']['result'], $route);
            $this->assertArrayNotHasKey($sessionCookieKey, $response['cookies'], $route);
        }
    }

    public function testGetSessionByID(): void
    {
        $session = $this->createAnonymousSession();

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEquals('anonymous', $response['body']['provider']);

        $sessionID = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/' . $sessionID, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEquals('anonymous', $response['body']['provider']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/97823askjdkasd80921371980', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testUpdateAccountNameSearch(): void
    {
        $data = $this->setupAccountWithUpdatedName();
        $id = $data['id'];
        $newName = 'Lorem';

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'search' => $newName,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        // In parallel execution, there may be more users with name 'Lorem'
        $this->assertGreaterThanOrEqual(1, count($response['body']['users']));
        // Find our user in the results
        $foundUser = null;
        foreach ($response['body']['users'] as $user) {
            if ($user['$id'] === $id) {
                $foundUser = $user;
                break;
            }
        }
        $this->assertNotNull($foundUser, 'User should be found in search results');
        $this->assertEquals($newName, $foundUser['name']);

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'search' => $id,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($newName, $response['body']['users'][0]['name']);
    }

    public function testUpdateAccountEmailSearch(): void
    {
        $data = $this->setupAccountWithUpdatedEmail();
        $id = $data['id'];
        $email = $data['email'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'search' => '"' . $email . '"',

        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['email'], $email);

        $response = $this->client->call(Client::METHOD_GET, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'search' => $id,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['users']);
        $this->assertCount(1, $response['body']['users']);
        $this->assertEquals($response['body']['users'][0]['email'], $email);
    }

    public function testANewUserCannotHaveTheIdZero(): void
    {
        $this->ensurePhoneAuthEnabled();
        $project = $this->getProject();
        $headers = [
            'host' => \parse_url($this->endpoint, PHP_URL_HOST),
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ];
        $asServer = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
        $countUsers = function (string $attribute, string $value) use ($asServer): int {
            $response = $this->client->call(Client::METHOD_GET, '/users', $asServer, [
                'queries' => [Query::equal($attribute, [$value])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            return $response['body']['total'];
        };

        // The proxy may send these routes to the Rust API, so the PHP API is asked directly too
        $clients = ['proxy' => $this->client, 'php' => (new Client())->setEndpoint('http://appwrite/v1')];
        foreach ($clients as $name => $client) {
            $unique = $name . \uniqid();
            $number = '+1' . \substr(\str_replace('.', '', (string) \microtime(true)) . \getmypid() . \random_int(100, 999), -9);
            $requests = [
                '/account' => ['email' => "zero-{$unique}@localhost.test", 'password' => 'correct horse battery'],
                '/account/tokens/email' => ['email' => "zero-email-{$unique}@localhost.test"],
                '/account/tokens/magic-url' => ['email' => "zero-magic-{$unique}@localhost.test"],
                '/account/tokens/phone' => ['phone' => $number],
            ];

            foreach ($requests as $path => $params) {
                $attribute = \array_key_first($params);

                /**
                 * Test for FAILURE
                 */
                $response = $client->call(Client::METHOD_POST, $path, $headers, ['userId' => '0', ...$params]);
                $this->assertSame(400, $response['headers']['status-code'], "{$name} {$path}");
                $this->assertSame('general_argument_invalid', $response['body']['type'], "{$name} {$path}");
                $this->assertStringStartsWith('Invalid `userId` param: ', $response['body']['message'], "{$name} {$path}");
                $this->assertSame(0, $countUsers($attribute, $params[$attribute]), "{$name} {$path}");

                /**
                 * Test for SUCCESS
                 */
                $response = $client->call(Client::METHOD_POST, $path, $headers, ['userId' => 'unique()', ...$params]);
                $this->assertSame(201, $response['headers']['status-code'], "{$name} {$path}");
                if ($path === '/account') {
                    continue;
                }

                // The address or the number has an account now, so the ID is not used
                $response = $client->call(Client::METHOD_POST, $path, $headers, ['userId' => '0', ...$params]);
                $this->assertSame(201, $response['headers']['status-code'], "{$name} {$path}");
                $this->assertSame(1, $countUsers($attribute, $params[$attribute]), "{$name} {$path}");
            }
        }
    }

    public function testCreatePhone(): void
    {
        $number = '+123456789';

        /**
         * Test for SUCCESS
         */
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'phone' => $number,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        $smsRequest = $this->getLastRequestForProject(
            $this->getProject()['$id'],
            Scope::REQUEST_TYPE_SMS,
            [
                'header_X-Username' => 'username',
                'header_X-Key' => 'password',
                'method' => 'POST',
            ],
            probe: function (array $request) use ($number) {
                $this->assertEquals('Appwrite Mock Message Sender', $request['headers']['User-Agent'] ?? null);
                $this->assertEquals('username', $request['headers']['X-Username'] ?? null);
                $this->assertEquals('password', $request['headers']['X-Key'] ?? null);
                $this->assertEquals('POST', $request['method'] ?? null);
                $this->assertEquals('+123456789', $request['data']['from'] ?? null);
                $this->assertEquals($number, $request['data']['to'] ?? null);
            }
        );

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique()
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Existing user ID with a different phone -> SHOULD FAIL with 409, not 500
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'phone' => '+123456780',
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);
    }

    public function testCreateEmailTokenWithExistingUserId(): void
    {
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'email' => uniqid() . 'token-conflict@localhost.test',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'email' => uniqid() . 'other@localhost.test',
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'email' => uniqid() . 'other@localhost.test',
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);
    }

    public function testCreateSessionWithPhone(): void
    {
        $data = $this->setupPhoneAccount();
        $id = $data['id'];
        $token = explode(" ", $data['token'])[0];
        $number = $data['number'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::custom('ewewe'),
            'secret' => $token,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => 'sdasdasdasd',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => $token,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);

        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['phone'], $number);
        $this->assertTrue($response['body']['phoneVerification']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => $token,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreateSessionWithPhoneAfterPhoneUpdate(): void
    {
        $this->ensurePhoneAuthEnabled();
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $numbers = \array_map(fn (int $index): string => '+1' . \substr(\str_replace('.', '', (string) \microtime(true)) . \getmypid() . $index . \random_int(10, 99), -9), [1, 2, 3]);

        $createToken = function (string $userId, string $number) use ($projectId, $headers): string {
            $response = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $headers, [
                'userId' => $userId,
                'phone' => $number,
            ]);
            $this->assertEquals(201, $response['headers']['status-code']);

            $sms = $this->getLastRequestForProject($projectId, Scope::REQUEST_TYPE_SMS, [
                'header_X-Username' => 'username',
                'header_X-Key' => 'password',
                'method' => 'POST',
            ], probe: function (array $request) use ($number) {
                $this->assertEquals($number, $request['data']['to'] ?? null);
            });
            $this->assertNotEmpty($sms);

            return \explode(' ', $sms['data']['message'])[0];
        };

        /**
         * Test for FAILURE - a token sent before the server changes the number is no longer accepted
         */
        $userId = Id::unique();
        $token = $createToken($userId, $numbers[0]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/phone', \array_merge($headers, [
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'number' => $numbers[1],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $headers, [
            'userId' => $userId,
            'secret' => $token,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE - a token sent before the user changes the number is no longer accepted
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $headers, [
            'userId' => $userId,
            'secret' => $createToken($userId, $numbers[1]),
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $session = $response['cookies']['a_session_' . $projectId];

        $token = $createToken($userId, $numbers[1]);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'factor' => 'phone',
        ]);
        $this->assertEquals(201, $challenge['headers']['status-code']);

        $sms = $this->getLastRequestForProject($projectId, Scope::REQUEST_TYPE_SMS, [
            'header_X-Username' => 'username',
            'header_X-Key' => 'password',
            'method' => 'POST',
        ], probe: function (array $request) use ($numbers, $token) {
            $this->assertEquals($numbers[1], $request['data']['to'] ?? null);
            $this->assertStringNotContainsString($token, (string) ($request['data']['message'] ?? ''));
        });
        $this->assertNotEmpty($sms);
        $otp = \explode(' ', $sms['data']['message'])[0];

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'phone' => $numbers[2],
            'password' => 'new-password',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $headers, [
            'userId' => $userId,
            'secret' => $token,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $otp,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);
    }

    public function testUpdateMFAChallengeAfterEmailUpdate(): void
    {
        $projectId = $this->getProject()['$id'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $email = 'mfa_' . \uniqid() . '@localhost.test';
        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password1234',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $serverHeaders);
        $this->assertSame(201, $session['headers']['status-code']);
        $sessionHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
        ];

        $createChallenge = function () use (&$email, $userId, $serverHeaders, $sessionHeaders): array {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $serverHeaders, [
                'emailVerification' => true,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', \array_merge($sessionHeaders, [
                'origin' => 'http://localhost',
            ]), [
                'factor' => 'email',
            ]);
            $this->assertSame(201, $challenge['headers']['status-code']);

            $mail = $this->getLastEmailByAddress($email, function (array $mail): void {
                $this->assertStringStartsWith('Verification Code for ', (string) $mail['subject']);
            });
            $code = $this->extractEmailCode((string) $mail['text']);
            $this->assertNotEmpty($code);
            $this->assertSame('"' . $code . '"; origin="http://localhost"', $mail['headers']['otp-token'] ?? '');

            return [$challenge['body']['$id'], $code];
        };

        /**
         * Test for FAILURE - a challenge mailed before the server changes the email is no longer accepted
         */
        [$challengeId, $code] = $createChallenge();

        $email = 'mfa_' . \uniqid() . '@localhost.test';
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/email', $serverHeaders, [
            'email' => $email,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $sessionHeaders, [
            'challengeId' => $challengeId,
            'otp' => $code,
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - a challenge mailed before the user changes the email is no longer accepted
         */
        [$challengeId, $code] = $createChallenge();

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $sessionHeaders, [
            'email' => 'mfa_' . \uniqid() . '@localhost.test',
            'password' => 'password1234',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $sessionHeaders, [
            'challengeId' => $challengeId,
            'otp' => $code,
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testConvertPhoneToPassword(): void
    {
        $data = $this->setupPhoneSession();
        $session = $data['session'];
        $email = uniqid() . 'new@localhost.test';
        $password = 'new-password';

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
    }

    public function testUpdatePhone(): void
    {
        $data = $this->setupPhoneConvertedToPassword();
        $newPhone = '+456' . substr(str_replace('.', '', (string) microtime(true)) . getmypid() . random_int(100, 999), -8);
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'phone' => $newPhone,
            'password' => 'new-password'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['phone'], $newPhone);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), []);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdatePhoneUnchanged(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid() . 'phone-unchanged@localhost.test';
        $phone = '+1' . rand(5000000000, 5999999999);
        $password = 'password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        // A user created with a phone holds its sms target
        $user = $this->client->call(Client::METHOD_POST, '/users', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'userId' => ID::unique(),
            'email' => $email,
            'phone' => $phone,
            'password' => $password,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $cookie = $session['cookies']['a_session_' . $projectId];

        /**
         * Test for SUCCESS
         */
        // The account's own number is not taken
        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookie,
        ]), [
            'phone' => $phone,
            'password' => $password,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($phone, $response['body']['phone']);
    }

    public function testCreateSession(): void
    {
        $data = $this->setupPhoneUpdated();

        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['id'] . '/tokens', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'expire' => 60
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $userId = $response['body']['userId'];
        $secret = $response['body']['secret'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $userId,
            'secret' => $secret
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($data['id'], $response['body']['userId']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['expire']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEquals('browser', $response['body']['clientType']);
        $this->assertEquals('CH', $response['body']['clientCode']);
        $this->assertEquals('Chrome', $response['body']['clientName']);

        // Forwarded User Agent with API Key
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['id'] . '/tokens', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'expire' => 60
        ]);

        $userId = $response['body']['userId'];
        $secret = $response['body']['secret'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
            'x-forwarded-user-agent' => 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/114.0.0.0 Mobile Safari/537.36'
        ], [
            'tokenId' => $userId,
            'secret' => $secret
        ]);

        $this->assertEquals('browser', $response['body']['clientType']);
        $this->assertEquals('CM', actual: $response['body']['clientCode']);
        $this->assertEquals('Chrome Mobile', $response['body']['clientName']);

        // Forwarded User Agent without API Key
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['id'] . '/tokens', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'expire' => 60
        ]);

        $userId = $response['body']['userId'];
        $secret = $response['body']['secret'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-user-agent' => 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/114.0.0.0 Mobile Safari/537.36'
        ], [
            'tokenId' => $userId,
            'secret' => $secret
        ]);

        $this->assertEquals('browser', $response['body']['clientType']);
        $this->assertEquals('CH', $response['body']['clientCode']);
        $this->assertEquals('Chrome', $response['body']['clientName']);

        // Forwarded IP with API Key
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['id'] . '/tokens', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'expire' => 60
        ]);

        $userId = $response['body']['userId'];
        $secret = $response['body']['secret'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
            'x-forwarded-ip' => '191.0.113.195'
        ], [
            'tokenId' => $userId,
            'secret' => $secret
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('191.0.113.195', $response['body']['ip']);

        // Forwarded IP without API Key
        $response = $this->client->call(Client::METHOD_POST, '/users/' . $data['id'] . '/tokens', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'expire' => 60
        ]);

        $userId = $response['body']['userId'];
        $secret = $response['body']['secret'];

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-forwarded-ip' => '191.0.113.195'
        ], [
            'tokenId' => $userId,
            'secret' => $secret
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotFalse(\filter_var($response['body']['ip'], FILTER_VALIDATE_IP));
        $this->assertNotEquals('191.0.113.195', $response['body']['ip']);

        /**
         * Test for FAILURE
         */
        // Invalid userId
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => Id::custom('ewewe'),
            'secret' => $secret,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        // Invalid secret
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'tokenId' => $userId,
            'secret' => '123456',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testPhoneVerification(): void
    {
        $data = $this->setupPhoneUpdated();
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['$createdAt']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        $tokenCreatedAt = $response['body']['$createdAt'];

        $phone = $data['phone'] ?? '';
        $smsQuery = [
            'header_X-Username' => 'username',
            'header_X-Key' => 'password',
            'method' => 'POST',
        ];

        $smsRequest = $this->getLastRequestForProject(
            $this->getProject()['$id'],
            Scope::REQUEST_TYPE_SMS,
            $smsQuery,
            probe: function (array $request) use ($tokenCreatedAt, $phone) {
                $this->assertArrayHasKey('data', $request);
                $this->assertArrayHasKey('time', $request);
                $this->assertArrayHasKey('message', $request['data'], "Last request missing message: " . \json_encode($request));
                if (!empty($phone)) {
                    $this->assertEquals($phone, $request['data']['to'] ?? null);
                }

                // Ensure we are not using token from last sms login
                $tokenRecievedAt = $request['time'];
                $this->assertGreaterThan($tokenCreatedAt, $tokenRecievedAt);
            }
        );

        /**
         * Test for FAILURE
         */

        // disable phone sessions
        $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.1',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ]), [
            'status' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(false, $response['body']['authPhone']);

        $response = $this->client->call(Client::METHOD_POST, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(501, $response['headers']['status-code']);
        $this->assertEquals("Phone authentication is disabled for this project", $response['body']['message']);

        // Re-enable phone auth so other parallel tests are not affected
        $this->ensurePhoneAuthEnabled();
    }

    public function testUpdatePhoneVerification(): void
    {
        $data = $this->setupPhoneVerification();
        $id = $data['id'];
        $session = $data['session'];
        $secret = $data['token'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => $id,
            'secret' => $secret,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => Id::custom('ewewe'),
            'secret' => $secret,
        ]);

        // An unknown user answers like a wrong secret, so the route doesn't reveal which accounts exist
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/verification/phone', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'userId' => $id,
            'secret' => '999999',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreateMagicUrlEscapesRedirect(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = 'magic-escape-' . uniqid() . '@appwrite.io';
        $url = 'http://localhost/magic"<b>path</b>#frag"<i>end';

        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $userId,
            'email' => $email,
            'url' => $url,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        $html = (string) $this->getLastEmailByAddress($email)['html'];

        /**
         * Test for SUCCESS
         */
        $this->assertStringNotContainsString('"<b>', $html);
        $this->assertStringNotContainsString('"<i>', $html);
        $this->assertStringContainsString('http://localhost/magic&quot;&lt;b&gt;path&lt;/b&gt;?userId=' . $userId . '&amp;tokenId=', $html);
        $this->assertStringContainsString('#frag&quot;&lt;i&gt;end', $html);

        $hrefStart = strpos($html, 'href="http://localhost/magic');
        $this->assertNotFalse($hrefStart);
        $hrefStart += \strlen('href="');
        $hrefEnd = strpos($html, '"', $hrefStart);
        $this->assertNotFalse($hrefEnd);

        $link = html_entity_decode(substr($html, $hrefStart, $hrefEnd - $hrefStart), ENT_QUOTES | ENT_HTML5, 'UTF-8');
        $this->assertStringStartsWith('http://localhost/magic"<b>path</b>?userId=' . $userId . '&tokenId=', $link);
        $this->assertStringEndsWith('#frag"<i>end', $link);

        parse_str((string) parse_url($link, PHP_URL_QUERY), $query);
        $this->assertSame($userId, $query['userId']);

        $session = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $query['userId'],
            'secret' => $query['secret'],
        ]);

        $this->assertSame(201, $session['headers']['status-code']);
        $this->assertSame($userId, $session['body']['userId']);
    }

    public function testCreateMagicUrl(): void
    {
        // Use uniqid for uniqueness in parallel test execution
        $email = 'magic-' . uniqid() . '-' . \time() . '@appwrite.io';

        /**
         * Test for SUCCESS
         */
        $userId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $userId,
            'email' => $email,
            // 'url' => 'http://localhost/magiclogin',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertEquals($this->getProject()['name'] . ' Login', $lastEmail['subject']);
        $this->assertStringContainsStringIgnoringCase('Sign in to '. $this->getProject()['name'] . ' with your secure link. Expires in 1 hour.', $lastEmail['text']);
        $this->assertStringNotContainsStringIgnoringCase('security phrase', $lastEmail['text']);

        $token = substr($lastEmail['text'], strpos($lastEmail['text'], '&secret=', 0) + 8, 64);

        $expireTime = strpos($lastEmail['text'], 'expire=' . urlencode($response['body']['expire']), 0);

        $this->assertNotFalse($expireTime);

        $secretTest = strpos($lastEmail['text'], 'secret=' . $response['body']['secret'], 0);

        $this->assertNotFalse($secretTest);

        $userIDTest = strpos($lastEmail['text'], 'userId=' . $response['body']['userId'], 0);

        $this->assertNotFalse($userIDTest);

        // The address now has an account: the response echoes the caller's userId, and only the emailed link carries the account's
        $handle = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $handle,
            'email' => $email,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($handle, $response['body']['userId']);
        $this->assertNotSame($userId, $response['body']['userId']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) use ($token) {
            $this->assertStringNotContainsString($token, (string) $email['text']);
        });
        $this->assertStringContainsString('userId=' . $userId, (string) $lastEmail['text']);
        $this->assertStringNotContainsString('userId=' . $handle, (string) $lastEmail['text']);
        $this->assertStringContainsString('tokenId=' . $response['body']['$id'], (string) $lastEmail['text']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'url' => 'localhost/magiclogin',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'url' => 'http://remotehost/magiclogin',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
        ]);

        // userId is optional over REST: it only names a new account
        $this->assertEquals(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'phrase' => true
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['phrase']);

        $phrase = $response['body']['phrase'];
        $lastEmail = $this->getLastEmailByAddress($email, function ($email) use ($phrase) {
            $this->assertStringContainsStringIgnoringCase($phrase, $email['text']);
        });
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertStringContainsStringIgnoringCase($phrase, $lastEmail['text']);
    }

    public function testCreateMagicUrlLoopback(): void
    {
        /**
         * Test for SUCCESS
         *
         * Loopback redirect URLs are allowed without a registered platform.
         */
        $hosts = [
            'localhost',
            'localhost:3000',
            '127.0.0.1',
            '127.0.0.1:5173',
            '[::1]',
            '[::1]:3000',
        ];

        $email = 'magic-loopback-' . uniqid() . '-' . \time() . '@appwrite.io';

        foreach ($hosts as $host) {
            $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'userId' => Id::unique(),
                'email' => $email,
                'url' => 'http://' . $host . '/magiclogin',
            ]);

            $this->assertEquals(201, $response['headers']['status-code'], 'Host ' . $host . ' was not allowed');
        }

        /**
         * The emailed link must keep pointing at the loopback host.
         */
        $email = 'magic-loopback-' . uniqid() . '-' . \time() . '@appwrite.io';

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'url' => 'http://127.0.0.1:5173/magiclogin',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertStringContainsString('http://127.0.0.1:5173/magiclogin?', (string) $lastEmail['text']);

        /**
         * Test for FAILURE
         *
         * Hostnames that only look like loopback must not be allowed.
         */
        $hosts = [
            '127.0.0.1.example.com',
            'localhost.example.com',
            '128.0.0.1',
            '[2001:db8::1]',
            // Only the exact loopback spellings are hardcoded
            '127.0.0.2',
            '[0:0:0:0:0:0:0:1]',
        ];

        foreach ($hosts as $host) {
            $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]), [
                'userId' => Id::unique(),
                'email' => 'magic-loopback-' . uniqid() . '-' . \time() . '@appwrite.io',
                'url' => 'http://' . $host . '/magiclogin',
            ]);

            $this->assertEquals(400, $response['headers']['status-code'], 'Host ' . $host . ' was unexpectedly allowed');
        }
    }

    public function testCreateSessionWithMagicUrl(): void
    {
        $projectId = $this->getProject()['$id'];

        // Get a fresh magic URL token - the cached one may have been consumed by setupMagicUrlSession
        $email = \uniqid() . 'magicurl@localhost.test';

        $id = Id::unique();
        $tokenResponse = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $id,
            'email' => $email,
        ]);

        $this->assertEquals(201, $tokenResponse['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $token = substr($lastEmail['text'], strpos($lastEmail['text'], '&secret=', 0) + 8, 64);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $id,
            'secret' => $token,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEmpty($response['body']['secret']);

        $sessionId = $response['body']['$id'];
        $session = $response['cookies']['a_session_' . $this->getProject()['$id']];

        $response = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);
        $this->assertTrue($response['body']['emailVerification']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::custom('ewewe'),
            'secret' => $token,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/sessions/magic-url', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => $id,
            'secret' => 'sdasdasdasd',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testUpdateAccountPasswordWithMagicUrl(): void
    {
        $data = $this->setupMagicUrlSession();
        $email = $data['email'];
        $session = $data['session'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password'
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['registration']));
        $this->assertEquals($response['body']['email'], $email);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => 'new-password',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['secret']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]));

        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), []);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Existing user tries to update password by passing wrong old password -> SHOULD FAIL
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password',
            'oldPassword' => 'wrong-password',
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Existing user tries to update password without passing old password -> SHOULD FAIL
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'password' => 'new-password'
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
    }

    public function testCreatePushTarget(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/targets/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id']
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'identifier' => 'test-identifier',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('test-identifier', $response['body']['identifier']);
    }

    public function testUpdatePushTarget(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/targets/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'identifier' => 'test-identifier-2',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('test-identifier-2', $response['body']['identifier']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/targets/'. $response['body']['$id'] .'/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'identifier' => 'test-identifier-updated',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('test-identifier-updated', $response['body']['identifier']);
        $this->assertEquals(false, $response['body']['expired']);

        $targetId = $response['body']['$id'];

        $other = $this->client->call(Client::METHOD_POST, '/users/' . $this->getUser()['$id'] . '/targets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'targetId' => Id::unique(),
            'providerType' => 'push',
            'identifier' => 'test-identifier-taken',
        ]);

        $this->assertEquals(201, $other['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/targets/' . $targetId . '/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'identifier' => 'test-identifier-taken',
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_target_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/account', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $identifiers = \array_column(\array_filter($response['body']['targets'], fn ($target) => $target['$id'] === $targetId), 'identifier');
        $this->assertSame(['test-identifier-updated'], $identifiers);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/targets/' . $targetId . '/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/account/targets/' . $targetId . '/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('user_target_not_found', $response['body']['type']);
    }

    public function testCreatePushTargetReplacesRotatedToken(): void
    {
        // A rotated token must replace the session's target rather than stack a second live
        // token onto the same device.
        $response = $this->client->call(Client::METHOD_POST, '/account/targets/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'identifier' => 'test-identifier-before-rotation',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $targetId = $response['body']['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/targets/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'identifier' => 'test-identifier-after-rotation',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($targetId, $response['body']['$id']);
        $this->assertEquals(false, $response['body']['expired']);

        $response = $this->client->call(Client::METHOD_GET, '/account', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);

        $identifiers = \array_column($response['body']['targets'], 'identifier');
        $this->assertContains('test-identifier-after-rotation', $identifiers);
        $this->assertNotContains('test-identifier-before-rotation', $identifiers);

        // Re-registering an unchanged token resolves to the same target instead of colliding with it
        // on the unique identifier index.
        $response = $this->client->call(Client::METHOD_POST, '/account/targets/push', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'targetId' => Id::unique(),
            'identifier' => 'test-identifier-after-rotation',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($targetId, $response['body']['$id']);
    }

    /**
     * Apple's SDK registers its APNs token with the app's bundle ID and APNs environment instead of a
     * provider ID. The target lands on the oldest enabled APNs provider for that app and environment,
     * next to an Appwrite push provider that would otherwise compete as the default.
     */
    public function testCreatePushTargetRoutesApnsByBundleAndEnvironment(): void
    {
        $session = $this->createDeviceSession();
        $bundleId = 'io.appwrite.e2e.' . Id::unique();
        $this->createAppwritePushProvider();
        $this->createApnsProvider($bundleId, sandbox: true, enabled: false);
        $sandbox = $this->createApnsProvider($bundleId, sandbox: true);
        $this->createApnsProvider($bundleId, sandbox: true);
        $production = $this->createApnsProvider($bundleId, sandbox: false);

        /**
         * Test for SUCCESS
         */
        $target = $this->createPushTarget($session, ['bundleId' => $bundleId, 'environment' => 'sandbox']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($sandbox, $target['body']['providerId'], 'expected the oldest enabled sandbox provider');

        $target = $this->createPushTarget($session, ['bundleId' => $bundleId, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($production, $target['body']['providerId']);

        // An explicit provider ID wins over the bundle and environment.
        $target = $this->createPushTarget($session, ['providerId' => $production, 'bundleId' => $bundleId, 'environment' => 'sandbox']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($production, $target['body']['providerId']);

        // No APNs provider for the bundle keeps the target on the default provider, as before.
        $target = $this->createPushTarget($session, ['bundleId' => 'io.appwrite.e2e.unknown.' . Id::unique(), 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertEmpty($target['body']['providerId']);

        /**
         * Test for FAILURE
         */
        $target = $this->createPushTarget($session, ['bundleId' => $bundleId, 'environment' => 'development']);
        $this->assertEquals(400, $target['headers']['status-code']);
    }

    /**
     * The SDK re-registers through PUT on a 409, so PUT moves an APNs target when the same install
     * switches build (a debug build moving to TestFlight), and leaves a non-APNs provider alone.
     */
    public function testUpdatePushTargetReroutesApnsEnvironment(): void
    {
        $session = $this->createDeviceSession();
        $bundleId = 'io.appwrite.e2e.' . Id::unique();
        $sandbox = $this->createApnsProvider($bundleId, sandbox: true);
        $production = $this->createApnsProvider($bundleId, sandbox: false);

        $target = $this->createPushTarget($session, ['bundleId' => $bundleId, 'environment' => 'sandbox']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($sandbox, $target['body']['providerId']);
        $targetId = $target['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $target = $this->updatePushTarget($session, $targetId, ['bundleId' => $bundleId, 'environment' => 'production']);
        $this->assertEquals(200, $target['headers']['status-code']);
        $this->assertSame($production, $target['body']['providerId']);

        // No match leaves the current provider in place rather than clearing it.
        $target = $this->updatePushTarget($session, $targetId, ['bundleId' => 'io.appwrite.e2e.unknown.' . Id::unique(), 'environment' => 'sandbox']);
        $this->assertEquals(200, $target['headers']['status-code']);
        $this->assertSame($production, $target['body']['providerId']);

        // A target on a provider other than APNs is never moved.
        $appwrite = $this->createAppwritePushProvider();
        $target = $this->createPushTarget($session, ['providerId' => $appwrite]);
        $this->assertEquals(201, $target['headers']['status-code']);

        $target = $this->updatePushTarget($session, $target['body']['$id'], ['bundleId' => $bundleId, 'environment' => 'sandbox']);
        $this->assertEquals(200, $target['headers']['status-code']);
        $this->assertSame($appwrite, $target['body']['providerId']);

        /**
         * Test for FAILURE
         */
        $target = $this->updatePushTarget($session, $targetId, ['bundleId' => $bundleId, 'environment' => 'development']);
        $this->assertEquals(400, $target['headers']['status-code']);
    }

    /**
     * Routing follows a bundle ID changed through the APNs provider update endpoint, which used to store
     * it under the wrong credentials key, leaving delivery and routing on the old one.
     */
    public function testCreatePushTargetRoutesApnsByUpdatedBundleId(): void
    {
        $session = $this->createDeviceSession();
        $before = 'io.appwrite.e2e.' . Id::unique();
        $after = 'io.appwrite.e2e.' . Id::unique();
        $providerId = $this->createApnsProvider($before, sandbox: false);

        $update = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/apns/' . $providerId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bundleId' => $after,
            'enabled' => true,
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $target = $this->createPushTarget($session, ['bundleId' => $after, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($providerId, $target['body']['providerId']);

        /**
         * Test for FAILURE
         */
        $target = $this->createPushTarget($session, ['bundleId' => $before, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertEmpty($target['body']['providerId'], 'the replaced bundle ID still routes to the provider');
    }

    /**
     * APNs provider updates before #14589 stored a changed bundle ID under `credentials.bundle`, leaving
     * `bundleId` on the one from creation. The API can no longer write that, so the row is seeded directly.
     * Routing, the API and the next provider save all treat the legacy value as the current bundle ID.
     */
    public function testPushTargetRoutesApnsByLegacyBundleKey(): void
    {
        $session = $this->createDeviceSession();
        $before = 'io.appwrite.e2e.' . Id::unique();
        $after = 'io.appwrite.e2e.' . Id::unique();
        $providerId = $this->createApnsProvider($before, sandbox: false);

        $credentials = $this->providerCredentials($providerId);
        $credentials['bundle'] = $after;
        $this->providerCredentials($providerId, $credentials);

        /**
         * Test for SUCCESS
         */
        // Create routes by the legacy value.
        $target = $this->createPushTarget($session, ['bundleId' => $after, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($providerId, $target['body']['providerId']);

        // Update re-routes a providerless target by it too.
        $other = $this->createDeviceSession();
        $legacy = $this->createPushTarget($other, []);
        $this->assertEquals(201, $legacy['headers']['status-code']);
        $this->assertEmpty($legacy['body']['providerId']);

        $updated = $this->updatePushTarget($other, $legacy['body']['$id'], ['bundleId' => $after, 'environment' => 'production']);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertSame($providerId, $updated['body']['providerId']);

        // The API shows the legacy value as bundleId and hides the stray key.
        $provider = $this->client->call(Client::METHOD_GET, '/messaging/providers/' . $providerId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $provider['headers']['status-code']);
        $this->assertSame($after, $provider['body']['credentials']['bundleId']);
        $this->assertArrayNotHasKey('bundle', $provider['body']['credentials']);

        // Any provider save repairs the row: the legacy value moves into bundleId and the stray key goes.
        $save = $this->client->call(Client::METHOD_PATCH, '/messaging/providers/apns/' . $providerId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => 'apns-renamed',
        ]);
        $this->assertEquals(200, $save['headers']['status-code']);

        $credentials = $this->providerCredentials($providerId);
        $this->assertSame($after, $credentials['bundleId']);
        $this->assertArrayNotHasKey('bundle', $credentials);

        /**
         * Test for FAILURE
         */
        // The bundle ID from creation no longer routes to the provider.
        $target = $this->createPushTarget($this->createDeviceSession(), ['bundleId' => $before, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertEmpty($target['body']['providerId']);
    }

    /**
     * An install that registered before routing holds a providerless target. Its next registration,
     * now routed, adopts that target instead of leaving it live on the default provider beside a new one.
     */
    public function testCreatePushTargetAdoptsLegacyProviderlessTarget(): void
    {
        $bundleId = 'io.appwrite.e2e.' . Id::unique();
        $production = $this->createApnsProvider($bundleId, sandbox: false);

        /**
         * Test for SUCCESS
         */
        // A rotated token with a fresh target ID moves the legacy target onto the APNs provider.
        $session = $this->createDeviceSession();
        $legacy = $this->createPushTarget($session, []);
        $this->assertEquals(201, $legacy['headers']['status-code']);
        $this->assertEmpty($legacy['body']['providerId']);

        $target = $this->createPushTarget($session, ['bundleId' => $bundleId, 'environment' => 'production']);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($legacy['body']['$id'], $target['body']['$id']);
        $this->assertSame($production, $target['body']['providerId']);

        $live = \array_filter($this->getSessionTargets($session), fn (array $target) => !$target['expired']);
        $this->assertCount(1, $live, 'the legacy target stayed live beside the routed one');

        // An unchanged token with a fresh target ID resolves to the legacy target instead of a 409.
        $session = $this->createDeviceSession();
        $legacy = $this->createPushTarget($session, []);
        $this->assertEquals(201, $legacy['headers']['status-code']);

        $target = $this->createPushTarget($session, [
            'identifier' => $legacy['body']['identifier'],
            'bundleId' => $bundleId,
            'environment' => 'production',
        ]);
        $this->assertEquals(201, $target['headers']['status-code']);
        $this->assertSame($legacy['body']['$id'], $target['body']['$id']);
        $this->assertSame($production, $target['body']['providerId']);
    }

    /**
     * An APNs provider with placeholder credentials. Creating and routing targets never contacts Apple.
     *
     * @return string the provider id
     */
    private function createApnsProvider(string $bundleId, bool $sandbox, bool $enabled = true): string
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/apns', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'apns-' . ($sandbox ? 'sandbox' : 'production'),
            'authKey' => 'placeholder-auth-key',
            'authKeyId' => 'placeholder-auth-key-id',
            'teamId' => 'placeholder-team-id',
            'bundleId' => $bundleId,
            'sandbox' => $sandbox,
            'enabled' => $enabled,
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);
        $this->assertSame($enabled, $provider['body']['enabled']);

        return $provider['body']['$id'];
    }

    /** @return string the provider id */
    private function createAppwritePushProvider(): string
    {
        $provider = $this->client->call(Client::METHOD_POST, '/messaging/providers/appwrite', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'providerId' => Id::unique(),
            'name' => 'appwrite-push',
        ]);
        $this->assertEquals(201, $provider['headers']['status-code']);

        return $provider['body']['$id'];
    }

    /**
     * Read a provider's stored credentials, or replace them when $credentials is given, straight from
     * the project database (decrypted on read, encrypted on write).
     *
     * @param  array<string, mixed>|null  $credentials
     * @return array<string, mixed>
     */
    private function providerCredentials(string $providerId, ?array $credentials = null): array
    {
        $stored = [];
        $access = function () use ($providerId, $credentials, &$stored): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(function () use ($factory, $providerId, $credentials, &$stored): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $provider = $credentials === null
                    ? $dbForProject->getDocument('providers', $providerId)
                    : $dbForProject->updateDocument('providers', $providerId, new Document(['credentials' => $credentials]));
                $stored = $provider->getAttribute('credentials', []);
            });
        };

        if (Coroutine::getCid() >= 0) {
            $access();
        } else {
            run($access);
        }

        return $stored;
    }

    /**
     * A new user with one session, standing in for one device install, so routing tests don't adopt the
     * shared session's targets.
     *
     * @return array<string, string> client headers for that session
     */
    private function createDeviceSession(): array
    {
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $userId = Id::unique();

        $user = $this->client->call(Client::METHOD_POST, '/users', $server, [
            'userId' => $userId,
            'email' => 'apns-' . $userId . '@appwrite.io',
            'password' => 'password',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $server);
        $this->assertEquals(201, $session['headers']['status-code']);

        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-session' => $session['body']['secret'],
        ];
    }

    /**
     * @param  array<string, string>  $session headers from createDeviceSession()
     * @return array<int, array<string, mixed>>
     */
    private function getSessionTargets(array $session): array
    {
        $account = $this->client->call(Client::METHOD_GET, '/account', $session);
        $this->assertEquals(200, $account['headers']['status-code']);

        return \array_values(\array_filter($account['body']['targets'], fn (array $target) => $target['providerType'] === 'push'));
    }

    /**
     * Register a push target for the session user with a fresh token, as the Apple SDK does.
     *
     * @param  array<string, string>  $session headers from createDeviceSession()
     * @param  array<string, mixed>  $params
     * @return array<string, mixed>
     */
    private function createPushTarget(array $session, array $params): array
    {
        return $this->client->call(Client::METHOD_POST, '/account/targets/push', $session, \array_merge([
            'targetId' => Id::unique(),
            'identifier' => 'apns-token-' . Id::unique(),
        ], $params));
    }

    /**
     * @param  array<string, string>  $session headers from createDeviceSession()
     * @param  array<string, mixed>  $params
     * @return array<string, mixed>
     */
    private function updatePushTarget(array $session, string $targetId, array $params): array
    {
        return $this->client->call(Client::METHOD_PUT, '/account/targets/' . $targetId . '/push', $session, \array_merge([
            'identifier' => 'apns-token-' . Id::unique(),
        ], $params));
    }

    public function testMFARecoveryCodeChallenge(): void
    {
        // Generate recovery codes using existing authenticated session
        $response = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), []);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['recoveryCodes']);
        $recoveryCodes = $response['body']['recoveryCodes'];
        $this->assertGreaterThan(0, count($recoveryCodes));

        // Create recovery code challenge
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'factor' => 'recoveryCode'
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);
        $challengeId = $challenge['body']['$id'];

        // Test SUCCESS: Verify with valid recovery code (this tests the bug fix)
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'challengeId' => $challengeId,
            'otp' => $recoveryCodes[0]
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);
        $this->assertArrayHasKey('factors', $verification['body']);
        $this->assertContains('recoveryCode', $verification['body']['factors']);

        // Test that the code was consumed (can't use again)
        $challenge2 = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'factor' => 'recoveryCode'
        ]);

        $this->assertEquals(201, $challenge2['headers']['status-code']);

        $verification2 = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'challengeId' => $challenge2['body']['$id'],
            'otp' => $recoveryCodes[0] // Same code should fail
        ]);

        $this->assertEquals(401, $verification2['headers']['status-code']);

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $challengeIds = array_map(function () use ($headers): string {
            $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', $headers, [
                'factor' => 'recoveryCode'
            ]);
            $this->assertEquals(201, $challenge['headers']['status-code']);

            return $challenge['body']['$id'];
        }, range(1, 4));

        $responses = $this->client->callConcurrently(array_map(fn (string $challengeId): array => [
            Client::METHOD_PUT,
            '/account/mfa/challenge',
            $headers,
            [
                'challengeId' => $challengeId,
                'otp' => $recoveryCodes[1],
            ],
        ], $challengeIds));

        $statuses = array_map(fn (array $response): int => $response['headers']['status-code'], $responses);
        $counts = array_count_values($statuses);

        $this->assertSame(1, $counts[200] ?? 0, 'Exactly one concurrent confirmation may consume the recovery code: ' . json_encode($statuses));
        $this->assertSame(3, $counts[401] ?? 0, 'Every other concurrent confirmation must be rejected: ' . json_encode($statuses));

        // The factor whitelist is case-insensitive, so other spellings must confirm too
        foreach (['recoverycode', 'RECOVERYCODE'] as $index => $factor) {
            $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', $headers, [
                'factor' => $factor,
            ]);
            $this->assertEquals(201, $challenge['headers']['status-code']);

            $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', $headers, [
                'challengeId' => $challenge['body']['$id'],
                'otp' => $recoveryCodes[$index + 2],
            ]);
            $this->assertEquals(200, $verification['headers']['status-code']);
        }

        // Test FAILURE: Invalid recovery code
        $challenge3 = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'factor' => 'recoveryCode'
        ]);

        $this->assertEquals(201, $challenge3['headers']['status-code']);

        $verification3 = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'challengeId' => $challenge3['body']['$id'],
            'otp' => 'invalid-code-123'
        ]);

        $this->assertEquals(401, $verification3['headers']['status-code']);
    }

    public function testMFACustomChallenge(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        // Enable the custom factor, which the MFA factors policy disables by default
        $policy = $this->client->call(Client::METHOD_PATCH, '/project/policies/mfa-factors', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'custom' => true,
        ]);

        $this->assertEquals(200, $policy['headers']['status-code']);

        // Custom factor becomes visible when the policy enables it
        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertTrue($factors['body']['custom']);

        // Create custom factor challenge using existing authenticated session
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'factor' => 'custom'
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);
        // The challenge code must never be exposed on the client-facing create response
        $this->assertArrayNotHasKey('code', $challenge['body']);
        $challengeId = $challenge['body']['$id'];
        $userId = $challenge['body']['userId'];

        // Test FAILURE: a client session (no API key) must not be able to read the code
        $clientCodeResponse = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/' . $challengeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));

        $this->assertEquals(401, $clientCodeResponse['headers']['status-code']);

        // Server SDK reads the raw code via the server-only endpoint
        $codeResponse = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/mfa/challenges/' . $challengeId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);

        $this->assertEquals(200, $codeResponse['headers']['status-code']);
        $this->assertNotEmpty($codeResponse['body']['code']);
        $code = $codeResponse['body']['code'];

        // Test FAILURE: verifying with a random/incorrect otp before the real one is used
        $wrongFirst = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'challengeId' => $challengeId,
            'otp' => 'random-incorrect-code'
        ]);

        $this->assertEquals(401, $wrongFirst['headers']['status-code']);

        // Test SUCCESS: Verify with the correct code
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'challengeId' => $challengeId,
            'otp' => $code
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);
        $this->assertArrayHasKey('factors', $verification['body']);
        $this->assertContains('custom', $verification['body']['factors']);
        // The session response must never leak the MFA secret back to a non-privileged/non-key caller
        $this->assertArrayHasKey('secret', $verification['body']);
        $this->assertEmpty($verification['body']['secret']);

        // Test that the challenge was consumed (can't verify the same one twice)
        $reuse = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'challengeId' => $challengeId,
            'otp' => $code
        ]);

        $this->assertEquals(401, $reuse['headers']['status-code']);

        // Test FAILURE: Invalid otp
        $challenge2 = $this->client->call(Client::METHOD_POST, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'factor' => 'custom'
        ]);

        $this->assertEquals(201, $challenge2['headers']['status-code']);

        $verification2 = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'challengeId' => $challenge2['body']['$id'],
            'otp' => 'wrong-secret-123'
        ]);

        $this->assertEquals(401, $verification2['headers']['status-code']);

        // Test FAILURE: Nonexistent challengeId
        $verification3 = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenge', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'challengeId' => 'nonexistent-challenge-id',
            'otp' => '123456'
        ]);

        $this->assertEquals(401, $verification3['headers']['status-code']);
    }

    public function testRegenerateMFARecoveryCodesRequiresRecentChallenge(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);
        $this->assertNotEmpty($recoveryCodes['body']['recoveryCodes']);

        $regenerateWithoutChallenge = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(401, $regenerateWithoutChallenge['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $regenerateWithoutChallenge['body']['type']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'recoveryCode',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $challenge['body']['expire']));

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCodes['body']['recoveryCodes'][0],
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);
        $this->assertNotEmpty($challengeVerification['body']['mfaUpdatedAt']);

        $regeneratedCodes = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(200, $regeneratedCodes['headers']['status-code']);
        $this->assertNotEmpty($regeneratedCodes['body']['recoveryCodes']);
        $this->assertNotEquals($recoveryCodes['body']['recoveryCodes'], $regeneratedCodes['body']['recoveryCodes']);
    }

    public function testDeleteMFAAuthenticatorRequiresRecentChallenge(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(200, $authenticator['headers']['status-code']);
        $this->assertNotEmpty($authenticator['body']['secret']);

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);
        $this->assertNotEmpty($recoveryCodes['body']['recoveryCodes']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        // The server accepts only the current time step. Leave a five-second
        // margin for the enrollment request instead of sending an expiring code.
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $enrollmentOtp = $totp->now();

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $enrollmentOtp,
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        $deleteWithoutChallenge = $this->client->call(Client::METHOD_DELETE, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(401, $deleteWithoutChallenge['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $deleteWithoutChallenge['body']['type']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'recoveryCode',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCodes['body']['recoveryCodes'][0],
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);
        $this->assertArrayHasKey('mfaUpdatedAt', $challengeVerification['body']);
        $this->assertNotEmpty($challengeVerification['body']['mfaUpdatedAt']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(204, $delete['headers']['status-code']);
    }

    public function testDeleteLastMFAFactorIsRefusedWhileMFAIsOn(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);
        $this->assertEquals(200, $authenticator['headers']['status-code']);

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);
        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $totp->now(),
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'recoveryCode',
        ]);
        $this->assertEquals(201, $challenge['headers']['status-code']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCodes['body']['recoveryCodes'][0],
        ]);
        $this->assertEquals(200, $challengeVerification['headers']['status-code']);

        $enable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $enable['headers']['status-code']);
        $this->assertTrue($enable['body']['mfa']);
        $this->assertFalse($enable['body']['emailVerification']);

        // The authenticator is the only verified second factor: deleting it would leave MFA
        // reported as on with nothing to enforce
        $delete = $this->client->call(Client::METHOD_DELETE, '/account/mfa/authenticators/totp', $headers);
        $this->assertEquals(400, $delete['headers']['status-code']);
        $this->assertEquals('user_authenticator_last_factor', $delete['body']['type']);

        // An admin is held to the same rule through the Users API
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $data['id'] . '/mfa/authenticators/totp', $serverHeaders);
        $this->assertEquals(400, $delete['headers']['status-code']);
        $this->assertEquals('user_authenticator_last_factor', $delete['body']['type']);

        // Once MFA is disabled, the last factor can go
        $disable = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/mfa', $serverHeaders, [
            'mfa' => false,
        ]);
        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['mfa']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/users/' . $data['id'] . '/mfa/authenticators/totp', $serverHeaders);
        $this->assertEquals(204, $delete['headers']['status-code']);

        // Without an email, the phone number labels the authenticator
        $phone = '+1' . \random_int(2000000000, 9999999999);
        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'phone' => $phone,
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $user['body']['$id'] . '/tokens', $serverHeaders);
        $this->assertEquals(201, $token['headers']['status-code']);

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $headers, [
            'tokenId' => $user['body']['$id'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $headers['cookie'] = 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);
        $this->assertEquals(200, $authenticator['headers']['status-code']);
        $this->assertStringContainsString(\rawurlencode($phone), (string) $authenticator['body']['uri']);
    }

    public function testCreateMFARecoveryCodesRequiresRecentChallengeOnceMFAIsOn(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(200, $authenticator['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        // The server accepts only the current time step, so skip a code about to expire
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $enrollmentOtp = $totp->now();

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $enrollmentOtp,
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        $enable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => true,
        ]);

        $this->assertEquals(200, $enable['headers']['status-code']);

        // Test FAILURE: the session meets the factor count but never completed a challenge
        $withoutChallenge = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(401, $withoutChallenge['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $withoutChallenge['body']['type']);

        // Test SUCCESS: after a challenge
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'totp',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $this->getNextTOTP($totp, $enrollmentOtp),
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);
        $this->assertNotEmpty($recoveryCodes['body']['recoveryCodes']);
    }

    public function testUpdateMFADisableRequiresRecentChallenge(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(200, $authenticator['headers']['status-code']);

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);

        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);
        $this->assertNotEmpty($recoveryCodes['body']['recoveryCodes']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        // The server accepts only the current time step, so skip a code about to expire
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $totp->now(),
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        // Test SUCCESS: enabling MFA needs no challenge
        $enable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => true,
        ]);

        $this->assertEquals(200, $enable['headers']['status-code']);
        $this->assertTrue($enable['body']['mfa']);

        // Test FAILURE: disabling MFA without a recent challenge
        $disableWithoutChallenge = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => false,
        ]);

        $this->assertEquals(401, $disableWithoutChallenge['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $disableWithoutChallenge['body']['type']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertTrue($account['body']['mfa']);

        // Test SUCCESS: disabling MFA after a challenge
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'recoveryCode',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCodes['body']['recoveryCodes'][0],
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);
        $this->assertNotEmpty($challengeVerification['body']['mfaUpdatedAt']);

        $disable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => false,
        ]);

        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['mfa']);
    }

    public function testUpdateMFADisableWithoutSecondFactor(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $enable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => true,
        ]);

        $this->assertEquals(200, $enable['headers']['status-code']);
        $this->assertTrue($enable['body']['mfa']);

        // No verified second factor means MFA is not in force, and no challenge could be completed
        $disable = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => false,
        ]);

        $this->assertEquals(200, $disable['headers']['status-code']);
        $this->assertFalse($disable['body']['mfa']);
    }

    public function testMFAAuthenticatorLifecycle(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $headers);

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertFalse($factors['body']['totp']);

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(200, $authenticator['headers']['status-code']);
        $this->assertNotEmpty($authenticator['body']['secret']);
        $this->assertNotEmpty($authenticator['body']['uri']);

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $headers);

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertFalse($factors['body']['totp']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        $invalidOtp = $totp->now() === '000000' ? '111111' : '000000';

        $invalidVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $invalidOtp,
        ]);

        $this->assertEquals(401, $invalidVerification['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $invalidVerification['body']['type']);

        $enrollmentOtp = $totp->now();

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $enrollmentOtp,
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $headers);

        $this->assertEquals(200, $factors['headers']['status-code']);
        $this->assertTrue($factors['body']['totp']);

        $duplicateAuthenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(409, $duplicateAuthenticator['headers']['status-code']);
        $this->assertEquals('user_authenticator_already_verified', $duplicateAuthenticator['body']['type']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, [
            'factor' => 'totp',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);

        $invalidChallengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $invalidOtp,
        ]);

        $this->assertEquals(401, $invalidChallengeVerification['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $invalidChallengeVerification['body']['type']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $this->getNextTOTP($totp, $enrollmentOtp),
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);
        $this->assertContains('totp', $challengeVerification['body']['factors']);
        $this->assertNotEmpty($challengeVerification['body']['mfaUpdatedAt']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(204, $delete['headers']['status-code']);

        $deleteAgain = $this->client->call(Client::METHOD_DELETE, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(404, $deleteAgain['headers']['status-code']);
        $this->assertEquals('user_authenticator_not_found', $deleteAgain['body']['type']);
    }

    public function testMFAAuthenticatorCompletesEmailPasswordSession(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);

        $this->assertEquals(200, $authenticator['headers']['status-code']);
        $this->assertNotEmpty($authenticator['body']['secret']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        $enrollmentOtp = $totp->now();

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $enrollmentOtp,
        ]);

        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, [
            'mfa' => true,
        ]);

        $this->assertEquals(200, $mfa['headers']['status-code']);
        $this->assertTrue($mfa['body']['mfa']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $data['email'],
            'password' => $data['password'],
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertEquals(['password'], $session['body']['factors']);
        $this->assertNotEmpty($session['cookies']['a_session_' . $projectId]);

        $newSessionHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ];

        $account = $this->client->call(Client::METHOD_GET, '/account', $newSessionHeaders);

        $this->assertEquals(401, $account['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $account['body']['type']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $newSessionHeaders, [
            'factor' => 'totp',
        ]);

        $this->assertEquals(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);

        $challengeVerification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $newSessionHeaders, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $this->getNextTOTP($totp, $enrollmentOtp),
        ]);

        $this->assertEquals(200, $challengeVerification['headers']['status-code']);
        $this->assertContains('password', $challengeVerification['body']['factors']);
        $this->assertContains('totp', $challengeVerification['body']['factors']);
        $this->assertNotEmpty($challengeVerification['body']['mfaUpdatedAt']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $newSessionHeaders);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($data['id'], $account['body']['$id']);
    }

    public function testMFATOTPCodeIsSingleUse(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);
        $this->assertSame(200, $authenticator['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 10) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $enrollmentOtp = $totp->now();

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $enrollmentOtp,
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, ['mfa' => true]);
        $this->assertSame(200, $mfa['headers']['status-code']);

        $victim = $this->createSessionCookie($data['email'], $data['password'])['headers'];
        $attacker = $this->createSessionCookie($data['email'], $data['password'])['headers'];

        // The code spent on enrolment cannot also complete a sign-in
        $victimChallenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $victim, ['factor' => 'totp']);
        $this->assertSame(201, $victimChallenge['headers']['status-code']);

        $replay = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $victim, [
            'challengeId' => $victimChallenge['body']['$id'],
            'otp' => $enrollmentOtp,
        ]);
        $this->assertSame(401, $replay['headers']['status-code']);
        $this->assertSame('user_invalid_token', $replay['body']['type']);

        $otp = $this->getNextTOTP($totp, $enrollmentOtp);

        $first = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $victim, [
            'challengeId' => $victimChallenge['body']['$id'],
            'otp' => $otp,
        ]);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertContains('totp', $first['body']['factors']);

        // The same code, still inside its step, replayed on another session's fresh challenge
        $attackerChallenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $attacker, ['factor' => 'totp']);
        $this->assertSame(201, $attackerChallenge['headers']['status-code']);

        $replay = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $attacker, [
            'challengeId' => $attackerChallenge['body']['$id'],
            'otp' => $otp,
        ]);
        $this->assertSame(401, $replay['headers']['status-code']);
        $this->assertSame('user_invalid_token', $replay['body']['type']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $attacker);
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        // Only the code was refused: the challenge is still open and a fresh code completes it
        $fresh = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $attacker, [
            'challengeId' => $attackerChallenge['body']['$id'],
            'otp' => $this->getNextTOTP($totp, $otp),
        ]);
        $this->assertSame(200, $fresh['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $attacker);
        $this->assertSame(200, $account['headers']['status-code']);
    }

    public function testMFAUnverifiedAuthenticatorCannotBeChallenged(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        // A pending enrolment is not a factor the account has, so its codes cannot answer a challenge
        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);
        $this->assertSame(200, $authenticator['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 10) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $otp = $totp->now();

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, ['factor' => 'totp']);
        $this->assertSame(201, $challenge['headers']['status-code']);

        $refused = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $otp,
        ]);
        $this->assertSame(401, $refused['headers']['status-code']);
        $this->assertSame('user_invalid_token', $refused['body']['type']);

        // The refused code was valid: enrolment accepts that same code, after which the authenticator answers challenges
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $otp,
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, ['factor' => 'totp']);
        $this->assertSame(201, $challenge['headers']['status-code']);

        $completed = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $this->getNextTOTP($totp, $otp),
        ]);
        $this->assertSame(200, $completed['headers']['status-code']);
        $this->assertContains('totp', $completed['body']['factors']);
    }

    protected function createJWTHeaders(string $session): array
    {
        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/account/jwts', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-jwt' => $response['body']['jwt'],
        ];
    }

    protected function createSessionCookie(string $email, string $password): array
    {
        $projectId = $this->getProject()['$id'];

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
            'secret' => $response['cookies']['a_session_' . $projectId],
            'headers' => [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
            ],
        ];
    }

    public function testMFARecencyCheckUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $recoveryCodes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);
        $this->assertEquals(201, $recoveryCodes['headers']['status-code']);

        $cookieAttempt = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $headers);
        $this->assertEquals(401, $cookieAttempt['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $cookieAttempt['body']['type']);

        $jwtAttempt = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $this->createJWTHeaders($data['session']));
        $this->assertEquals(401, $jwtAttempt['headers']['status-code']);
        $this->assertEquals('user_challenge_required', $jwtAttempt['body']['type']);
    }

    public function testMFAFactorCountUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $sessionB = $this->createSessionCookie($data['email'], $data['password']);

        // Issued before MFA is enabled, since session B could not create a JWT afterwards
        $jwtHeaders = $this->createJWTHeaders($sessionB['secret']);

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $headers);
        $this->assertEquals(200, $authenticator['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $headers, [
            'otp' => $totp->now(),
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $headers, ['mfa' => true]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        $cookieAttempt = $this->client->call(Client::METHOD_GET, '/account', $sessionB['headers']);
        $this->assertEquals(401, $cookieAttempt['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $cookieAttempt['body']['type']);

        $this->assertJwtRefused($sessionB['headers'], 'user_more_factors_required');

        $jwtAttempt = $this->client->call(Client::METHOD_GET, '/account', $jwtHeaders);
        $this->assertEquals(401, $jwtAttempt['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $jwtAttempt['body']['type']);
    }

    public function testGetSessionCurrentUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/current', $this->createJWTHeaders($data['session']));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($data['sessionId'], $response['body']['$id']);
    }

    public function testUpdateSessionCurrentUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();

        $response = $this->client->call(Client::METHOD_PATCH, '/account/sessions/current', $this->createJWTHeaders($data['session']));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($data['sessionId'], $response['body']['$id']);
    }

    public function testDeleteSessionCurrentUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $projectId = $this->getProject()['$id'];

        $sessionB = $this->createSessionCookie($data['email'], $data['password']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', $this->createJWTHeaders($data['session']));
        $this->assertEquals(204, $delete['headers']['status-code']);

        $checkA = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ]);
        $this->assertEquals(401, $checkA['headers']['status-code']);

        $checkB = $this->client->call(Client::METHOD_GET, '/account', $sessionB['headers']);
        $this->assertEquals(200, $checkB['headers']['status-code']);
    }

    public function testListSessionsCurrentUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();

        $sessionB = $this->createSessionCookie($data['email'], $data['password']);

        $response = $this->client->call(Client::METHOD_GET, '/account/sessions', $this->createJWTHeaders($data['session']));
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);

        $current = [];
        foreach ($response['body']['sessions'] as $session) {
            $current[$session['$id']] = $session['current'];
        }

        $this->assertTrue($current[$data['sessionId']]);
        $this->assertFalse($current[$sessionB['id']]);
    }

    public function testUpdatePasswordInvalidatesOtherSessionsUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $this->updateProjectinvalidateSessionsProperty(true);

        $sessionB = $this->createSessionCookie($data['email'], $data['password']);
        $jwtHeaders = $this->createJWTHeaders($data['session']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $jwtHeaders, [
            'password' => 'new-password',
            'oldPassword' => $data['password'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        $checkB = $this->client->call(Client::METHOD_GET, '/account', $sessionB['headers']);
        $this->assertEquals(401, $checkB['headers']['status-code']);

        $checkJWT = $this->client->call(Client::METHOD_GET, '/account', $jwtHeaders);
        $this->assertEquals(200, $checkJWT['headers']['status-code']);
    }

    /**
     * Enables TOTP MFA on the account and leaves a challenge pending on a second session.
     *
     * @return array{totp: \OTPHP\TOTP, enrollmentOtp: string, current: array<string, string>, other: array<string, string>, otherId: string, challengeId: string}
     */
    protected function createPendingMFAChallenge(array $data): array
    {
        $projectId = $this->getProject()['$id'];
        $current = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $data['session'],
        ];

        $authenticator = $this->client->call(Client::METHOD_POST, '/account/mfa/authenticators/totp', $current);
        $this->assertEquals(200, $authenticator['headers']['status-code']);

        $totp = \OTPHP\TOTP::create($authenticator['body']['secret']);
        if ($totp->expiresIn() <= 5) {
            $this->getNextTOTP($totp, $totp->now());
        }
        $enrollmentOtp = $totp->now();
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/authenticators/totp', $current, [
            'otp' => $enrollmentOtp,
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/account/mfa', $current, ['mfa' => true]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        $other = $this->createSessionCookie($data['email'], $data['password']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $other['headers'], [
            'factor' => 'totp',
        ]);
        $this->assertEquals(201, $challenge['headers']['status-code']);

        $this->assertEqualsCanonicalizing([$data['sessionId'], $other['id']], $this->listUserSessionIds($data['id']));

        return [
            'totp' => $totp,
            'enrollmentOtp' => $enrollmentOtp,
            'current' => $current,
            'other' => $other['headers'],
            'otherId' => $other['id'],
            'challengeId' => $challenge['body']['$id'],
        ];
    }

    /**
     * Session IDs as stored, read with the server key so a session blocked on MFA still shows up.
     *
     * @return array<string>
     */
    protected function listUserSessionIds(string $userId): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        return \array_column($response['body']['sessions'], '$id');
    }

    public function testUpdatePasswordInvalidatesSessionsAndMFAChallenges(): void
    {
        $data = $this->createFreshAccountWithSession();
        $this->updateProjectinvalidateSessionsProperty(true);
        $mfa = $this->createPendingMFAChallenge($data);
        $newPassword = 'new-password';

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $mfa['current'], [
            'password' => $newPassword,
            'oldPassword' => $data['password'],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $current = $this->client->call(Client::METHOD_GET, '/account', $mfa['current']);
        $this->assertEquals(200, $current['headers']['status-code']);
        $this->assertSame([$data['sessionId']], $this->listUserSessionIds($data['id']));

        /**
         * Test for FAILURE
         */
        $other = $this->client->call(Client::METHOD_GET, '/account', $mfa['other']);
        $this->assertEquals(401, $other['headers']['status-code']);
        $this->assertNotEquals('user_more_factors_required', $other['body']['type'], 'The second session must be revoked, not just waiting on MFA');

        $fresh = $this->createSessionCookie($data['email'], $newPassword)['headers'];
        $pending = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $fresh, [
            'challengeId' => $mfa['challengeId'],
            'otp' => $this->getNextTOTP($mfa['totp'], $mfa['enrollmentOtp']), // The enrolment code is spent, so only a fresh one shows the challenge itself is gone
        ]);
        $this->assertEquals(401, $pending['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $pending['body']['type']);
    }

    public function testUpdateRecoveryInvalidatesSessionsAndMFAChallenges(): void
    {
        $data = $this->createFreshAccountWithSession();
        $this->updateProjectinvalidateSessionsProperty(true);
        $mfa = $this->createPendingMFAChallenge($data);
        $newPassword = 'recovered-password';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $response = $this->client->call(Client::METHOD_POST, '/account/recovery', $headers, [
            'email' => $data['email'],
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($data['email'], function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink($lastEmail['html'])['secret'];

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $headers, [
            'userId' => $data['id'],
            'secret' => $secret,
            'password' => $newPassword,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $current = $this->client->call(Client::METHOD_GET, '/account', $mfa['current']);
        $this->assertEquals(401, $current['headers']['status-code']);

        $other = $this->client->call(Client::METHOD_GET, '/account', $mfa['other']);
        $this->assertEquals(401, $other['headers']['status-code']);
        $this->assertNotEquals('user_more_factors_required', $other['body']['type'], 'The second session must be revoked, not just waiting on MFA');

        $this->assertSame([], $this->listUserSessionIds($data['id']));

        $fresh = $this->createSessionCookie($data['email'], $newPassword)['headers'];
        $pending = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $fresh, [
            'challengeId' => $mfa['challengeId'],
            'otp' => $this->getNextTOTP($mfa['totp'], $mfa['enrollmentOtp']), // The enrolment code is spent, so only a fresh one shows the challenge itself is gone
        ]);
        $this->assertEquals(401, $pending['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $pending['body']['type']);
    }

    public function testUpdateUserPasswordInvalidatesSessionsAndMFAChallenges(): void
    {
        $data = $this->createFreshAccountWithSession();
        $this->updateProjectinvalidateSessionsProperty(true);
        $mfa = $this->createPendingMFAChallenge($data);
        $newPassword = 'server-set-password';

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $data['id'] . '/password', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'password' => $newPassword,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $current = $this->client->call(Client::METHOD_GET, '/account', $mfa['current']);
        $this->assertEquals(401, $current['headers']['status-code']);

        $other = $this->client->call(Client::METHOD_GET, '/account', $mfa['other']);
        $this->assertEquals(401, $other['headers']['status-code']);
        $this->assertNotEquals('user_more_factors_required', $other['body']['type'], 'The second session must be revoked, not just waiting on MFA');

        $this->assertSame([], $this->listUserSessionIds($data['id']));

        $fresh = $this->createSessionCookie($data['email'], $newPassword)['headers'];
        $pending = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $fresh, [
            'challengeId' => $mfa['challengeId'],
            'otp' => $this->getNextTOTP($mfa['totp'], $mfa['enrollmentOtp']), // The enrolment code is spent, so only a fresh one shows the challenge itself is gone
        ]);
        $this->assertEquals(401, $pending['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $pending['body']['type']);
    }

    public function testCreatePushTargetReplacesRotatedTokenUnderJWT(): void
    {
        $data = $this->createFreshAccountWithSession();
        $jwtHeaders = $this->createJWTHeaders($data['session']);

        $first = $this->client->call(Client::METHOD_POST, '/account/targets/push', $jwtHeaders, [
            'targetId' => Id::unique(),
            'identifier' => 'jwt-identifier-before-rotation-' . $data['id'],
        ]);
        $this->assertEquals(201, $first['headers']['status-code']);

        $second = $this->client->call(Client::METHOD_POST, '/account/targets/push', $jwtHeaders, [
            'targetId' => Id::unique(),
            'identifier' => 'jwt-identifier-after-rotation-' . $data['id'],
        ]);
        $this->assertEquals(201, $second['headers']['status-code']);
        $this->assertEquals($first['body']['$id'], $second['body']['$id']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $jwtHeaders);
        $this->assertEquals(200, $account['headers']['status-code']);

        $identifiers = \array_column($account['body']['targets'], 'identifier');
        $this->assertContains('jwt-identifier-after-rotation-' . $data['id'], $identifiers);
        $this->assertNotContains('jwt-identifier-before-rotation-' . $data['id'], $identifiers);
    }

    public function testRefreshEmailPasswordSession(): void
    {
        $email = uniqid() . 'user@localhost.test';

        $account = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]), [
            'email' => $email,
            'password' => 'password',
        ]);

        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertNotEmpty($session['body']['$id']);

        $sessionId = $session['body']['$id'];
        $cookie = 'a_session_' . $this->getProject()['$id'] . '=' .$session['cookies']['a_session_' . $this->getProject()['$id']];

        $session = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' =>  $cookie,
        ]));

        $this->assertEquals(200, $session['headers']['status-code']);
        $this->assertNotEmpty($session['body']['expire']);
        $expiryBefore = $session['body']['expire'];

        \sleep(3); // Small delay to ensure expiry an expand

        $session = $this->client->call(Client::METHOD_PATCH, '/account/sessions/' . $sessionId, array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' =>  $cookie,
        ]));

        $this->assertEquals(200, $session['headers']['status-code']);
        $this->assertNotEmpty($session['body']['expire']);
        $this->assertTrue((new DatetimeValidator())->isValid($session['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $session['body']['expire']));
        $expiryAfter = $session['body']['expire'];

        $this->assertGreaterThan(\strtotime($expiryBefore), \strtotime($expiryAfter));

        $session = $this->client->call(Client::METHOD_GET, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' =>  $cookie,
        ]));

        $this->assertEquals(200, $session['headers']['status-code']);
        $this->assertTrue((new DatetimeValidator())->isValid($session['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $session['body']['expire']));
        $this->assertEquals(\strtotime($expiryAfter), \strtotime($session['body']['expire']));

        \sleep(3); // Small delay to ensure expiry can expand

        $session = $this->client->call(Client::METHOD_PATCH, '/account/sessions/current', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' =>  $cookie,
        ]));

        $this->assertEquals(200, $session['headers']['status-code']);
        $this->assertEquals($sessionId, $session['body']['$id']);
        $this->assertNotEmpty($session['body']['expire']);

        $this->assertGreaterThan(\strtotime($expiryAfter), \strtotime($session['body']['expire']));
    }

    /**
     * Helper to enable or disable the mock OAuth2 provider used for
     * ID token sign-in tests.
     */
    public function testCreateIdTokenSession(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = 'idtoken-' . \uniqid('', true) . \bin2hex(\random_bytes(4));
        $email = 'idtoken.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';

        /**
         * Test for FAILURE
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
            'name' => 'Token User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock', $response['body']['provider']);
        $this->assertEquals($sub, $response['body']['providerUid']);
        $this->assertContains('oauth2', $response['body']['factors']);
        $this->assertTrue($response['body']['current']);
        $this->assertEmpty($response['body']['secret']); // sensitive - only returned to API key requests
        $this->assertArrayHasKey('a_session_' . $projectId, $response['cookies']);
        $this->assertArrayHasKey('a_session_' . $projectId . '_legacy', $response['cookies']);

        $userId = $response['body']['userId'];
        $session = $response['cookies']['a_session_' . $projectId];

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);
        $this->assertEquals('Token User', $account['body']['name']);
        $this->assertTrue($account['body']['emailVerification']);

        // Returning user joins on the token subject, never on email
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => 'changed.' . $email, 'email_verified' => true]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['userId']);
    }

    public function testCreateIdTokenSessionProviderCredentials(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = 'idtoken-' . \uniqid('', true) . \bin2hex(\random_bytes(4));
        $email = 'idtoken.credentials.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';
        $accessToken = 'mock-access-token-' . \bin2hex(\random_bytes(4));

        /**
         * Test for SUCCESS
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
            'accessToken' => $accessToken,
            'accessTokenExpiry' => 3600,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($accessToken, $response['body']['providerAccessToken']);
        $this->assertNotEmpty($response['body']['providerAccessTokenExpiry']);
        // Native sign-in can never yield a refresh token
        $this->assertEmpty($response['body']['providerRefreshToken']);

        $sessionId = $response['body']['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ];

        // Extending the session must not attempt a provider token exchange
        $extended = $this->client->call(Client::METHOD_PATCH, '/account/sessions/' . $sessionId, $headers);

        $this->assertEquals(200, $extended['headers']['status-code']);
        $this->assertEquals($accessToken, $extended['body']['providerAccessToken']);
        $this->assertEmpty($extended['body']['providerRefreshToken']);

        // The identity carries the same credentials as the session
        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', $headers);

        $this->assertEquals(200, $identities['headers']['status-code']);
        $this->assertEquals(1, $identities['body']['total']);
        $this->assertEquals($accessToken, $identities['body']['identities'][0]['providerAccessToken']);
        $this->assertNotEmpty($identities['body']['identities'][0]['providerAccessTokenExpiry']);
        $this->assertEmpty($identities['body']['identities'][0]['providerRefreshToken']);

        // Omitting the access token leaves no stale expiry behind
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEmpty($response['body']['providerAccessToken']);
        $this->assertEmpty($response['body']['providerAccessTokenExpiry']);

        /**
         * Test for FAILURE
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
            'accessToken' => $accessToken,
            'accessTokenExpiry' => -1,
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testImpersonationHidesProviderCredentials(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $sub = 'idtoken-' . \uniqid('', true) . \bin2hex(\random_bytes(4));
        $email = 'idtoken.impersonated.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';
        $accessToken = 'mock-access-token-' . \bin2hex(\random_bytes(4));

        $target = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
            'accessToken' => $accessToken,
            'accessTokenExpiry' => 3600,
        ]);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['userId'];

        $impersonator = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => 'impersonator.' . \uniqid('', true) . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $impersonator['headers']['status-code']);
        $impersonatorId = $impersonator['body']['$id'];

        $patch = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonatorId . '/impersonator', $serverHeaders, ['impersonator' => true]);
        $this->assertSame(200, $patch['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonatorId . '/sessions', $serverHeaders);
        $this->assertSame(201, $session['headers']['status-code']);

        $ownHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $target['cookies']['a_session_' . $projectId],
        ];
        $impersonationHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-session' => $session['body']['secret'],
            'x-appwrite-impersonate-user-id' => $targetId,
        ];

        /**
         * Test for SUCCESS
         */
        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', $ownHeaders);
        $this->assertSame(200, $identities['headers']['status-code']);
        $this->assertSame($accessToken, $identities['body']['identities'][0]['providerAccessToken']);

        $sessions = $this->client->call(Client::METHOD_GET, '/account/sessions', $ownHeaders);
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertSame($accessToken, $sessions['body']['sessions'][0]['providerAccessToken']);

        /**
         * Test for FAILURE
         */
        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', $impersonationHeaders);
        $this->assertSame(200, $identities['headers']['status-code']);
        $this->assertSame(1, $identities['body']['total']);
        $this->assertSame('', $identities['body']['identities'][0]['providerAccessToken']);
        $this->assertSame('', $identities['body']['identities'][0]['providerRefreshToken']);
        $this->assertSame('', $identities['body']['identities'][0]['providerIdToken']);

        $sessions = $this->client->call(Client::METHOD_GET, '/account/sessions', $impersonationHeaders);
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertNotEmpty($sessions['body']['sessions']);
        foreach ($sessions['body']['sessions'] as $listed) {
            $this->assertSame($targetId, $listed['userId']);
            $this->assertSame('', $listed['providerAccessToken']);
            $this->assertSame('', $listed['providerRefreshToken']);
        }
    }

    public function testCreateIdTokenSessionInvalidToken(): void
    {
        $this->updateMockProvider(true);

        $claims = [
            'sub' => 'idtoken-' . \uniqid('', true),
            'email' => 'idtoken.invalid.' . \uniqid('', true) . '@localhost.test',
            'email_verified' => true,
        ];

        // Expired
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(\array_merge($claims, ['iat' => \time() - 7200, 'exp' => \time() - 3600])),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        // Audience minted for another app
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(\array_merge($claims, ['aud' => 'someone-elses-app'])),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        // Unknown signing key
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims, ['kid' => 'rotated-away']),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        // Tampered payload
        $parts = \explode('.', $this->mintIdToken($claims));
        $parts[1] = \rtrim(\strtr(\base64_encode(\json_encode(\array_merge($claims, [
            'iss' => 'https://localhost/v1/mock',
            'aud' => '1',
            'iat' => \time(),
            'exp' => \time() + 3600,
            'sub' => 'attacker',
        ]))), '+/', '-_'), '=');
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => \implode('.', $parts),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        // Unsigned token
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims, ['alg' => 'none']),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        // Not a JWT at all
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => 'not-a-jwt',
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);
    }

    public function testCreateIdTokenSessionNonce(): void
    {
        $this->updateMockProvider(true);

        $raw = 'nonce-' . \uniqid('', true);
        $claims = [
            'sub' => 'idtoken-' . \uniqid('', true),
            'email' => 'idtoken.nonce.' . \uniqid('', true) . '@localhost.test',
            'email_verified' => true,
            'nonce' => \hash('sha256', $raw), // Apple convention: the claim carries SHA256(raw)
        ];

        /**
         * Test for FAILURE
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims),
            'nonce' => 'wrong-nonce',
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims),
            'nonce' => $raw,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        // A token the provider issued without a nonce is accepted even when the
        // client sent one: Google Sign-In on iOS cannot attach a nonce, and the
        // mock profile, like Google's, does not require one
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(\array_diff_key($claims, ['nonce' => true])),
            'nonce' => $raw,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
    }

    /**
     * A provider whose profile requires a nonce (Apple) rejects any token
     * issued without one, whatever the request carries: such a token was never
     * bound to a sign-in ceremony and is replayable for its full lifetime.
     */
    public function testCreateIdTokenSessionNonceRequired(): void
    {
        $this->updateMockProvider(true, provider: 'mock-unverified');

        $raw = 'nonce-' . \uniqid('', true);
        $claims = [
            'sub' => 'idtoken-' . \uniqid('', true),
            'email' => 'idtoken.noncerequired.' . \uniqid('', true) . '@localhost.test',
            'email_verified' => true,
        ];

        /**
         * Test for FAILURE
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock-unverified',
            'idToken' => $this->mintIdToken($claims),
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);
        $this->assertStringContainsString('Nonce required', (string) $response['body']['message']);

        $response = $this->createIdTokenSession([
            'provider' => 'mock-unverified',
            'idToken' => $this->mintIdToken($claims),
            'nonce' => $raw,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock-unverified',
            'idToken' => $this->mintIdToken(\array_merge($claims, ['nonce' => \hash('sha256', $raw)])),
            'nonce' => $raw,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('mock-unverified', $response['body']['provider']);
    }

    public function testCreateIdTokenSessionEmailCollision(): void
    {
        $this->updateMockProvider(true);

        /**
         * Test for SUCCESS - verified provider email adopts the existing account
         */
        $existing = $this->createFreshAccountWithSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $existing['email'],
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($existing['id'], $response['body']['userId']);

        // The provider vouched for the address, so the adopted account needs no verification email
        $projectId = $this->getProject()['$id'];
        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertTrue($account['body']['emailVerification']);

        /**
         * Test for FAILURE - unverified provider email cannot link to an existing account
         */
        $victim = $this->createFreshAccountWithSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $victim['email'],
                'email_verified' => false,
            ]),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_bad_request', $response['body']['type']);
    }

    public function testCreateIdTokenSessionDoesNotAdoptMfaAccountByEmail(): void
    {
        $this->updateMockProvider(true);

        $victim = $this->createFreshAccountWithSession();
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $victim['id'] . '/verification', $serverHeaders, [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $victim['id'] . '/mfa', $serverHeaders, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        /**
         * Test for FAILURE - a provider vouching for the address does not stand in for the account's second factor
         */
        $sub = 'idtoken-' . \uniqid('', true);
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'email' => $victim['email'],
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_more_factors_required', $response['body']['type']);

        // Nothing was linked, so the provider identity cannot sign in on its own later
        $identities = $this->client->call(Client::METHOD_GET, '/users/identities', $serverHeaders, [
            'queries' => [Query::equal('userId', [$victim['id']])->toString()],
        ]);
        $this->assertEquals(200, $identities['headers']['status-code']);
        $this->assertSame(0, $identities['body']['total']);

        /**
         * Test for SUCCESS - without MFA the verified address still adopts the account
         */
        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $victim['id'] . '/mfa', $serverHeaders, [
            'mfa' => false,
        ]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'email' => $victim['email'],
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($victim['id'], $response['body']['userId']);
    }

    public function testCreateIdTokenSessionClaimsUnverifiedMfaAccount(): void
    {
        $this->updateMockProvider(true);
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        // Someone registers the victim's address without proving it, then turns on MFA with a phone they do control
        $squatter = $this->createFreshAccountWithSession();

        $phone = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatter['id'] . '/phone', $serverHeaders, [
            'number' => '+1' . \random_int(2000000000, 9999999999),
        ]);
        $this->assertEquals(200, $phone['headers']['status-code']);

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatter['id'] . '/verification/phone', $serverHeaders, [
            'phoneVerification' => true,
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $mfa = $this->client->call(Client::METHOD_PATCH, '/users/' . $squatter['id'] . '/mfa', $serverHeaders, [
            'mfa' => true,
        ]);
        $this->assertEquals(200, $mfa['headers']['status-code']);

        /**
         * Test for SUCCESS - the address's real owner still claims the account; the squatter's MFA does not keep them out
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $squatter['email'],
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($squatter['id'], $response['body']['userId']);

        $user = $this->client->call(Client::METHOD_GET, '/users/' . $squatter['id'], $serverHeaders);
        $this->assertEquals(200, $user['headers']['status-code']);
        $this->assertFalse($user['body']['mfa']);
        $this->assertTrue($user['body']['emailVerification']);
    }

    public function testCreateIdTokenSessionRevokesUnverifiedAccountCredentials(): void
    {
        $this->updateMockProvider(true);
        $projectId = $this->getProject()['$id'];
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        /**
         * Test for SUCCESS - claiming an unverified account revokes its existing credentials
         */
        $existing = $this->createFreshAccountWithSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $existing['email'],
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($existing['id'], $response['body']['userId']);
        $session = $response['cookies']['a_session_' . $projectId];

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertTrue($account['body']['emailVerification']);
        $this->assertEmpty($account['body']['passwordUpdate']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $existing['session'],
        ]));
        $this->assertEquals(401, $account['headers']['status-code']);

        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $existing['email'],
            'password' => $existing['password'],
        ]);
        $this->assertEquals(401, $login['headers']['status-code']);

        /**
         * Test for SUCCESS - a verified account keeps its credentials when linked
         */
        $verified = $this->createFreshAccountWithSession();

        $verification = $this->client->call(Client::METHOD_PATCH, '/users/' . $verified['id'] . '/verification', \array_merge($headers, [
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]), [
            'emailVerification' => true,
        ]);
        $this->assertEquals(200, $verification['headers']['status-code']);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $verified['email'],
                'email_verified' => true,
            ]),
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($verified['id'], $response['body']['userId']);

        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $verified['session'],
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);

        $login = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $verified['email'],
            'password' => $verified['password'],
        ]);
        $this->assertEquals(201, $login['headers']['status-code']);
    }

    /**
     * A registrant who holds an unverified account links ID tokens through its session while the owner of the
     * address claims it. Whichever commits first, nothing the registrant wrote may survive on the claimed account:
     * a link that ran before the claim is revoked by it, and one that read the account before the claim is
     * refused under the lock.
     *
     * The requests run concurrently, so a run is not guaranteed to hit the read-before-claim, write-after
     * interleaving; this checks the end state holds in every order. The ordering itself is covered
     * deterministically by the User::lockUnchanged() unit tests.
     */
    public function testCreateIdTokenSessionLinkRacingAClaimLeavesNothingBehind(): void
    {
        $this->updateMockProvider(true);
        $projectId = $this->getProject()['$id'];
        $cookie = 'a_session_' . $projectId;
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $registrant = $this->createFreshAccountWithSession();

        $requests = [];
        $subjects = [];
        for ($i = 0; $i < 4; $i++) {
            $sub = 'idtoken-' . Id::unique();
            $subjects[] = $sub;
            $requests[] = [Client::METHOD_POST, '/account/sessions/id-token', \array_merge($headers, [
                'cookie' => $cookie . '=' . $registrant['session'],
            ]), [
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => $sub,
                    'email' => 'idtoken.registrant.' . \uniqid('', true) . '@localhost.test',
                    'email_verified' => true,
                ]),
            ]];
        }

        $ownerSub = 'idtoken-' . Id::unique();
        $requests[] = [Client::METHOD_POST, '/account/sessions/id-token', $headers, [
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $ownerSub,
                'email' => $registrant['email'],
                'email_verified' => true,
            ]),
        ]];

        $responses = $this->client->callConcurrently($requests);
        $claim = \array_pop($responses);

        $this->assertEquals(201, $claim['headers']['status-code']);
        $this->assertEquals($registrant['id'], $claim['body']['userId']);
        $this->assertSame($ownerSub, $claim['body']['providerUid']);
        $owner = \array_merge($headers, ['cookie' => $cookie . '=' . $claim['cookies'][$cookie]]);

        // No identity the registrant linked is left on the account, only the owner's
        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', $owner);
        $this->assertEquals(200, $identities['headers']['status-code']);
        $this->assertSame([$ownerSub], \array_column($identities['body']['identities'], 'providerUid'));

        // No session the registrant held or was issued still works
        $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
            'cookie' => $cookie . '=' . $registrant['session'],
        ]));
        $this->assertEquals(401, $account['headers']['status-code']);

        foreach ($responses as $index => $response) {
            if ($response['headers']['status-code'] === 201) {
                $this->assertSame($subjects[$index], $response['body']['providerUid']);
            }

            // A request that read the account after the claim found its session revoked and signed in as a new
            // user of its own provider email, which is not the claimed account
            if ($response['headers']['status-code'] !== 201 || $response['body']['userId'] !== $registrant['id']) {
                continue;
            }
            $account = $this->client->call(Client::METHOD_GET, '/account', \array_merge($headers, [
                'cookie' => $cookie . '=' . $response['cookies'][$cookie],
            ]));
            $this->assertEquals(401, $account['headers']['status-code']);
        }

        $sessions = $this->client->call(Client::METHOD_GET, '/account/sessions', $owner);
        $this->assertEquals(200, $sessions['headers']['status-code']);
        $this->assertSame([$claim['body']['$id']], \array_column($sessions['body']['sessions'], '$id'));
    }

    public function testCreateIdTokenSessionMatchesExactEmail(): void
    {
        $this->updateMockProvider(true);

        $local = 'idtoken.exact.' . \bin2hex(\random_bytes(8));
        $existing = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $local . '@outlook.com',
            'password' => 'password',
        ]);

        $this->assertEquals(201, $existing['headers']['status-code']);

        /**
         * Test for SUCCESS - the same address in another case adopts the existing account
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => \strtoupper($local) . '@Outlook.com',
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($existing['body']['$id'], $response['body']['userId']);

        /**
         * Test for FAILURE - an address on another domain of the same mail provider is a different account
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $local . '@hotmail.com',
                'email_verified' => true,
            ]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEquals($existing['body']['$id'], $response['body']['userId']);

        /**
         * Test for SUCCESS - an account without email takes an address on another domain of the same mail provider
         */
        $projectId = $this->getProject()['$id'];
        $session = $this->createAnonymousSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $local . '@live.com',
                'email_verified' => true,
            ]),
        ], [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEquals($existing['body']['$id'], $response['body']['userId']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($local . '@live.com', $account['body']['email']);
    }

    public function testCreateIdTokenSessionAnonymousLinking(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $session = $this->createAnonymousSession();

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));
        $this->assertEquals(200, $account['headers']['status-code']);
        $anonymousId = $account['body']['$id'];

        $email = 'idtoken.anon.' . \uniqid('', true) . '@localhost.test';
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $email,
                'email_verified' => true,
            ]),
        ], [
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($anonymousId, $response['body']['userId']);

        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]));

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);
        $this->assertTrue($account['body']['emailVerification']);
    }

    public function testCreateIdTokenSessionLoggedInEmailConflict(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $victim = $this->createFreshAccountWithSession();
        $attacker = $this->createFreshAccountWithSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => $victim['email'],
                'email_verified' => true,
            ]),
        ], [
            'cookie' => 'a_session_' . $projectId . '=' . $attacker['session'],
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);
    }

    public function testCreateIdTokenSessionForeignSubjectKeepsSession(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = 'idtoken-' . \uniqid('', true);

        // The subject is claimed by its own account first
        $owner = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'email' => 'idtoken.owner.' . \uniqid('', true) . '@localhost.test',
                'email_verified' => true,
            ]),
        ]);
        $this->assertEquals(201, $owner['headers']['status-code']);

        // A different logged-in user presenting the same subject under a new
        // provider email must be rejected, not hit the unique index
        $other = $this->createFreshAccountWithSession();

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'email' => 'idtoken.changed.' . \uniqid('', true) . '@localhost.test',
                'email_verified' => true,
            ]),
        ], [
            'cookie' => 'a_session_' . $projectId . '=' . $other['session'],
        ]);

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_already_exists', $response['body']['type']);

        // A failed link must leave the caller's existing session intact
        $account = $this->client->call(Client::METHOD_GET, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $other['session'],
        ]));

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($other['id'], $account['body']['$id']);
    }

    /**
     * Only routes labelled `session.allowActive` (the OAuth2 and ID token
     * sign-ins, which link to the current account) may be called with an
     * active session. Everything else in the session group still refuses.
     */
    public function testCreateSessionRejectedWhileSessionActive(): void
    {
        $projectId = $this->getProject()['$id'];
        $existing = $this->createFreshAccountWithSession();

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $existing['session'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_session_already_exists', $response['body']['type']);
    }

    /**
     * The two sign-in methods are switched on independently: the browser flow
     * cannot run without a client secret, this one needs no secret at all.
     */
    public function testCreateIdTokenSessionIsIndependentOfBrowserSignIn(): void
    {
        $this->updateMockProvider(enabled: false, nativeEnabled: true);

        try {
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => 'idtoken.disabled.' . \uniqid('', true) . '@localhost.test',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
            $this->assertEquals('mock', $response['body']['provider']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    /**
     * Turning native sign-in off must stop it, even while the browser flow
     * stays on and the audience stays configured.
     */
    public function testCreateIdTokenSessionNativeDisabled(): void
    {
        $this->updateMockProvider(enabled: true, nativeEnabled: false);

        try {
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => 'idtoken.nativeoff.' . \uniqid('', true) . '@localhost.test',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(412, $response['headers']['status-code']);
            $this->assertEquals('project_provider_disabled', $response['body']['type']);
            $this->assertStringContainsString('Native sign-in is disabled', (string) $response['body']['message']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    public function testCreateIdTokenSessionUnsupportedProvider(): void
    {
        $response = $this->createIdTokenSession([
            'provider' => 'github',
            'idToken' => $this->mintIdToken([
                'sub' => 'idtoken-' . \uniqid('', true),
                'email' => 'idtoken.unsupported.' . \uniqid('', true) . '@localhost.test',
            ]),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);
        $this->assertStringContainsString('provider', (string) $response['body']['message']);
    }

    /**
     * The configured app ID and the native client IDs are the only audiences
     * trusted: each of them signs in, anything else is refused even though the
     * signature is valid.
     */
    public function testCreateIdTokenSessionNativeClientIds(): void
    {
        $this->updateMockProvider(true, clientIds: ['com.example.app', 'com.example.app.dev']);

        try {
            /**
             * Test for SUCCESS
             */
            foreach (['1', 'com.example.app', ['com.example.app.dev', 'someone-elses-app']] as $audience) {
                $response = $this->createIdTokenSession([
                    'provider' => 'mock',
                    'idToken' => $this->mintIdToken([
                        'aud' => $audience,
                        'sub' => 'idtoken-' . \uniqid('', true),
                        'email' => 'idtoken.audience.' . \uniqid('', true) . '@localhost.test',
                        'email_verified' => true,
                    ]),
                ]);

                $this->assertEquals(201, $response['headers']['status-code'], \json_encode($audience));
            }

            /**
             * Test for FAILURE
             */
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'aud' => 'com.example.other',
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => 'idtoken.audience.' . \uniqid('', true) . '@localhost.test',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(401, $response['headers']['status-code']);
            $this->assertEquals('user_oauth2_token_invalid', $response['body']['type']);
            $this->assertStringContainsString('Audience mismatch', (string) $response['body']['message']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    /**
     * `nativeEnabled` is the switch and the client IDs are the trust anchor.
     * With the switch on but no client ID left to match tokens against, sign-in
     * is refused with a configuration hint rather than trusting any audience.
     */
    public function testCreateIdTokenSessionRequiresAudience(): void
    {
        $this->updateMockProvider(true);

        $response = $this->client->call(Client::METHOD_PATCH, '/mock/tests/general/oauth2/native', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], [
            'projectId' => $this->getProject()['$id'],
            'enabled' => true,
            'appId' => '',
            'clientIds' => [],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);

        try {
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => 'idtoken.noaudience.' . \uniqid('', true) . '@localhost.test',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(412, $response['headers']['status-code']);
            $this->assertEquals('project_provider_disabled', $response['body']['type']);
            $this->assertStringContainsString('Configure a client ID', (string) $response['body']['message']);
        } finally {
            $this->updateMockProvider(true);
        }
    }

    public function testCreateIdTokenSessionBlockedUser(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $claims = [
            'sub' => 'idtoken-' . \uniqid('', true),
            'email' => 'idtoken.blocked.' . \uniqid('', true) . '@localhost.test',
            'email_verified' => true,
        ];

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims),
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['userId'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'status' => false,
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken($claims),
        ]);
        $this->assertEquals(403, $response['headers']['status-code']);
        $this->assertEquals('user_blocked', $response['body']['type']);
    }

    /**
     * A logged-in user linking a provider keeps their account: the identity
     * attaches to it and a new session replaces the current one.
     */
    public function testCreateIdTokenSessionLinksLoggedInUser(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $existing = $this->createFreshAccountWithSession();
        $sub = 'idtoken-' . \uniqid('', true);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'email' => 'idtoken.linked.' . \uniqid('', true) . '@localhost.test',
                'email_verified' => true,
            ]),
        ], [
            'cookie' => 'a_session_' . $projectId . '=' . $existing['session'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($existing['id'], $response['body']['userId']);
        $this->assertNotEquals($existing['sessionId'], $response['body']['$id']);

        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ];

        // The account keeps its own email; the provider email lives on the identity
        $account = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($existing['email'], $account['body']['email']);

        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', $headers);
        $this->assertEquals(200, $identities['headers']['status-code']);
        $this->assertEquals(1, $identities['body']['total']);
        $this->assertEquals('mock', $identities['body']['identities'][0]['provider']);
        $this->assertEquals($sub, $identities['body']['identities'][0]['providerUid']);
    }

    /**
     * A token without an email claim still signs in, and the email is
     * backfilled once the provider attests one. A name claim beats the name
     * parameter.
     */
    public function testCreateIdTokenSessionWithoutEmail(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = 'idtoken-' . \uniqid('', true);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'name' => 'Claim Name']),
            'name' => 'Param Name',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $userId = $response['body']['userId'];

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEmpty($account['body']['email']);
        $this->assertFalse($account['body']['emailVerification']);
        $this->assertEquals('Claim Name', $account['body']['name']);

        $email = 'idtoken.backfill.' . \uniqid('', true) . '@localhost.test';
        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken(['sub' => $sub, 'email' => $email, 'email_verified' => true]),
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals($userId, $response['body']['userId']);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);
        $this->assertTrue($account['body']['emailVerification']);
    }

    /**
     * ID-token sign-in must apply the same project email policies as
     * email/password sign-up, including when the injected plan is empty
     * (self-hosted). Covers new-user creation and the email backfill path.
     */
    public function testCreateIdTokenSessionDenyFreeEmail(): void
    {
        $this->updateMockProvider(true);
        $this->updateProjectEmailPolicy('deny-free-email', true);

        try {
            $email = 'idtoken.free.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@gmail.com';

            /**
             * Test for FAILURE
             */
            $signup = $this->client->call(Client::METHOD_POST, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => 'password',
            ]);

            $this->assertEquals(400, $signup['headers']['status-code']);
            $this->assertEquals('user_email_free', $signup['body']['type']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $email,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_free', $response['body']['type']);

            $sub = 'idtoken-' . \uniqid('', true);
            $created = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken(['sub' => $sub]),
            ]);

            $this->assertEquals(201, $created['headers']['status-code']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => $sub,
                    'email' => 'idtoken.free.backfill.' . \uniqid('', true) . '@gmail.com',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_free', $response['body']['type']);

            /**
             * Test for SUCCESS
             */
            $allowed = 'idtoken.free.allowed.' . \uniqid('', true) . '@localhost.test';
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $allowed,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
        } finally {
            $this->updateProjectEmailPolicy('deny-free-email', false);
        }
    }

    public function testCreateIdTokenSessionDenyDisposableEmail(): void
    {
        $this->updateMockProvider(true);
        $this->updateProjectEmailPolicy('deny-disposable-email', true);

        try {
            $email = 'idtoken.disposable.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@mailinator.com';

            /**
             * Test for FAILURE
             */
            $signup = $this->client->call(Client::METHOD_POST, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => 'password',
            ]);

            $this->assertEquals(400, $signup['headers']['status-code']);
            $this->assertEquals('user_email_disposable', $signup['body']['type']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $email,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_disposable', $response['body']['type']);

            $sub = 'idtoken-' . \uniqid('', true);
            $created = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken(['sub' => $sub]),
            ]);

            $this->assertEquals(201, $created['headers']['status-code']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => $sub,
                    'email' => 'idtoken.disposable.backfill.' . \uniqid('', true) . '@mailinator.com',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_disposable', $response['body']['type']);

            /**
             * Test for SUCCESS
             */
            $allowed = 'idtoken.disposable.allowed.' . \uniqid('', true) . '@localhost.test';
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $allowed,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
        } finally {
            $this->updateProjectEmailPolicy('deny-disposable-email', false);
        }
    }

    public function testCreateIdTokenSessionDenyAliasedEmail(): void
    {
        $this->updateMockProvider(true);
        $this->updateProjectEmailPolicy('deny-aliased-email', true);

        try {
            $email = 'idtoken.alias.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '+tag@gmail.com';

            /**
             * Test for FAILURE
             */
            $signup = $this->client->call(Client::METHOD_POST, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => 'password',
            ]);

            $this->assertEquals(400, $signup['headers']['status-code']);
            $this->assertEquals('user_email_not_canonical', $signup['body']['type']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $email,
                    'email_verified' => false,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_not_canonical', $response['body']['type']);

            $sub = 'idtoken-' . \uniqid('', true);
            $created = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken(['sub' => $sub]),
            ]);

            $this->assertEquals(201, $created['headers']['status-code']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => $sub,
                    'email' => 'idtoken.alias.backfill.' . \uniqid('', true) . '+tag@gmail.com',
                    'email_verified' => false,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_not_canonical', $response['body']['type']);

            /**
             * Test for SUCCESS
             */
            $allowed = 'idtoken.alias.allowed.' . \uniqid('', true) . '@localhost.test';
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $allowed,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);

            $local = 'idtokenalias' . \bin2hex(\random_bytes(8));
            $aliased = $local . '+tag@gmail.com';
            $canonicalized = $local . '@gmail.com';
            $projectId = $this->getProject()['$id'];

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $aliased,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);

            $account = $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $response['cookies']['a_session_' . $projectId],
            ]);

            $this->assertEquals(200, $account['headers']['status-code']);
            $this->assertEquals($canonicalized, $account['body']['email']);
            $this->assertEquals($canonicalized, $account['body']['emailCanonical']);
            $this->assertTrue($account['body']['emailIsCanonical']);
        } finally {
            $this->updateProjectEmailPolicy('deny-aliased-email', false);
        }
    }

    public function testCreateIdTokenSessionDenyCorporateEmail(): void
    {
        $this->updateMockProvider(true);
        $this->updateProjectEmailPolicy('deny-corporate-email', true);

        try {
            $email = 'idtoken.corporate.' . \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@gmail.com';

            /**
             * Test for FAILURE
             */
            $signup = $this->client->call(Client::METHOD_POST, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => 'password',
            ]);

            $this->assertEquals(400, $signup['headers']['status-code']);
            $this->assertEquals('user_email_not_corporate', $signup['body']['type']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $email,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_not_corporate', $response['body']['type']);

            $sub = 'idtoken-' . \uniqid('', true);
            $created = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken(['sub' => $sub]),
            ]);

            $this->assertEquals(201, $created['headers']['status-code']);

            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => $sub,
                    'email' => 'idtoken.corporate.backfill.' . \uniqid('', true) . '@gmail.com',
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('user_email_not_corporate', $response['body']['type']);

            /**
             * Test for SUCCESS
             */
            $allowed = 'idtoken.corporate.allowed.' . \uniqid('', true) . '@localhost.test';
            $response = $this->createIdTokenSession([
                'provider' => 'mock',
                'idToken' => $this->mintIdToken([
                    'sub' => 'idtoken-' . \uniqid('', true),
                    'email' => $allowed,
                    'email_verified' => true,
                ]),
            ]);

            $this->assertEquals(201, $response['headers']['status-code']);
        } finally {
            $this->updateProjectEmailPolicy('deny-corporate-email', false);
        }
    }

    private function updateProjectEmailPolicy(string $policy, bool $enabled): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'enabled' => $enabled,
        ]);

        if ($enabled && ($response['body']['type'] ?? null) === 'general_access_forbidden') {
            $this->markTestSkipped('This plan does not support the ' . $policy . ' policy.');
        }

        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testCreateEmailVerificationOTP(): void
    {
        $data = $this->createFreshAccountWithSession();
        $session = $data['session'];
        $email = $data['email'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]));

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertNotEmpty($lastEmail['subject']);
        $this->assertNotEmpty($lastEmail['text']);

        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $otp = $matches[0][0] ?? '';
        $this->assertNotEmpty($otp);

        /**
         * Test for SUCCESS with phrase
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session,
        ]), [
            'phrase' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['phrase']);
        $this->assertEmpty($response['body']['secret']);

        $phrase = $response['body']['phrase'];

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) use ($phrase) {
            $this->assertStringContainsStringIgnoringCase($phrase, $email['text']);
        });
        $this->assertNotEmpty($lastEmail);
        $this->assertStringContainsStringIgnoringCase($phrase, $lastEmail['text']);

        /**
         * Test for FAILURE - no session
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);

        /**
         * Test for FAILURE - account has no email
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $this->createAnonymousSession(),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('user_email_not_found', $response['body']['type']);
    }

    public function testUpdateEmailVerificationOTP(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid('otp-verify-') . '@localhost.test';
        $password = 'password';
        $name = 'OTP Verify User';

        $created = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $userId = $created['body']['$id'];

        $sessionResponse = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertEquals(201, $sessionResponse['headers']['status-code']);
        $session = $sessionResponse['cookies']['a_session_' . $projectId];

        $tokenResponse = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));

        $this->assertEquals(201, $tokenResponse['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail);
        $this->assertNotEmpty($lastEmail['subject']);
        $this->assertNotEmpty($lastEmail['text']);

        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $otp = $matches[0][0] ?? '';
        $this->assertNotEmpty($otp);

        /**
         * Test for FAILURE - wrong secret against active token
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $userId,
            'secret' => $otp === '000000' ? '111111' : '000000',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - OTP is rejected by the link based endpoint
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verifications/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $userId,
            'secret' => $otp,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $userId,
            'secret' => $otp,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE - wrong userId
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => Id::custom('doesnotexist'),
            'secret' => $otp,
        ]);

        // An unknown user answers like a wrong secret, so the route doesn't reveal which accounts exist
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - OTP is single use
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]), [
            'userId' => $userId,
            'secret' => $otp,
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - email already verified
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/verifications/email/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]));

        $this->assertEquals(409, $response['headers']['status-code']);
        $this->assertEquals('user_email_already_verified', $response['body']['type']);
    }

    public function testCreateRecoveryOTP(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid('otp-recovery-') . '@localhost.test';
        $password = 'password';
        $name = 'OTP Recovery User';

        $created = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'user-agent' => 'curl/8.4.0',
        ]), [
            'email' => $email,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNotEmpty($response['body']['userId']);
        $this->assertEmpty($response['body']['secret']);
        $this->assertEmpty($response['body']['phrase']);
        $this->assertTrue((new DatetimeValidator())->isValid($response['body']['expire']));
        $this->assertNotFalse(\DateTime::createFromFormat('Y-m-d\TH:i:s.uP', $response['body']['expire']));

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail, 'Email not found for address: ' . $email);
        $this->assertNotEmpty($lastEmail['subject']);
        $this->assertNotEmpty($lastEmail['text']);

        // The user agent names no device or OS, so the email leaves the client out
        $this->assertStringContainsString('you can safely ignore this email.', (string) $lastEmail['html']);
        $this->assertStringNotContainsString('This reset was requested using', (string) $lastEmail['html']);

        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $otp = $matches[0][0] ?? '';
        $this->assertNotEmpty($otp);

        /**
         * Test for SUCCESS with phrase
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'phrase' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['phrase']);
        $this->assertEmpty($response['body']['secret']);

        $phrase = $response['body']['phrase'];

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) use ($phrase) {
            $this->assertStringContainsStringIgnoringCase($phrase, $email['text']);
        });
        $this->assertNotEmpty($lastEmail);
        $this->assertStringContainsStringIgnoringCase($phrase, $lastEmail['text']);
        $this->assertStringContainsString('This reset was requested using <strong>Chrome</strong> on', (string) $lastEmail['html']);
        $this->assertStringNotContainsString('UNKNOWN', (string) $lastEmail['html']);

        /**
         * Test for SUCCESS - unknown email does not reveal account existence
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => 'notfound-' . uniqid() . '@localhost.test',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEmpty($response['body']['secret']);

        /**
         * Test for FAILURE - invalid email
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => 'notanemail',
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateRecoveryOTP(): void
    {
        $projectId = $this->getProject()['$id'];
        $email = uniqid('otp-recovery-reset-') . '@localhost.test';
        $password = 'password';
        $name = 'OTP Recovery Reset User';

        $created = $this->client->call(Client::METHOD_POST, '/account', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $userId = $created['body']['$id'];

        $tokenResponse = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
        ]);

        $this->assertEquals(201, $tokenResponse['headers']['status-code']);
        // The response must not reveal the account: it carries the token's ID, which updateRecoveryOTP resolves
        $this->assertNotSame($userId, $tokenResponse['body']['userId']);
        $this->assertSame($tokenResponse['body']['$id'], $tokenResponse['body']['userId']);

        $lastEmail = $this->getLastEmailByAddress($email);
        $this->assertNotEmpty($lastEmail);
        $this->assertNotEmpty($lastEmail['subject']);
        $this->assertNotEmpty($lastEmail['text']);

        preg_match_all("/\b\d{6}\b/", $lastEmail['text'], $matches);
        $otp = $matches[0][0] ?? '';
        $this->assertNotEmpty($otp);

        /**
         * Test for FAILURE - wrong secret against active token
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'tokenId' => $userId,
            'secret' => $otp === '000000' ? '111111' : '000000',
            'password' => 'new-password-otp',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - OTP is rejected by the link based endpoint
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'userId' => $userId,
            'secret' => $otp,
            'password' => 'new-password-otp',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for SUCCESS - with the userId createRecoveryOTP returned, as a client has no other
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'tokenId' => $tokenResponse['body']['userId'],
            'secret' => $otp,
            'password' => 'new-password-otp',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);

        $sessionResponse = $this->client->call(Client::METHOD_POST, '/account/sessions/email', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'email' => $email,
            'password' => 'new-password-otp',
        ]);

        $this->assertEquals(201, $sessionResponse['headers']['status-code']);

        /**
         * Test for FAILURE - OTP is single use
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'tokenId' => $userId,
            'secret' => $otp,
            'password' => 'another-password-otp',
        ]);

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('user_invalid_token', $response['body']['type']);

        /**
         * Test for FAILURE - wrong userId
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', array_merge([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ]), [
            'tokenId' => Id::custom('doesnotexist'),
            'secret' => $otp,
            'password' => 'new-password-otp',
        ]);

        // An unknown user answers like a wrong secret, so the route doesn't reveal which accounts exist
        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // A token ID redeems only its own code, while the account's ID still redeems any of the account's codes
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $codeOf = function (array $mail): string {
            foreach (\explode(' ', \str_replace(["\r", "\n", "\t"], ' ', $mail['text'])) as $word) {
                $word = \trim($word, '.,:;()');
                if (\strlen($word) === 6 && \ctype_digit($word)) {
                    return $word;
                }
            }
            return '';
        };
        $seen = [$otp];
        $ids = [];
        $codes = [];
        for ($i = 0; $i < 2; $i++) {
            $token = $this->client->call(Client::METHOD_POST, '/account/recovery/otp', $headers, ['email' => $email]);
            $this->assertEquals(201, $token['headers']['status-code']);
            $ids[] = $token['body']['$id'];
            $code = $codeOf($this->getLastEmailByAddress($email, function (array $mail) use ($codeOf, $seen) {
                $this->assertNotContains($codeOf($mail), $seen);
            }));
            $seen[] = $code;
            $codes[] = $code;
        }

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', $headers, [
            'tokenId' => $ids[1],
            'secret' => $codes[0],
            'password' => 'newer-password-otp',
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        // Older SDKs send userId, which the request filter renames to tokenId; an account's ID still redeems
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery/otp', \array_merge($headers, ['x-appwrite-response-format' => '2.7.2']), [
            'userId' => $userId,
            'secret' => $codes[0],
            'password' => 'newer-password-otp',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
    }

    public function testCreateTokenSessionWithUserIdAndNoResponseFormat(): void
    {
        $projectId = $this->getProject()['$id'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => uniqid('', true) . bin2hex(random_bytes(4)) . '@localhost.test',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $token = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/tokens', $serverHeaders);
        $this->assertEquals(201, $token['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/token', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $userId,
            'secret' => $token['body']['secret'],
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $this->assertEquals($userId, $session['body']['userId']);
    }

    public function testCreateIdTokenSessionGoogleShapedClaims(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = '11016948447438627' . \random_int(1000, 9999); // Google subs are numeric strings
        $email = 'jane.doe.' . \uniqid('', true) . '@localhost.test';

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $this->mintIdToken([
                'azp' => '407408718192.apps.googleusercontent.com',
                'sub' => $sub,
                'hd' => 'localhost.test',
                'email' => $email,
                'email_verified' => true,
                'at_hash' => 'HK6E_P6Dh8Y93mRNtsDB1Q',
                'name' => 'Jane Doe',
                'given_name' => 'Jane',
                'family_name' => 'Doe',
                'picture' => 'http://localhost/v1/mock/tests/general/oauth2/photo',
                'locale' => 'en',
            ]),
            'name' => 'Param Name',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $projectId] ?? '';
        $this->assertNotEmpty($session);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);
        $this->assertTrue($account['body']['emailVerification']);
        // The `name` claim beats the request parameter
        $this->assertEquals('Jane Doe', $account['body']['name']);

        // `picture` reached the identity, so it wins the avatar chain
        $photo = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], []);

        $this->assertEquals(200, $photo['headers']['status-code']);
        $this->assertTrue(
            $this->isMockOAuth2Photo($photo['body']),
            'The `picture` claim did not reach the identity — the avatar chain fell through.'
        );
    }

    /**
     * A verbatim Apple ID token payload. Apple differs from Google in ways the
     * flow has to absorb: `email_verified` and `is_private_email` arrive as the
     * strings "true" rather than JSON booleans, the nonce is carried as the
     * SHA-256 of the raw value, and there is never a `name` or `picture` claim
     * — the name reaches the server only as the request parameter, which Apple
     * hands the client once, on the first authorization.
     *
     * `mock-unverified` stands in for Apple here because it is the mock profile
     * that requires a nonce, exactly as Apple's does.
     */
    public function testCreateIdTokenSessionAppleShapedClaims(): void
    {
        $this->updateMockProvider(true, provider: 'mock-unverified');

        $projectId = $this->getProject()['$id'];
        $raw = 'nonce-' . \uniqid('', true);
        $sub = '001234.' . \bin2hex(\random_bytes(16)) . '.1234'; // Apple's sub shape
        $email = \bin2hex(\random_bytes(5)) . '@privaterelay.localhost.test';

        $response = $this->createIdTokenSession([
            'provider' => 'mock-unverified',
            'idToken' => $this->mintIdToken([
                'sub' => $sub,
                'nonce' => \hash('sha256', $raw),
                'c_hash' => 'agyAh42Gdk6hZ_v6Lrn3QQ',
                'auth_time' => \time(),
                'nonce_supported' => true,
                'email' => $email,
                // Apple serialises both of these as strings, not JSON booleans
                'email_verified' => 'true',
                'is_private_email' => 'true',
                'real_user_status' => 2,
            ]),
            'nonce' => $raw,
            'name' => 'Apple User',
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $projectId] ?? '';
        $this->assertNotEmpty($session);

        $account = $this->client->call(Client::METHOD_GET, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(200, $account['headers']['status-code']);
        $this->assertEquals($email, $account['body']['email']);
        // The string "true" still attests the address
        $this->assertTrue($account['body']['emailVerification']);
        // No `name` claim, so the request parameter supplies it
        $this->assertEquals('Apple User', $account['body']['name']);

        // Apple never sends `picture`, so nothing lands on the identity and the
        // avatar falls through to a generated one
        $photo = $this->client->call(Client::METHOD_GET, '/avatars/photo', [
            'origin' => 'http://localhost',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ], []);

        $this->assertEquals(200, $photo['headers']['status-code']);
        $this->assertFalse(
            $this->isMockOAuth2Photo($photo['body']),
            'An identity photo was stored for a token that carried no `picture` claim.'
        );
    }

    /**
     * The mock provider's photo endpoint serves a solid #00FF00 PNG, so that
     * green in the centre means the OAuth2 identity photo won the avatar chain
     * rather than one of the generated fallbacks.
     */
    private function isMockOAuth2Photo(string $blob): bool
    {
        if ($blob === '') {
            return false;
        }

        $image = \imagecreatefromstring($blob);
        $this->assertNotFalse($image);

        $color = \imagecolorsforindex($image, (int) \imagecolorat($image, \intdiv(\imagesx($image), 2), \intdiv(\imagesy($image), 2)));

        return $color['red'] === 0 && $color['green'] === 255 && $color['blue'] === 0;
    }

    /**
     * The raw ID token is stored on the identity and handed back verbatim, so a
     * client can decode claims Appwrite does not model. Google's `locale` is the
     * motivating case: useful for picking a UI language, but not worth an
     * attribute of its own.
     */
    public function testCreateIdTokenSessionStoresIdToken(): void
    {
        $this->updateMockProvider(true);

        $projectId = $this->getProject()['$id'];
        $sub = 'idtoken-stored-' . \uniqid('', true);
        $email = 'idtoken.stored.' . \uniqid('', true) . '@localhost.test';

        $idToken = $this->mintIdToken([
            'sub' => $sub,
            'email' => $email,
            'email_verified' => true,
            'name' => 'Jane Doe',
            'given_name' => 'Jane',
            'family_name' => 'Doe',
            'picture' => 'http://localhost/v1/mock/tests/general/oauth2/photo',
            'locale' => 'en',
        ]);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $idToken,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $projectId] ?? '';
        $this->assertNotEmpty($session);

        $identity = $this->findMockIdentity($session, $sub);

        // Stored byte for byte, so the signature still verifies downstream
        $this->assertEquals($idToken, $identity['providerIdToken']);

        // ... and it is still a decodable JWT carrying the claims it was minted with
        $claims = $this->decodeJwtPayload($identity['providerIdToken']);
        $this->assertEquals($sub, $claims['sub']);
        $this->assertEquals($email, $claims['email']);
        $this->assertEquals('Jane Doe', $claims['name']);
        // The claim Appwrite deliberately does not store as its own attribute
        $this->assertEquals('en', $claims['locale']);

        /**
         * Signing in again replaces the stored token: the old one expires within
         * the hour, and its claims — `locale` among them — may have changed.
         */
        $refreshed = $this->mintIdToken([
            'sub' => $sub,
            'email' => $email,
            'email_verified' => true,
            'name' => 'Jane Doe',
            'locale' => 'cs',
        ]);

        $this->assertNotSame($idToken, $refreshed);

        $response = $this->createIdTokenSession([
            'provider' => 'mock',
            'idToken' => $refreshed,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);

        $session = $response['cookies']['a_session_' . $projectId] ?? '';
        $this->assertNotEmpty($session);

        $identity = $this->findMockIdentity($session, $sub);
        $this->assertEquals($refreshed, $identity['providerIdToken']);
        $this->assertEquals('cs', $this->decodeJwtPayload($identity['providerIdToken'])['locale']);
    }

    /**
     * The mock provider identity for a subject, from the signed-in account's
     * own identity list.
     */
    private function findMockIdentity(string $session, string $sub): array
    {
        $projectId = $this->getProject()['$id'];

        $identities = $this->client->call(Client::METHOD_GET, '/account/identities', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session,
        ]);

        $this->assertEquals(200, $identities['headers']['status-code']);

        foreach ($identities['body']['identities'] as $identity) {
            if ($identity['provider'] === 'mock' && $identity['providerUid'] === $sub) {
                return $identity;
            }
        }

        $this->fail('No mock identity was stored for subject ' . $sub);
    }

    /**
     * Decode a JWT payload the way a client would: base64url, no verification.
     */
    private function decodeJwtPayload(string $jwt): array
    {
        $parts = \explode('.', $jwt);
        $this->assertCount(3, $parts, 'Stored ID token is not a three-part JWT.');

        // Strict, so a payload that is not really base64url fails here rather
        // than being silently scrubbed into something that decodes to nothing.
        $payload = \base64_decode(\str_pad(
            \strtr($parts[1], '-_', '+/'),
            (int) (\ceil(\strlen($parts[1]) / 4) * 4),
            '=',
            STR_PAD_RIGHT
        ), true);

        $this->assertNotFalse($payload, 'Stored ID token payload is not valid base64url.');

        $claims = \json_decode($payload, true);
        $this->assertIsArray($claims, 'Stored ID token payload is not JSON.');

        return $claims;
    }

    public function testListAccountMemberships(): void
    {
        $data = $this->createFreshAccountWithSession();
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $data['session'],
        ];

        /**
         * Test for SUCCESS
         */
        $team1 = $this->client->call(Client::METHOD_POST, '/teams', $headers, [
            'teamId' => Id::unique(),
            'name' => 'Account Memberships Team A',
        ]);
        $this->assertEquals(201, $team1['headers']['status-code']);

        $team2 = $this->client->call(Client::METHOD_POST, '/teams', $headers, [
            'teamId' => Id::unique(),
            'name' => 'Account Memberships Team B',
        ]);
        $this->assertEquals(201, $team2['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString()],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(2, $response['body']['total']);
        $this->assertCount(2, $response['body']['memberships']);
        $this->assertEquals($team1['body']['$id'], $response['body']['memberships'][0]['teamId']);
        $this->assertEquals('Account Memberships Team A', $response['body']['memberships'][0]['teamName']);
        $this->assertEquals($data['id'], $response['body']['memberships'][0]['userId']);
        $this->assertContains('owner', $response['body']['memberships'][0]['roles']);

        $firstMembershipId = $response['body']['memberships'][0]['$id'];
        $secondMembershipId = $response['body']['memberships'][1]['$id'];

        $filtered = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::equal('teamId', [$team1['body']['$id']])->toString()],
        ]);
        $this->assertEquals(200, $filtered['headers']['status-code']);
        $this->assertEquals(1, $filtered['body']['total']);
        $this->assertCount(1, $filtered['body']['memberships']);
        $this->assertEquals($team1['body']['$id'], $filtered['body']['memberships'][0]['teamId']);

        $sorted = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::orderDesc('$createdAt')->toString()],
        ]);
        $this->assertEquals(200, $sorted['headers']['status-code']);
        $this->assertEquals(2, $sorted['body']['total']);
        $this->assertEquals($secondMembershipId, $sorted['body']['memberships'][0]['$id']);
        $this->assertEquals($firstMembershipId, $sorted['body']['memberships'][1]['$id']);

        $limited = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString(), Query::limit(1)->toString()],
        ]);
        $this->assertEquals(200, $limited['headers']['status-code']);
        $this->assertEquals(2, $limited['body']['total']);
        $this->assertCount(1, $limited['body']['memberships']);
        $this->assertEquals($firstMembershipId, $limited['body']['memberships'][0]['$id']);

        $offset = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString(), Query::offset(1)->toString()],
        ]);
        $this->assertEquals(200, $offset['headers']['status-code']);
        $this->assertEquals(2, $offset['body']['total']);
        $this->assertCount(1, $offset['body']['memberships']);
        $this->assertEquals($secondMembershipId, $offset['body']['memberships'][0]['$id']);

        $cursored = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [
                Query::orderAsc('$createdAt')->toString(),
                Query::cursorAfter(new Document(['$id' => $firstMembershipId]))->toString(),
            ],
        ]);
        $this->assertEquals(200, $cursored['headers']['status-code']);
        $this->assertEquals(2, $cursored['body']['total']);
        $this->assertCount(1, $cursored['body']['memberships']);
        $this->assertEquals($secondMembershipId, $cursored['body']['memberships'][0]['$id']);

        $noTotal = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, ['total' => false]);
        $this->assertEquals(200, $noTotal['headers']['status-code']);
        $this->assertEquals(0, $noTotal['body']['total']);
        $this->assertCount(2, $noTotal['body']['memberships']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::equal('roles', ['owner'])->toString()],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => 'nonexistent-membership']))->toString()],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $response['body']['type']);

        $otherData = $this->createFreshAccountWithSession();
        $otherHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $otherData['session'],
        ];
        $otherTeam = $this->client->call(Client::METHOD_POST, '/teams', $otherHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Other Team',
        ]);
        $this->assertEquals(201, $otherTeam['headers']['status-code']);
        $otherMemberships = $this->client->call(Client::METHOD_GET, '/account/memberships', $otherHeaders);
        $otherMembershipId = $otherMemberships['body']['memberships'][0]['$id'];

        $response = $this->client->call(Client::METHOD_GET, '/account/memberships', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $otherMembershipId]))->toString()],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $response['body']['type']);
    }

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

    private const string ORIGIN = 'http://localhost:3000';

    public function testPasskeysDisabledByDefault(): void
    {
        $project = $this->getProject(true);

        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $this->getServerHeaders($project));
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['rpId']);
        $this->assertSame([], $response['body']['origins']);

        $response = $this->client->call(Client::METHOD_GET, '/project', $this->getServerHeaders($project));
        $methods = \array_column($response['body']['authMethods'], 'enabled', '$id');
        $this->assertFalse($methods['passkey']);

        // SDKs built for older formats reject unknown auth method IDs
        $legacy = $this->client->call(Client::METHOD_GET, '/project', \array_merge($this->getServerHeaders($project), [
            'x-appwrite-response-format' => '2.3.0',
        ]));
        $this->assertNotContains('passkey', \array_column($legacy['body']['authMethods'], '$id'));

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $response['body']['type']);

        // Enabled but unconfigured still fails closed
        $this->enablePasskeys($project, true);
        $response = $this->client->call(Client::METHOD_GET, '/project', $this->getServerHeaders($project));
        $this->assertTrue(\array_column($response['body']['authMethods'], 'enabled', '$id')['passkey']);
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);
    }

    public function testUpdatePasskeyPolicy(): void
    {
        $project = $this->getProject(true);
        $headers = $this->getServerHeaders($project);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $headers, [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $headers);
        $this->assertSame('example.com', $response['body']['rpId']);
        $this->assertSame([], $response['body']['origins']);

        $list = $this->client->call(Client::METHOD_GET, '/project/policies', $headers);
        $policies = \array_column($list['body']['policies'], null, '$id');
        $this->assertSame('example.com', $policies['passkey']['rpId']);

        // Origins are read from the platforms, never written
        $this->createWebPlatform($project, 'app.example.com');
        $this->createWebPlatform($project, '*.example.com');
        $this->createWebPlatform($project, 'other.dev');
        $this->createWebPlatform($project, 'localhost');
        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $headers);
        $this->assertSame(['https://app.example.com', 'https://*.example.com', 'http://localhost', 'https://localhost'], $response['body']['origins']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $headers, [
            'rpId' => '',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $headers);
        $this->assertSame('', $response['body']['rpId']);
        $this->assertSame(['http://localhost', 'https://localhost'], $response['body']['origins']);

        /**
         * Test for FAILURE
         */
        foreach (['com', 'co.uk', 'github.io', '127.0.0.1', 'Example.com', 'exa_mple.com', 'https://example.com'] as $rpId) {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $headers, [
                'rpId' => $rpId,
            ]);
            $this->assertSame(400, $response['headers']['status-code'], $rpId);
        }

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $headers);
        $this->assertSame(400, $response['headers']['status-code']);

        // Clients cannot configure the relying party
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getGuestHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testRegisterAndSignIn(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);

        $authenticator = new Authenticator();

        /**
         * Test for SUCCESS
         */
        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session), [
            'name' => 'My laptop',
        ]);
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertNotEmpty($challenge['body']['$id']);
        $this->assertNotEmpty($challenge['body']['passkeyId']);
        $this->assertNotEmpty($challenge['body']['expire']);
        $options = $challenge['body']['publicKey'];
        $this->assertSame('localhost', $options['rp']['id']);
        $this->assertSame($user['email'], $options['user']['name']);
        $this->assertSame('required', $options['authenticatorSelection']['residentKey']);
        $this->assertSame('required', $options['authenticatorSelection']['userVerification']);
        $this->assertSame('none', $options['attestation']);

        // Pending passkeys are not listed
        $list = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(0, $list['body']['total']);

        $passkey = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $this->getSessionHeaders($project, $session), [
            'credential' => $authenticator->register($options, self::ORIGIN),
        ]);
        $this->assertSame(200, $passkey['headers']['status-code']);
        $this->assertSame($challenge['body']['passkeyId'], $passkey['body']['$id']);
        $this->assertSame('My laptop', $passkey['body']['name']);
        $this->assertSame('', $passkey['body']['accessedAt']);
        $this->assertArrayNotHasKey('data', $passkey['body']);

        $list = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(1, $list['body']['total']);
        $this->assertSame($passkey['body']['$id'], $list['body']['passkeys'][0]['$id']);

        // Registering the same authenticator again is excluded up front
        $again = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $again['headers']['status-code']);
        $this->assertSame(Authenticator::encode($authenticator->credentialId), $again['body']['publicKey']['excludeCredentials'][0]['id']);
        $this->assertSame($options['user']['id'], $again['body']['publicKey']['user']['id']);

        // Usernameless sign-in
        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame($user['$id'], $token['body']['userId']);
        $this->assertNotEmpty($token['body']['secret']);

        $newSession = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(201, $newSession['headers']['status-code']);
        $this->assertSame('passkey', $newSession['body']['provider']);
        $this->assertSame(['passkey', 'userVerification'], $newSession['body']['factors']);
        $this->assertNotEmpty($newSession['body']['mfaUpdatedAt']);
        $cookie = $newSession['cookies']['a_session_' . $project['$id']];

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $cookie));
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['$id'], $account['body']['$id']);

        $list = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $cookie));
        $accessedAt = $list['body']['passkeys'][0]['accessedAt'];
        $this->assertStringEndsWith('+00:00', $accessedAt);
        $this->assertGreaterThanOrEqual(new \DateTime($list['body']['passkeys'][0]['$createdAt']), new \DateTime($accessedAt));

        $renamed = $this->client->call(Client::METHOD_PATCH, '/account/passkeys/' . $passkey['body']['$id'], $this->getSessionHeaders($project, $cookie), [
            'name' => 'Work laptop',
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame('Work laptop', $renamed['body']['name']);

        $admin = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project));
        $this->assertSame(200, $admin['headers']['status-code']);
        $this->assertSame(1, $admin['body']['total']);
        $this->assertSame('Work laptop', $admin['body']['passkeys'][0]['name']);

        /**
         * Test for FAILURE
         */
        // The token is single-use
        $replay = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(401, $replay['headers']['status-code']);

        // Other users cannot rename or delete the passkey
        [, $otherSession] = $this->createPasskeyUserWithSession($project);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/passkeys/' . $passkey['body']['$id'], $this->getSessionHeaders($project, $otherSession), [
            'name' => 'Stolen',
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_DELETE, '/account/passkeys/' . $passkey['body']['$id'], $this->getSessionHeaders($project, $otherSession));
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_passkey_not_found', $response['body']['type']);

        // A deleted passkey can no longer sign in
        $response = $this->client->call(Client::METHOD_DELETE, '/account/passkeys/' . $passkey['body']['$id'], $this->getSessionHeaders($project, $session));
        $this->assertSame(204, $response['headers']['status-code']);

        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(401, $token['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $token['body']['type']);
    }

    public function testRegistrationFailures(): void
    {
        $project = $this->getProject(true);
        $platformId = $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [, $otherSession] = $this->createPasskeyUserWithSession($project);

        $verify = fn (array $challenge, array $credential, string $cookie, ?string $passkeyId = null) => $this->client->call(
            Client::METHOD_PUT,
            '/account/passkeys/' . ($passkeyId ?? $challenge['body']['passkeyId']) . '/verification',
            $this->getSessionHeaders($project, $cookie),
            ['credential' => $credential],
        );

        $start = fn (string $cookie) => $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $cookie));

        // Guests cannot register
        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getGuestHeaders($project));
        $this->assertSame(401, $response['headers']['status-code']);

        // Wrong origin
        $challenge = $start($session);
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], 'http://127.0.0.1:3000'), $session);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $response['body']['type']);

        // The challenge is consumed by the failed attempt
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN), $session);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // Wrong RP ID
        $challenge = $start($session);
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN, 'example.com'), $session);
        $this->assertSame(401, $response['headers']['status-code']);

        // User verification is required
        $challenge = $start($session);
        $response = $verify($challenge, (new Authenticator(userVerified: false))->register($challenge['body']['publicKey'], self::ORIGIN), $session);
        $this->assertSame(401, $response['headers']['status-code']);

        // Malformed credential
        $challenge = $start($session);
        $response = $verify($challenge, ['id' => 'abc', 'type' => 'public-key', 'response' => ['clientDataJSON' => 'e30']], $session);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $response['body']['type']);

        // Challenge tampering: signed for a different challenge
        $challenge = $start($session);
        $options = $challenge['body']['publicKey'];
        $options['challenge'] = Authenticator::encode(\random_bytes(32));
        $response = $verify($challenge, (new Authenticator())->register($options, self::ORIGIN), $session);
        $this->assertSame(401, $response['headers']['status-code']);

        // Another user's pending passkey
        $challenge = $start($session);
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN), $otherSession);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_passkey_not_found', $response['body']['type']);

        // The registration is bound to the session that started it
        $otherDevice = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $user['email'],
            'password' => 'password',
        ]);
        $this->assertSame(201, $otherDevice['headers']['status-code']);
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN), $otherDevice['cookies']['a_session_' . $project['$id']]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // A credential made for one registration cannot verify another
        $first = $start($session);
        $second = $start($session);
        $response = $verify($first, (new Authenticator())->register($first['body']['publicKey'], self::ORIGIN), $session, $second['body']['passkeyId']);
        $this->assertSame(401, $response['headers']['status-code']);

        // Relying party changes invalidate outstanding challenges
        $challenge = $start($session);
        $response = $this->client->call(Client::METHOD_DELETE, '/project/platforms/' . $platformId, $this->getServerHeaders($project));
        $this->assertSame(204, $response['headers']['status-code']);
        $response = $verify($challenge, (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN), $session);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testConcurrentVerificationSucceedsOnce(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $credential = (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN);

        $statuses = $this->parallel(\array_fill(0, 5, [
            'method' => 'PUT',
            'path' => '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification',
            'headers' => $this->getSessionHeaders($project, $session),
            'body' => ['credential' => $credential],
        ]));

        $this->assertCount(1, \array_filter($statuses, fn (int $status) => $status === 200), \json_encode($statuses));
    }

    public function testConcurrentPasskeyTokenExchangeCreatesOneSession(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(201, $token['headers']['status-code']);

        $statuses = $this->parallel(\array_fill(0, 5, [
            'method' => 'POST',
            'path' => '/account/sessions/token',
            'headers' => $this->getGuestHeaders($project),
            'body' => ['tokenId' => $token['body']['userId'], 'secret' => $token['body']['secret']],
        ]));

        $this->assertCount(1, \array_filter($statuses, fn (int $status) => $status === 201), \json_encode($statuses));

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/sessions', $this->getServerHeaders($project));
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertCount(1, \array_filter($sessions['body']['sessions'], fn (array $session) => $session['provider'] === 'passkey'));
    }

    public function testSignInFailures(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        // Replaying a consumed challenge
        $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $credential = $authenticator->authenticate($challenge['body']['publicKey'], self::ORIGIN);
        $first = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $credential,
        ]);
        $this->assertSame(201, $first['headers']['status-code']);
        $second = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $credential,
        ]);
        $this->assertSame(401, $second['headers']['status-code']);
        $this->assertSame('user_invalid_token', $second['body']['type']);

        // Wrong origin, wrong RP ID, cross-origin iframe, missing user verification
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, origin: 'http://127.0.0.1:3000')['headers']['status-code']);
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, rpId: 'example.com')['headers']['status-code']);
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, crossOrigin: true)['headers']['status-code']);
        $authenticator->userVerified = false;
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
        $authenticator->userVerified = true;

        // Signature from a different key for the same credential ID
        $impostor = new Authenticator();
        $impostor->credentialId = $authenticator->credentialId;
        $impostor->userHandle = $authenticator->userHandle;
        $impostor->counter = 100;
        $this->assertSame(401, $this->signInWithPasskey($project, $impostor)['headers']['status-code']);

        // Unknown credential
        $stranger = new Authenticator();
        $stranger->userHandle = $authenticator->userHandle;
        $response = $this->signInWithPasskey($project, $stranger);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $response['body']['type']);

        // Challenges from another project
        $otherProject = $this->getProject(true);
        $this->configurePasskeys($otherProject);
        $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($otherProject));
        $response = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $authenticator->authenticate($challenge['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(401, $response['headers']['status-code']);

        // Blocked users
        $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/status', $this->getServerHeaders($project), [
            'status' => false,
        ]);
        $response = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('user_blocked', $response['body']['type']);
        $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/status', $this->getServerHeaders($project), [
            'status' => true,
        ]);

        // Still works after all of the above
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testDeviceBoundCounter(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session, new Authenticator(backupEligible: false));

        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);

        // A device-bound authenticator whose counter goes backwards may be cloned
        $authenticator->counter = 0;
        $response = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(401, $response['headers']['status-code']);

        // Backup eligibility cannot change after registration
        $authenticator->counter = 10;
        $authenticator->backupEligible = true;
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testConcurrentSignInsCannotReuseDeviceBoundCounter(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session, new Authenticator(backupEligible: false));

        // Different challenges, same credential, every assertion claiming counter 1
        $requests = [];
        for ($i = 0; $i < 5; $i++) {
            $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
            $authenticator->counter = 0;
            $requests[] = [
                'method' => 'PUT',
                'path' => '/account/tokens/passkey',
                'headers' => $this->getGuestHeaders($project),
                'body' => [
                    'challengeId' => $challenge['body']['$id'],
                    'credential' => $authenticator->authenticate($challenge['body']['publicKey'], self::ORIGIN),
                ],
            ];
        }

        $statuses = $this->parallel($requests);
        $this->assertCount(1, \array_filter($statuses, fn (int $status) => $status === 201), \json_encode($statuses));

        // The stored counter did not regress: counter 1 is still rejected sequentially
        $authenticator->counter = 0;
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testSyncedPasskeyCounter(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        // Synced passkeys report non-increasing counters across devices
        $authenticator->counter = 5;
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
        $authenticator->counter = 1;
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testTogglePasskeysOff(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(201, $challenge['headers']['status-code']);

        $this->enablePasskeys($project, false);

        // New ceremonies are blocked
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(501, $response['headers']['status-code']);

        // Challenges issued before may still complete until they expire
        $response = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $authenticator->authenticate($challenge['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        // Existing passkeys can still be listed and removed
        $list = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(1, $list['body']['total']);
    }

    public function testRelyingPartyLockedByPasskeys(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);

        // A registration in progress locks it too: it could complete right after the change
        $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $this->registerPasskey($project, $session);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        // Setting the same relying party ID again is not a change
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'localhost',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
    }

    public function testOriginsFromWebPlatforms(): void
    {
        $project = $this->getProject(true);
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->enablePasskeys($project, true);

        /**
         * Test for FAILURE
         */
        // No web platform on the relying party ID yet, so passkeys still fail closed
        $this->createWebPlatform($project, 'other.dev');
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $this->createWebPlatform($project, 'app.example.com');
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers);
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertSame('example.com', $challenge['body']['publicKey']['rp']['id']);

        $authenticator = new Authenticator();
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $headers, [
            'credential' => $authenticator->register($challenge['body']['publicKey'], 'https://app.example.com'),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $token = $this->signInWithPasskey($project, $authenticator, 'https://app.example.com');
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame($user['$id'], $token['body']['userId']);

        /**
         * Test for FAILURE
         */
        // Only the platforms' own origins: not other subdomains, ports, schemes or domains
        foreach (['https://eu.example.com', 'https://app.example.com:8443', 'http://app.example.com', 'https://other.dev'] as $origin) {
            $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, $origin)['headers']['status-code'], $origin);
        }

        /**
         * Test for SUCCESS
         */
        // A wildcard platform covers its subdomains, but not the domain itself
        $this->createWebPlatform($project, '*.example.com');
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator, 'https://eu.example.com')['headers']['status-code']);

        /**
         * Test for FAILURE
         */

        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, 'https://example.com')['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        // Apple apps sign in from the relying party ID itself
        $response = $this->client->call(Client::METHOD_POST, '/project/platforms/apple', $this->getServerHeaders($project), [
            'platformId' => Id::unique(),
            'name' => 'iOS',
            'bundleIdentifier' => 'com.example.app',
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator, 'https://example.com')['headers']['status-code']);
    }

    public function testAndroidAppSignIn(): void
    {
        $project = $this->getProject(true);
        $this->createWebPlatform($project, 'example.com');
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->enablePasskeys($project, true);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);

        $release = 'android:apk-key-hash:FG3pg8VzBlDY7rmVLzT8ZBagg0LmHb6oigSWsj_PROU';
        $debug = 'android:apk-key-hash:-vr6-vr6-vr6-vr6-vr6-vr6-vr6-vr6-vr6-vr6-vo';

        /**
         * Test for FAILURE
         */
        // An Android app without fingerprints cannot use passkeys
        $platform = $this->client->call(Client::METHOD_POST, '/project/platforms/android', $this->getServerHeaders($project), [
            'platformId' => Id::unique(),
            'name' => 'Android',
            'applicationId' => 'com.example.app',
        ]);
        $this->assertSame(201, $platform['headers']['status-code'], \json_encode($platform['body']));

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers);
        $authenticator = new Authenticator();
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $headers, [
            'credential' => $authenticator->register($challenge['body']['publicKey'], $release),
        ]);
        $this->assertSame(401, $response['headers']['status-code'], \json_encode($response['body']));

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PUT, '/project/platforms/android/' . $platform['body']['$id'], $this->getServerHeaders($project), [
            'name' => 'Android',
            'applicationId' => 'com.example.app',
            'fingerprints' => [
                '14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5',
                \implode(':', \array_fill(0, 32, 'FA')),
            ],
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $this->getServerHeaders($project));
        $this->assertSame([$release, $debug, 'https://example.com'], $response['body']['origins']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers);
        $this->assertSame('example.com', $challenge['body']['publicKey']['rp']['id']);
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $headers, [
            'credential' => $authenticator->register($challenge['body']['publicKey'], $release),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        // A passkey made in the app also works on the website and in a build signed with the other key
        foreach ([$release, $debug, 'https://example.com'] as $origin) {
            $token = $this->signInWithPasskey($project, $authenticator, $origin);
            $this->assertSame(201, $token['headers']['status-code'], $origin);
            $this->assertSame($user['$id'], $token['body']['userId']);
        }

        /**
         * Test for FAILURE
         */
        // Another signing key or a malformed hash
        foreach (['android:apk-key-hash:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA', 'android:apk-key-hash:' . \substr($release, 21, 20), 'android:apk-key-hash:*'] as $origin) {
            $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, $origin)['headers']['status-code'], $origin);
        }
    }

    public function testLocalhostWebPlatformNeedsNoPolicy(): void
    {
        $project = $this->getProject(true);
        $this->enablePasskeys($project, true);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $platform = $this->createWebPlatform($project, 'localhost');
        [$user, $session] = $this->createPasskeyUserWithSession($project);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertSame('localhost', $challenge['body']['publicKey']['rp']['id']);

        // Any port on localhost, as development servers pick their own
        $authenticator = new Authenticator();
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $this->getSessionHeaders($project, $session), [
            'credential' => $authenticator->register($challenge['body']['publicKey'], 'http://localhost:5173'),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $token = $this->signInWithPasskey($project, $authenticator, 'http://localhost:3000');
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame($user['$id'], $token['body']['userId']);

        // The policy is untouched, so the production relying party can still be chosen later
        $response = $this->client->call(Client::METHOD_GET, '/project/policies/passkey', $this->getServerHeaders($project));
        $this->assertSame('', $response['body']['rpId']);

        /**
         * Test for FAILURE
         */
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator, 'http://evil.localhost:3000')['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/platforms/' . $platform, $this->getServerHeaders($project));
        $this->assertSame(204, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(501, $response['headers']['status-code']);
    }

    public function testLocalhostBesideProductionDomain(): void
    {
        $project = $this->getProject(true);
        $this->createWebPlatform($project, 'localhost');
        $this->createWebPlatform($project, 'example.com');
        $this->enablePasskeys($project, true);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        /**
         * Test for SUCCESS
         */
        // Local passkeys do not lock the relying party ID before it is first chosen
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'example.com',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $local = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(201, $local['headers']['status-code']);
        $this->assertSame('localhost', $local['body']['publicKey']['rpId']);

        $production = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', \array_merge($this->getGuestHeaders($project), [
            'origin' => 'https://example.com',
        ]));
        $this->assertSame(201, $production['headers']['status-code']);
        $this->assertSame('example.com', $production['body']['publicKey']['rpId']);

        // Server-side requests carry no origin and use the production relying party
        $headers = $this->getGuestHeaders($project);
        unset($headers['origin']);
        $server = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $headers);
        $this->assertSame(201, $server['headers']['status-code']);
        $this->assertSame('example.com', $server['body']['publicKey']['rpId']);

        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame($user['$id'], $token['body']['userId']);
    }

    public function testPasskeyLimit(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);

        for ($i = 0; $i < 10; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
            $this->assertSame(201, $response['headers']['status-code']);
        }

        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('user_passkey_limit_exceeded', $response['body']['type']);
    }

    public function testListPasskeys(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [, $otherSession] = $this->createPasskeyUserWithSession($project);
        $authenticators = [];
        for ($i = 0; $i < 3; $i++) {
            $authenticators[] = $this->registerPasskey($project, $session);
        }
        $this->registerPasskey($project, $otherSession);
        $headers = $this->getSessionHeaders($project, $session);

        /**
         * Test for SUCCESS
         */
        $all = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString()],
        ]);
        $this->assertSame(200, $all['headers']['status-code']);
        $this->assertSame(3, $all['body']['total']);
        $ids = \array_column($all['body']['passkeys'], '$id');

        $page = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString(), Query::limit(1)->toString()],
        ]);
        $this->assertSame([$ids[0]], \array_column($page['body']['passkeys'], '$id'));
        $this->assertSame(3, $page['body']['total']);

        $next = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::orderAsc('$createdAt')->toString(), Query::cursorAfter(new Document(['$id' => $ids[0]]))->toString(), Query::limit(1)->toString()],
        ]);
        $this->assertSame([$ids[1]], \array_column($next['body']['passkeys'], '$id'));

        $filtered = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::equal('$id', [$ids[2]])->toString()],
        ]);
        $this->assertSame([$ids[2]], \array_column($filtered['body']['passkeys'], '$id'));
        $this->assertSame(1, $filtered['body']['total']);

        $renamed = $this->client->call(Client::METHOD_PATCH, '/account/passkeys/' . $ids[0], $headers, [
            'name' => 'MacBook',
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $byName = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::equal('name', ['MacBook'])->toString()],
        ]);
        $this->assertSame(200, $byName['headers']['status-code']);
        $this->assertSame([$ids[0]], \array_column($byName['body']['passkeys'], '$id'));

        // Passkeys are listed in creation order, so the second authenticator signs in with the second passkey
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticators[1])['headers']['status-code']);
        $used = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::isNotNull('accessedAt')->toString(), Query::orderDesc('accessedAt')->toString()],
        ]);
        $this->assertSame(200, $used['headers']['status-code']);
        $this->assertSame([$ids[1]], \array_column($used['body']['passkeys'], '$id'));

        $withoutTotal = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'total' => false,
        ]);
        $this->assertSame(0, $withoutTotal['body']['total']);
        $this->assertCount(3, $withoutTotal['body']['passkeys']);

        $admin = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project), [
            'queries' => [Query::limit(2)->toString()],
        ]);
        $this->assertSame(200, $admin['headers']['status-code']);
        $this->assertCount(2, $admin['body']['passkeys']);
        $this->assertSame(3, $admin['body']['total']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::equal('identifier', ['0000'])->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);

        $foreign = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $otherSession));
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => $foreign['body']['passkeys'][0]['$id']]))->toString()],
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $response['body']['type']);
    }

    public function testGetPasskey(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [$other, $otherSession] = $this->createPasskeyUserWithSession($project);
        $this->registerPasskey($project, $session);
        $this->registerPasskey($project, $otherSession);
        $headers = $this->getSessionHeaders($project, $session);

        $list = $this->client->call(Client::METHOD_GET, '/account/passkeys', $headers);
        $passkeyId = $list['body']['passkeys'][0]['$id'];
        $foreign = $this->client->call(Client::METHOD_GET, '/account/passkeys', $this->getSessionHeaders($project, $otherSession));
        $foreignId = $foreign['body']['passkeys'][0]['$id'];
        $pending = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers);
        $this->assertSame(201, $pending['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($list['body']['passkeys'][0], $response['body']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys/' . $passkeyId, $this->getServerHeaders($project));
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($passkeyId, $response['body']['$id']);

        /**
         * Test for FAILURE
         */
        foreach ([$foreignId, $pending['body']['passkeyId'], 'unknown'] as $id) {
            $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $id, $headers);
            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame('user_passkey_not_found', $response['body']['type']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $this->getGuestHeaders($project));
        $this->assertSame(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $other['$id'] . '/passkeys/' . $passkeyId, $this->getServerHeaders($project));
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_passkey_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/passkeys/' . $passkeyId, $this->getServerHeaders($project));
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys/' . $passkeyId, $this->getGuestHeaders($project));
        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCustomPasskeyId(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [, $otherSession] = $this->createPasskeyUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $passkeyId = 'laptop-' . \bin2hex(\random_bytes(4));

        /**
         * Test for SUCCESS
         */
        $first = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $this->assertSame(201, $first['headers']['status-code']);
        $this->assertSame($passkeyId, $first['body']['passkeyId']);

        // Restarting a pending registration with the same ID replaces it
        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertSame($passkeyId, $challenge['body']['passkeyId']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $passkeyId . '/verification', $headers, [
            'credential' => (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame($passkeyId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $headers);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project));
        $this->assertSame(1, $response['body']['total']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame('user_passkey_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $otherSession), ['passkeyId' => $passkeyId]);
        $this->assertSame(409, $response['headers']['status-code']);
        $this->assertSame('user_passkey_already_exists', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => '-invalid']);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testRestartedRegistrationRejectsOldCredential(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $passkeyId = 'restart-' . \bin2hex(\random_bytes(4));

        $first = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $second = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $this->assertSame(201, $second['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        // A credential from the replaced ceremony answers the wrong challenge
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $passkeyId . '/verification', $headers, [
            'credential' => (new Authenticator())->register($first['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        // The failed attempt used up the ceremony, so the registration starts again
        $third = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
        $this->assertSame(201, $third['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $passkeyId . '/verification', $headers, [
            'credential' => (new Authenticator())->register($third['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
    }

    public function testRestartCannotRemoveConcurrentlyVerifiedPasskey(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [, $session] = $this->createPasskeyUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);

        for ($i = 0; $i < 5; $i++) {
            $passkeyId = 'race-' . $i . '-' . \bin2hex(\random_bytes(4));
            $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers, ['passkeyId' => $passkeyId]);
            $this->assertSame(201, $challenge['headers']['status-code']);

            [$verified, $restarted] = $this->parallel([
                [
                    'method' => 'PUT',
                    'path' => '/account/passkeys/' . $passkeyId . '/verification',
                    'headers' => $headers,
                    'body' => ['credential' => (new Authenticator())->register($challenge['body']['publicKey'], self::ORIGIN)],
                ],
                [
                    'method' => 'POST',
                    'path' => '/account/passkeys',
                    'headers' => $headers,
                    'body' => ['passkeyId' => $passkeyId],
                ],
            ]);

            // Either the verification wins and the restart conflicts, or the restart wins and the verification finds nothing
            $passkey = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $headers);
            if ($verified === 200) {
                $this->assertSame(409, $restarted);
                $this->assertSame(200, $passkey['headers']['status-code']);
            } else {
                $this->assertSame(201, $restarted);
                $this->assertSame(404, $passkey['headers']['status-code']);
            }

            $this->client->call(Client::METHOD_DELETE, '/account/passkeys/' . $passkeyId, $headers);
        }
    }

    public function testPasskeySatisfiesMfa(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/mfa', $this->getServerHeaders($project), [
            'mfa' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Password alone is one factor and needs a challenge
        $password = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $user['email'],
            'password' => 'password',
        ]);
        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $password['cookies']['a_session_' . $project['$id']]));
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);

        // A user-verified passkey is possession plus biometric or PIN
        $token = $this->signInWithPasskey($project, $authenticator);
        $newSession = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(201, $newSession['headers']['status-code']);
        $cookie = $newSession['cookies']['a_session_' . $project['$id']];

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $cookie));
        $this->assertSame(200, $account['headers']['status-code']);

        // Fresh enough for MFA-protected account changes
        $codes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $this->getSessionHeaders($project, $cookie));
        $this->assertSame(201, $codes['headers']['status-code']);
    }

    public function testPasskeyIsNeverLockedOutByMfa(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        // MFA on, no TOTP, and every other second factor disabled by policy
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/mfa-factors', $this->getServerHeaders($project), [
            'totp' => false,
            'email' => false,
            'phone' => false,
            'custom' => false,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/mfa', $this->getServerHeaders($project), [
            'mfa' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // A password session cannot finish MFA here: no second factor is available to it
        $password = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $user['email'],
            'password' => 'password',
        ]);
        $passwordHeaders = $this->getSessionHeaders($project, $password['cookies']['a_session_' . $project['$id']]);
        $this->assertSame('user_more_factors_required', $this->client->call(Client::METHOD_GET, '/account', $passwordHeaders)['body']['type']);
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $passwordHeaders, ['factor' => 'email']);
        $this->assertSame(501, $challenge['headers']['status-code']);

        // The passkey still gets in, without any challenge
        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(201, $token['headers']['status-code']);
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(201, $signedIn['headers']['status-code']);
        $headers = $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]);

        $this->assertSame(200, $this->client->call(Client::METHOD_GET, '/account', $headers)['headers']['status-code']);

        // MFA-protected and recent-sign-in actions work too, so the user can recover access
        $codes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $headers);
        $this->assertSame(201, $codes['headers']['status-code']);
        $another = $this->client->call(Client::METHOD_POST, '/account/passkeys', $headers);
        $this->assertSame(201, $another['headers']['status-code']);

        // Signing in with the passkey again restores a fresh session at any time
        $this->assertSame(201, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testAdminDeletePasskey(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [$other] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        $passkeys = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project));
        $passkeyId = $passkeys['body']['passkeys'][0]['$id'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getGuestHeaders($project));
        $this->assertSame(401, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $other['$id'] . '/passkeys/' . $passkeyId, $this->getServerHeaders($project));
        $this->assertSame(404, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_GET, '/users/unknown/passkeys', $this->getServerHeaders($project));
        $this->assertSame(404, $response['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'] . '/passkeys/' . $passkeyId, $this->getServerHeaders($project));
        $this->assertSame(204, $response['headers']['status-code']);

        $passkeys = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project));
        $this->assertSame(0, $passkeys['body']['total']);
        $this->assertSame(401, $this->signInWithPasskey($project, $authenticator)['headers']['status-code']);
    }

    public function testAdminUpdatePasskey(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        [$other] = $this->createPasskeyUserWithSession($project);
        $this->registerPasskey($project, $session);
        $pending = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $pending['headers']['status-code']);

        $passkeys = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/passkeys', $this->getServerHeaders($project));
        $passkeyId = $passkeys['body']['passkeys'][0]['$id'];

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/passkeys/' . $passkeyId, $this->getServerHeaders($project), [
            'name' => 'Lost phone',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Lost phone', $response['body']['name']);

        // The owner sees the new name
        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $this->getSessionHeaders($project, $session));
        $this->assertSame('Lost phone', $response['body']['name']);

        /**
         * Test for FAILURE
         */
        foreach ([[$other['$id'], $passkeyId], [$user['$id'], $pending['body']['passkeyId']], [$user['$id'], 'unknown']] as [$userId, $id]) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/passkeys/' . $id, $this->getServerHeaders($project), [
                'name' => 'Stolen',
            ]);
            $this->assertSame(404, $response['headers']['status-code']);
            $this->assertSame('user_passkey_not_found', $response['body']['type']);
        }

        $response = $this->client->call(Client::METHOD_PATCH, '/users/unknown/passkeys/' . $passkeyId, $this->getServerHeaders($project), [
            'name' => 'Stolen',
        ]);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('user_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/passkeys/' . $passkeyId, $this->getGuestHeaders($project), [
            'name' => 'Stolen',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/account/passkeys/' . $passkeyId, $this->getSessionHeaders($project, $session));
        $this->assertSame('Lost phone', $response['body']['name']);
    }

    public function testPasskeyOnlyAccount(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);

        // An anonymous account has no email, phone or password
        $anonymous = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', $this->getGuestHeaders($project));
        $this->assertSame(201, $anonymous['headers']['status-code']);
        $userId = $anonymous['body']['userId'];
        $authenticator = $this->registerPasskey($project, $anonymous['cookies']['a_session_' . $project['$id']]);

        $token = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame($userId, $token['body']['userId']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $token['body']['userId'],
            'secret' => $token['body']['secret'],
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $session['cookies']['a_session_' . $project['$id']]));
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($userId, $account['body']['$id']);
        $this->assertSame('', $account['body']['email']);

        // Unverified email accounts can register too
        [, $unverified] = $this->createPasskeyUserWithSession($project, verified: false);
        $this->registerPasskey($project, $unverified);
    }

    public function testDeletedUserCannotSignIn(): void
    {
        $project = $this->getProject(true);
        $this->configurePasskeys($project);
        [$user, $session] = $this->createPasskeyUserWithSession($project);
        $authenticator = $this->registerPasskey($project, $session);

        $response = $this->client->call(Client::METHOD_DELETE, '/users/' . $user['$id'], $this->getServerHeaders($project));
        $this->assertSame(204, $response['headers']['status-code']);

        // A new user reusing the public ID must not inherit the passkey
        $response = $this->client->call(Client::METHOD_POST, '/users', $this->getServerHeaders($project), [
            'userId' => $user['$id'],
            'email' => 'recreated.' . \uniqid() . '@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $response = $this->signInWithPasskey($project, $authenticator);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_passkey_invalid', $response['body']['type']);
    }

    /**
     * @phpstan-impure
     * @return array<string, mixed>
     */
    private function signInWithPasskey(array $project, Authenticator $authenticator, string $origin = self::ORIGIN, ?string $rpId = null, bool $crossOrigin = false): array
    {
        $challenge = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertSame('', $challenge['body']['passkeyId']);
        $this->assertSame([], $challenge['body']['publicKey']['allowCredentials']);

        return $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
            'challengeId' => $challenge['body']['$id'],
            'credential' => $authenticator->authenticate($challenge['body']['publicKey'], $origin, $rpId, $crossOrigin),
        ]);
    }

    private function registerPasskey(array $project, string $session, ?Authenticator $authenticator = null): Authenticator
    {
        $authenticator ??= new Authenticator();

        $challenge = $this->client->call(Client::METHOD_POST, '/account/passkeys', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $challenge['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PUT, '/account/passkeys/' . $challenge['body']['passkeyId'] . '/verification', $this->getSessionHeaders($project, $session), [
            'credential' => $authenticator->register($challenge['body']['publicKey'], self::ORIGIN),
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        return $authenticator;
    }

    private function configurePasskeys(array $project): string
    {
        $platformId = $this->createWebPlatform($project, 'localhost');
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/passkey', $this->getServerHeaders($project), [
            'rpId' => 'localhost',
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $this->enablePasskeys($project, true);

        return $platformId;
    }

    private function createWebPlatform(array $project, string $hostname): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/project/platforms/web', $this->getServerHeaders($project), [
            'platformId' => Id::unique(),
            'name' => $hostname,
            'hostname' => $hostname,
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));

        return $response['body']['$id'];
    }

    private function enablePasskeys(array $project, bool $enabled): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/passkey', $this->getServerHeaders($project), [
            'enabled' => $enabled,
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
    }

    /**
     * @return array{array<string, mixed>, string}
     */
    private function createPasskeyUserWithSession(array $project, bool $verified = true): array
    {
        $email = \uniqid('passkey.', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/account', $this->getGuestHeaders($project), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'Passkey User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        if ($verified) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['body']['$id'] . '/verification', $this->getServerHeaders($project), [
                'emailVerification' => true,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
        }

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        return [$user['body'], $session['cookies']['a_session_' . $project['$id']]];
    }

    /**
     * Fires requests at once to race them against each other.
     *
     * @param array<array{method: string, path: string, headers: array<string, string>, body: array<string, mixed>}> $requests
     * @return array<int>
     */
    private function parallel(array $requests): array
    {
        $multi = \curl_multi_init();
        $handles = [];
        foreach ($requests as $request) {
            $handle = \curl_init($this->client->getEndpoint() . $request['path']);
            $headers = [];
            foreach ($request['headers'] as $key => $value) {
                $headers[] = $key . ': ' . $value;
            }
            \curl_setopt_array($handle, [
                CURLOPT_CUSTOMREQUEST => $request['method'],
                CURLOPT_HTTPHEADER => $headers,
                CURLOPT_POSTFIELDS => \json_encode($request['body']),
                CURLOPT_RETURNTRANSFER => true,
            ]);
            \curl_multi_add_handle($multi, $handle);
            $handles[] = $handle;
        }

        do {
            $status = \curl_multi_exec($multi, $running);
            \curl_multi_select($multi);
        } while ($running && $status === CURLM_OK);

        $statuses = [];
        foreach ($handles as $handle) {
            $statuses[] = \curl_getinfo($handle, CURLINFO_HTTP_CODE);
            \curl_multi_remove_handle($multi, $handle);
        }
        \curl_multi_close($multi);

        return $statuses;
    }

    /**
     * @return array<string, string>
     */
    private function getServerHeaders(array $project): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
    }

    /**
     * @return array<string, string>
     */
    private function getGuestHeaders(array $project): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ];
    }

    /**
     * @return array<string, string>
     */
    private function getSessionHeaders(array $project, string $session): array
    {
        return \array_merge($this->getGuestHeaders($project), [
            'cookie' => 'a_session_' . $project['$id'] . '=' . $session,
        ]);
    }

    private const string URL = 'http://localhost/approve';

    /**
     * The browser that asks to be signed in, as the user who approves reads it.
     */
    private const string USER_AGENT = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36';

    public function testCreateQRToken(): void
    {
        $project = $this->getProject(true);

        /**
         * Test for SUCCESS
         */
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL . '?source=desktop',
        ]);

        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
        $this->assertNotEmpty($token['body']['$id']);
        $this->assertSame(64, \strlen($token['body']['secret']));
        $this->assertSame(self::URL . '?source=desktop&tokenId=' . $token['body']['$id'], $token['body']['url']);
        $this->assertSame('', $token['body']['phrase']);
        $this->assertSame('pending', $token['body']['status']);

        // The token lives for 5 minutes
        $lifetime = (new \DateTime($token['body']['expire']))->getTimestamp() - \time();
        $this->assertGreaterThan(290, $lifetime);
        $this->assertLessThanOrEqual(300, $lifetime);

        $phrased = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
            'phrase' => true,
        ]);

        $this->assertSame(201, $phrased['headers']['status-code']);
        $this->assertNotEmpty($phrased['body']['phrase']);
        $this->assertSame(self::URL . '?tokenId=' . $phrased['body']['$id'], $phrased['body']['url']);
        $this->assertNotSame($token['body']['$id'], $phrased['body']['$id']);
        $this->assertNotSame($token['body']['secret'], $phrased['body']['secret']);

        // A mobile app is opened through the project's callback scheme, which needs no platform
        $scheme = 'appwrite-callback-' . $project['$id'];
        $app = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => $scheme . '://approve',
        ]);

        $this->assertSame(201, $app['headers']['status-code'], \json_encode($app['body']));
        $this->assertSame($scheme . '://approve?tokenId=' . $app['body']['$id'], $app['body']['url']);

        // A token ID the given URL already carries is replaced, never kept
        $replaced = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL . '?tokenId=' . $token['body']['$id'],
        ]);

        $this->assertSame(201, $replaced['headers']['status-code']);
        $this->assertSame(self::URL . '?tokenId=' . $replaced['body']['$id'], $replaced['body']['url']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $invalid = [
            'not a URL' => 'approve',
            'unregistered hostname' => 'https://evil.example.com/approve',
            'unregistered scheme' => 'mymobileapp://approve',
            'another project scheme' => 'appwrite-callback-other://approve',
            'no host or path' => $scheme . '://',
            'too long' => self::URL . '?padding=' . \str_repeat('a', 512),
        ];
        foreach ($invalid as $case => $url) {
            $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
                'url' => $url,
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $case);
            $this->assertSame('general_argument_invalid', $response['body']['type'], $case);
        }

        // Bytes that are no text are refused: stored, they would blank the details the approver decides on
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
            'content-type' => 'application/x-www-form-urlencoded',
        ]), ['url' => self::URL . "/\xFF"]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
            'phrase' => 'yes',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testApproveQRToken(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);

        // The browser shows the QR code
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
            'user-agent' => self::USER_AGENT,
        ]), [
            'url' => self::URL,
            'phrase' => true,
        ]);
        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
        $tokenId = $token['body']['$id'];
        $secret = $token['body']['secret'];
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for SUCCESS
         */
        // The signed-in device reads who is asking, and never the secret
        $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session));

        $this->assertSame(200, $details['headers']['status-code'], \json_encode($details['body']));
        $this->assertSame($tokenId, $details['body']['$id']);
        $this->assertSame('pending', $details['body']['status']);
        $this->assertSame($token['body']['phrase'], $details['body']['phrase']);
        $this->assertSame($token['body']['expire'], $details['body']['expire']);
        $this->assertSame($token['body']['url'], $details['body']['url']);
        $this->assertSame('', $details['body']['secret']);
        $this->assertNotFalse(\filter_var($details['body']['ip'], FILTER_VALIDATE_IP));
        $this->assertSame('browser', $details['body']['clientType']);
        $this->assertSame('Chrome', $details['body']['clientName']);
        $this->assertSame('Mac', $details['body']['osName']);
        $this->assertSame('desktop', $details['body']['deviceName']);
        $this->assertArrayHasKey('countryCode', $details['body']);
        $this->assertNotEmpty($details['body']['countryName']);
        $this->assertStringNotContainsString($secret, (string) \json_encode($details['body']));

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code'], \json_encode($status['body']));
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'pending', 'userId' => ''], $status['body']);

        // Nothing to exchange before the approval
        $early = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);
        $this->assertSame(401, $early['headers']['status-code']);
        $this->assertSame('user_invalid_token', $early['body']['type']);

        $approved = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
            'status' => 'approved',
        ]);

        $this->assertSame(200, $approved['headers']['status-code'], \json_encode($approved['body']));
        $this->assertSame($tokenId, $approved['body']['$id']);
        $this->assertSame('approved', $approved['body']['status']);
        $this->assertSame('', $approved['body']['secret']);
        $this->assertStringNotContainsString($secret, (string) \json_encode($approved['body']));

        // The approval is the moment a sign-in token exists, announced without its secret
        $event = 'users.' . $user['$id'] . '.tokens.' . $tokenId . '.create';
        $delivery = $this->getLastRequestForProject($project['$id'], maxAttempts: 30, probe: function (array $request) use ($event): void {
            $this->assertContains($event, \explode(',', $request['headers']['X-Appwrite-Webhook-Events'] ?? ''));
        });

        $this->assertNotEmpty($delivery, 'Missing webhook delivery for ' . $event);
        $this->assertSame($tokenId, $delivery['data']['$id']);
        $this->assertSame($user['$id'], $delivery['data']['userId']);
        $this->assertSame('', $delivery['data']['secret']);

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'approved', 'userId' => $user['$id']], $status['body']);

        $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session));
        $this->assertSame('approved', $details['body']['status']);

        // The browser exchanges the secret it kept for a session of the user who approved
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);
        $this->assertSame(['qr'], $signedIn['body']['factors']);

        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]));

        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['$id'], $account['body']['$id']);
        $this->assertSame($user['email'], $account['body']['email']);

        /**
         * Test for FAILURE
         */
        // The secret signs in once
        $again = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(401, $again['headers']['status-code']);
        $this->assertSame('user_invalid_token', $again['body']['type']);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/sessions', $this->getServerHeaders($project));
        $this->assertCount(1, \array_filter($sessions['body']['sessions'], fn (array $session) => $session['provider'] === 'qr'));
    }

    /**
     * SDKs that predate `tokenId` on create session send the account's ID, which the status carries for them.
     */
    public function testCreateSessionWithUserId(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);

        /**
         * Test for SUCCESS
         */
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $status = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), ['secret' => $secret]);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $status['body']['userId'],
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);

        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $status = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), ['secret' => $secret]);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', \array_merge($this->getGuestHeaders($project), [
            'x-appwrite-response-format' => '1.8.0',
        ]), [
            'userId' => $status['body']['userId'],
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);
        $this->assertSame('qr', $signedIn['body']['provider']);
    }

    public function testRejectQRToken(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createQRTokenUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for SUCCESS
         */
        $rejected = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
            'status' => 'rejected',
        ]);

        $this->assertSame(200, $rejected['headers']['status-code'], \json_encode($rejected['body']));
        $this->assertSame($tokenId, $rejected['body']['$id']);
        $this->assertSame('rejected', $rejected['body']['status']);
        $this->assertSame('', $rejected['body']['secret']);

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);

        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'rejected', 'userId' => ''], $status['body']);

        /**
         * Test for FAILURE
         */
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(401, $signedIn['headers']['status-code']);
        $this->assertSame('user_invalid_token', $signedIn['body']['type']);

        // The rejection is final
        foreach (['approved', 'rejected'] as $decision) {
            $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
                'status' => $decision,
            ]);

            $this->assertSame(401, $response['headers']['status-code'], $decision);
            $this->assertSame('user_invalid_token', $response['body']['type'], $decision);
        }

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame('rejected', $status['body']['status']);
    }

    /**
     * Instead of polling, the signed-out device can wait for the decision over Realtime.
     */
    public function testRealtimeDecision(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        $headers = ['origin' => 'http://localhost'];

        /**
         * Test for SUCCESS
         */
        foreach (['approved', 'rejected'] as $decision) {
            [$tokenId, $secret] = $this->createToken($project);
            [$otherTokenId] = $this->createToken($project);

            // The device shows its code and listens, as a guest
            $device = $this->getWebsocket(['qrTokens.' . $tokenId], $headers, $project['$id']);
            $connected = \json_decode($device->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));
            $this->assertSame(['qrTokens.' . $tokenId], $connected['data']['channels']);
            $this->assertNull($connected['data']['user']);

            // The same, filtered by action like any other channel
            $filtered = $this->getWebsocket(['qrTokens.' . $tokenId . '.update'], $headers, $project['$id']);
            $connected = \json_decode($filtered->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));

            // Another guest of the project, who does not know the token ID
            $bystander = $this->getWebsocket(['qrTokens', 'qrTokens.update', 'qrTokens.' . $otherTokenId, 'account'], $headers, $project['$id']);
            $connected = \json_decode($bystander->receive(), true);
            $this->assertSame('connected', $connected['type'], \json_encode($connected));

            $this->updateStatus($project, $session, $tokenId, $decision);

            $frame = $device->receive();
            $event = \json_decode($frame, true);
            $this->assertSame('event', $event['type'], $frame);
            $this->assertSame(['qrTokens.' . $tokenId, 'qrTokens.' . $tokenId . '.update'], $event['data']['channels']);
            $this->assertContains('qrTokens.' . $tokenId . '.update', $event['data']['events']);
            // Anyone who saw the code can listen too, so the event does not say who decided
            $this->assertSame(['tokenId' => $tokenId, 'status' => $decision], $event['data']['payload']);
            $this->assertStringNotContainsString($user['$id'], (string) $frame);
            $this->assertStringNotContainsString($secret, (string) $frame);

            $event = \json_decode($filtered->receive(), true);
            $this->assertSame('event', $event['type'], \json_encode($event));
            $this->assertSame(['tokenId' => $tokenId, 'status' => $decision], $event['data']['payload']);

            // The device acts on the event right away, without asking for the status
            $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
                'tokenId' => $tokenId,
                'secret' => $secret,
            ]);
            if ($decision === 'approved') {
                $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
                $this->assertSame($user['$id'], $signedIn['body']['userId']);
            } else {
                $this->assertSame(401, $signedIn['headers']['status-code']);
            }

            /**
             * Test for FAILURE
             */
            // A refused second decision is not announced
            $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $this->getSessionHeaders($project, $session), [
                'status' => 'approved',
            ]);
            $this->assertSame(401, $response['headers']['status-code']);

            foreach (['device' => $device, 'filtered' => $filtered, 'bystander' => $bystander] as $name => $client) {
                try {
                    $this->fail($name . ' received ' . $client->receive());
                } catch (TimeoutException) {
                    $client->close();
                }
            }
        }
    }

    public function testGetQRToken(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createQRTokenUserWithSession($project);
        [$tokenId] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getGuestHeaders($project));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . Id::unique(), $this->getSessionHeaders($project, $session));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // A token of another project is unknown here
        $other = $this->getProject(true);
        [, $otherSession] = $this->createQRTokenUserWithSession($other);
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($other, $otherSession));

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testGetQRTokenStatus(): void
    {
        $project = $this->getProject(true);
        [$tokenId, $secret] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        // A wrong secret and an unknown token answer alike, so the endpoint tells nobody which token IDs exist
        $wrongSecret = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project), [
            'secret' => \strrev($secret),
        ]);
        $unknownToken = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . Id::unique() . '/status', $this->getGuestHeaders($project), [
            'secret' => $secret,
        ]);

        $this->assertSame(401, $wrongSecret['headers']['status-code']);
        $this->assertSame('user_invalid_token', $wrongSecret['body']['type']);
        $this->assertSame($wrongSecret['headers']['status-code'], $unknownToken['headers']['status-code']);
        $this->assertSame($wrongSecret['body']['type'], $unknownToken['body']['type']);
        $this->assertSame($wrongSecret['body']['message'], $unknownToken['body']['message']);

        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $tokenId . '/status', $this->getGuestHeaders($project));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // The secret of one token reads no other token
        [$otherTokenId] = $this->createToken($project);
        $response = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $otherTokenId . '/status', $this->getGuestHeaders($project), [
            'secret' => $secret,
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);
    }

    public function testUpdateQRTokenStatus(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getGuestHeaders($project), [
            'status' => 'approved',
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // Only a decision is accepted: the other statuses are never set by a client
        foreach (['pending', 'expired', 'APPROVED', 'maybe', ''] as $value) {
            $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), [
                'status' => $value,
            ]);

            $this->assertSame(400, $response['headers']['status-code'], $value);
            $this->assertSame('general_argument_invalid', $response['body']['type'], $value);
        }

        $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . Id::unique() . '/status', $this->getSessionHeaders($project, $session), [
            'status' => 'approved',
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_token', $response['body']['type']);

        // None of the refused requests decided anything
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame('pending', $status['body']['status']);

        // The approval is final, for the user who approved and for everyone else
        $this->updateStatus($project, $session, $tokenId, 'approved');
        [, $otherSession] = $this->createQRTokenUserWithSession($project);

        foreach ([$session, $otherSession] as $index => $cookie) {
            foreach (['approved', 'rejected'] as $decision) {
                $response = $this->client->call(Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $cookie), [
                    'status' => $decision,
                ]);

                $this->assertSame(401, $response['headers']['status-code'], $index . ' ' . $decision);
                $this->assertSame('user_invalid_token', $response['body']['type'], $index . ' ' . $decision);
            }
        }

        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame(['tokenId' => $tokenId, 'status' => 'approved', 'userId' => $user['$id']], $status['body']);
    }

    public function testConcurrentDecisionsDecideOnce(): void
    {
        $project = $this->getProject(true);
        [$first, $firstSession] = $this->createQRTokenUserWithSession($project);
        [$second, $secondSession] = $this->createQRTokenUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        // Two users approve and one rejects, all at once
        $responses = $this->client->callConcurrently([
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $secondSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'rejected']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $secondSession), ['status' => 'approved']],
            [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $firstSession), ['status' => 'approved']],
        ]);

        $statuses = \array_map(fn (array $response) => $response['headers']['status-code'], $responses);
        $decided = \array_values(\array_filter($responses, fn (array $response) => $response['headers']['status-code'] === 200));
        $this->assertCount(1, $decided, \json_encode($statuses));
        $this->assertCount(4, \array_filter($statuses, fn (int $status) => $status === 401), \json_encode($statuses));

        // Whatever won is what everyone reads from then on
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame($decided[0]['body']['status'], $status['body']['status']);

        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        if ($status['body']['status'] === 'rejected') {
            $this->assertSame('', $status['body']['userId']);
            $this->assertSame(401, $signedIn['headers']['status-code']);

            return;
        }

        $this->assertContains($status['body']['userId'], [$first['$id'], $second['$id']]);
        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($status['body']['userId'], $signedIn['body']['userId']);
    }

    public function testConcurrentQRTokenExchangeCreatesOneSession(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');

        $responses = $this->client->callConcurrently(\array_fill(0, 5, [
            Client::METHOD_POST,
            '/account/sessions/token',
            $this->getGuestHeaders($project),
            ['tokenId' => $tokenId, 'secret' => $secret],
        ]));

        $statuses = \array_map(fn (array $response) => $response['headers']['status-code'], $responses);
        $this->assertCount(1, \array_filter($statuses, fn (int $status) => $status === 201), \json_encode($statuses));

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $user['$id'] . '/sessions', $this->getServerHeaders($project));
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertCount(1, \array_filter($sessions['body']['sessions'], fn (array $session) => $session['provider'] === 'qr'));
    }

    /**
     * The approving device already holds the second factor, so the new session does not owe the challenge again.
     */
    public function testQRTokenCarriesMfa(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $recoveryCodes = $this->enableMfa($project, $user, $session);

        [$tokenId, $secret] = $this->createToken($project);

        /**
         * Test for FAILURE
         */
        // A session that still owes its own second factor approves nothing
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $headers, ['status' => 'approved']);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $this->completeMfa($project, $session, $recoveryCodes[0]);
        $this->updateStatus($project, $session, $tokenId, 'approved');

        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr', 'mfa'], $signedIn['body']['factors']);
        $newHeaders = $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]);

        $account = $this->client->call(Client::METHOD_GET, '/account', $newHeaders);

        $this->assertSame(200, $account['headers']['status-code'], \json_encode($account['body']));
        $this->assertSame($user['$id'], $account['body']['$id']);

        /**
         * Test for FAILURE
         */
        // Nothing was verified on this device, so it cannot change how the account is protected
        $this->assertSame('', $signedIn['body']['mfaUpdatedAt']);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/mfa/recovery-codes', $newHeaders);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_challenge_required', $response['body']['type']);
    }

    /**
     * MFA is carried over only from a session that passed it, and only by a caller that holds that session.
     */
    public function testQRTokenDoesNotCarryMfa(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);

        // Approved before the user turned MFA on: the new session owes the challenge like the approving one
        [$tokenId, $secret] = $this->createToken($project);
        $this->updateStatus($project, $session, $tokenId, 'approved');
        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr'], $signedIn['body']['factors']);

        $recoveryCodes = $this->enableMfa($project, $user, $session);
        $this->assertOwesChallenge($project, $signedIn);

        // A JWT names the session without holding it
        $this->completeMfa($project, $session, $recoveryCodes[0]);
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $jwt['headers']['status-code'], \json_encode($jwt['body']));

        [$tokenId, $secret] = $this->createToken($project);
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', \array_merge($this->getGuestHeaders($project), [
            'x-appwrite-jwt' => $jwt['body']['jwt'],
        ]), ['status' => 'approved']);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $signedIn = $this->exchange($project, $tokenId, $secret);
        $this->assertSame(['qr'], $signedIn['body']['factors']);
        $this->assertOwesChallenge($project, $signedIn);

        // The challenge still settles it
        $newSession = $signedIn['cookies']['a_session_' . $project['$id']];
        $this->completeMfa($project, $newSession, $recoveryCodes[1]);
        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $newSession));

        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($user['$id'], $account['body']['$id']);
    }

    /**
     * QR tokens share a collection with MFA and passkey challenges: the ID of one is worthless to the others.
     */
    public function testOtherChallenges(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        $headers = $this->getSessionHeaders($project, $session);
        $recoveryCodes = $this->enableMfa($project, $user, $session);
        $this->completeMfa($project, $session, $recoveryCodes[0]);

        // Passkeys need a relying party, a web platform of its domain, and the method turned on
        foreach ([
            [Client::METHOD_PATCH, '/project/policies/passkey', ['rpId' => 'localhost'], 200],
            [Client::METHOD_POST, '/project/platforms/web', ['platformId' => Id::unique(), 'name' => 'localhost', 'hostname' => 'localhost'], 201],
            [Client::METHOD_PATCH, '/project/auth-methods/passkey', ['enabled' => true], 200],
        ] as [$method, $path, $params, $code]) {
            $response = $this->client->call($method, $path, $this->getServerHeaders($project), $params);
            $this->assertSame($code, $response['headers']['status-code'], \json_encode($response['body']));
        }

        [$pendingId, $pendingSecret] = $this->createToken($project);
        [$approvedId, $approvedSecret] = $this->createToken($project);
        $this->updateStatus($project, $session, $approvedId, 'approved');

        /**
         * Test for FAILURE
         */
        // A QR token completes no MFA challenge, not even one its owner approved, and no passkey sign-in
        foreach ([[$pendingId, $pendingSecret], [$approvedId, $approvedSecret]] as [$tokenId, $secret]) {
            foreach ([$secret, $recoveryCodes[1]] as $otp) {
                $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
                    'challengeId' => $tokenId,
                    'otp' => $otp,
                ]);

                $this->assertSame(401, $response['headers']['status-code']);
                $this->assertSame('user_invalid_token', $response['body']['type']);
            }

            $response = $this->client->call(Client::METHOD_PUT, '/account/tokens/passkey', $this->getGuestHeaders($project), [
                'challengeId' => $tokenId,
                'credential' => ['id' => 'AAAA', 'type' => 'public-key'],
            ]);

            $this->assertSame(401, $response['headers']['status-code']);
            $this->assertSame('user_invalid_token', $response['body']['type']);
        }

        // An MFA or a passkey challenge is no QR token: it answers like an unknown ID, for its owner too
        $mfa = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $headers, ['factor' => 'recoveryCode']);
        $this->assertSame(201, $mfa['headers']['status-code'], \json_encode($mfa['body']));
        $passkey = $this->client->call(Client::METHOD_POST, '/account/tokens/passkey', $this->getGuestHeaders($project));
        $this->assertSame(201, $passkey['headers']['status-code'], \json_encode($passkey['body']));

        foreach ([$mfa['body']['$id'], $passkey['body']['$id']] as $challengeId) {
            $path = '/account/tokens/qr/' . $challengeId;
            $responses = [
                $this->client->call(Client::METHOD_GET, $path, $headers),
                $this->client->call(Client::METHOD_GET, $path . '/status', $this->getGuestHeaders($project), ['secret' => $pendingSecret]),
                $this->client->call(Client::METHOD_PATCH, $path . '/status', $headers, ['status' => 'approved']),
                $this->client->call(Client::METHOD_PATCH, $path . '/status', $headers, ['status' => 'rejected']),
            ];

            foreach ($responses as $response) {
                $this->assertSame(401, $response['headers']['status-code']);
                $this->assertSame('user_invalid_token', $response['body']['type']);
            }
        }

        /**
         * Test for SUCCESS
         */
        // Nothing above spent or decided anything
        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $headers, [
            'challengeId' => $mfa['body']['$id'],
            'otp' => $recoveryCodes[1],
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        $this->assertSame(['qr', 'mfa'], $this->exchange($project, $approvedId, $approvedSecret)['body']['factors']);
        $this->updateStatus($project, $session, $pendingId, 'approved');
        $this->exchange($project, $pendingId, $pendingSecret);
    }

    /**
     * Anyone can send any user agent: what the token has no room for, or cannot hold, is dropped.
     */
    public function testUserAgent(): void
    {
        $project = $this->getProject(true);
        [, $session] = $this->createQRTokenUserWithSession($project);

        foreach ([self::USER_AGENT . \str_repeat(' Extra/1.0', 1400), self::USER_AGENT . " Caf\xE9/1.0"] as $userAgent) {
            $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', \array_merge($this->getGuestHeaders($project), [
                'user-agent' => $userAgent,
            ]), ['url' => self::URL]);

            $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));
            $this->assertSame('Chrome', $token['body']['clientName']);

            $details = $this->client->call(Client::METHOD_GET, '/account/tokens/qr/' . $token['body']['$id'], $this->getSessionHeaders($project, $session));

            $this->assertSame(200, $details['headers']['status-code'], \json_encode($details['body']));
            $this->assertSame('Chrome', $details['body']['clientName']);
            $this->assertSame('Mac', $details['body']['osName']);
        }
    }

    public function testToggleQRTokensOff(): void
    {
        $project = $this->getProject(true);
        [$user, $session] = $this->createQRTokenUserWithSession($project);
        [$tokenId, $secret] = $this->createToken($project);
        $statusPath = '/account/tokens/qr/' . $tokenId . '/status';

        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/qr', $this->getServerHeaders($project), [
            'enabled' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
        $methods = \array_column($response['body']['authMethods'], 'enabled', '$id');
        $this->assertFalse($methods['qr']);

        /**
         * Test for FAILURE
         */
        $requests = [
            'create' => [Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), ['url' => self::URL]],
            'status' => [Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]],
            'get' => [Client::METHOD_GET, '/account/tokens/qr/' . $tokenId, $this->getSessionHeaders($project, $session), []],
            'update' => [Client::METHOD_PATCH, $statusPath, $this->getSessionHeaders($project, $session), ['status' => 'approved']],
        ];
        foreach ($requests as $case => [$method, $path, $headers, $params]) {
            $response = $this->client->call($method, $path, $headers, $params);

            $this->assertSame(501, $response['headers']['status-code'], $case);
            $this->assertSame('user_auth_method_unsupported', $response['body']['type'], $case);
            $this->assertSame('QR code authentication is disabled for this project', $response['body']['message'], $case);
        }

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/project/auth-methods/qr', $this->getServerHeaders($project), [
            'enabled' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $methods = \array_column($response['body']['authMethods'], 'enabled', '$id');
        $this->assertTrue($methods['qr']);

        // The token created before the method was turned off was not decided meanwhile
        $status = $this->client->call(Client::METHOD_GET, $statusPath, $this->getGuestHeaders($project), ['secret' => $secret]);
        $this->assertSame(200, $status['headers']['status-code']);
        $this->assertSame('pending', $status['body']['status']);

        $this->updateStatus($project, $session, $tokenId, 'approved');
        $signedIn = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);

        $this->assertSame(201, $signedIn['headers']['status-code'], \json_encode($signedIn['body']));
        $this->assertSame($user['$id'], $signedIn['body']['userId']);

        [$newTokenId] = $this->createToken($project);
        $this->assertNotSame($tokenId, $newTokenId);
    }

    /**
     * @return array{string, string} the token ID and its secret
     */
    private function createToken(array $project): array
    {
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/qr', $this->getGuestHeaders($project), [
            'url' => self::URL,
        ]);
        $this->assertSame(201, $token['headers']['status-code'], \json_encode($token['body']));

        return [$token['body']['$id'], $token['body']['secret']];
    }

    private function updateStatus(array $project, string $session, string $tokenId, string $status): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/account/tokens/qr/' . $tokenId . '/status', $this->getSessionHeaders($project, $session), [
            'status' => $status,
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
        $this->assertSame($status, $response['body']['status']);
    }

    /**
     * @return array<string, mixed> the response that creates the session
     */
    private function exchange(array $project, string $tokenId, string $secret): array
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/token', $this->getGuestHeaders($project), [
            'tokenId' => $tokenId,
            'secret' => $secret,
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']));

        return $response;
    }

    private function assertOwesChallenge(array $project, array $signedIn): void
    {
        $account = $this->client->call(Client::METHOD_GET, '/account', $this->getSessionHeaders($project, $signedIn['cookies']['a_session_' . $project['$id']]));
        $this->assertSame(401, $account['headers']['status-code']);
        $this->assertSame('user_more_factors_required', $account['body']['type']);
    }

    /**
     * @return array<string> recovery codes, each of which completes one challenge
     */
    private function enableMfa(array $project, array $user, string $session): array
    {
        $codes = $this->client->call(Client::METHOD_POST, '/account/mfa/recovery-codes', $this->getSessionHeaders($project, $session));
        $this->assertSame(201, $codes['headers']['status-code'], \json_encode($codes['body']));

        // A verified email is a second factor the account can be asked for
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/verification', $this->getServerHeaders($project), [
            'emailVerification' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['$id'] . '/mfa', $this->getServerHeaders($project), [
            'mfa' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        return $codes['body']['recoveryCodes'];
    }

    private function completeMfa(array $project, string $session, string $recoveryCode): void
    {
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $this->getSessionHeaders($project, $session), [
            'factor' => 'recoveryCode',
        ]);
        $this->assertSame(201, $challenge['headers']['status-code'], \json_encode($challenge['body']));

        $response = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $this->getSessionHeaders($project, $session), [
            'challengeId' => $challenge['body']['$id'],
            'otp' => $recoveryCode,
        ]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));
    }

    /**
     * @return array{array<string, mixed>, string}
     */
    private function createQRTokenUserWithSession(array $project): array
    {
        $email = \uniqid('qr.', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/account', $this->getGuestHeaders($project), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
            'name' => 'QR User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->getGuestHeaders($project), [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        return [$user['body'], $session['cookies']['a_session_' . $project['$id']]];
    }

    public function testAdminModeChangesNoAccount(): void
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-mode' => 'admin',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ];

        foreach ([
            [Client::METHOD_DELETE, '/account', []],
            [Client::METHOD_PATCH, '/account/prefs', ['prefs' => ['theme' => 'dark']]],
            [Client::METHOD_PATCH, '/account/name', ['name' => 'Renamed']],
            [Client::METHOD_POST, '/account/mfa/authenticators/totp', []],
            [Client::METHOD_POST, '/account/targets/push', ['targetId' => Id::unique(), 'identifier' => 'token']],
            [Client::METHOD_POST, '/account/verifications/email', ['url' => 'http://localhost/verify']],
        ] as [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $headers, $params);
            $this->assertSame(400, $response['headers']['status-code'], $method . ' ' . $path);
            $this->assertSame(Exception::GENERAL_BAD_REQUEST, $response['body']['type'], $method . ' ' . $path);
            $this->assertSame('Admin mode is not allowed for account changes', $response['body']['message'], $method . ' ' . $path);
        }

        // An API key sent with the session changes nothing; a key alone is not signed in as a user.
        $key = \array_diff_key($headers, ['cookie' => '']) + ['x-appwrite-key' => $this->getProject()['apiKey']];
        foreach ([
            [Client::METHOD_POST, '/account/sessions/anonymous'],
            [Client::METHOD_DELETE, '/account/targets/' . Id::unique() . '/push'],
        ] as [$method, $path]) {
            $response = $this->client->call($method, $path, $key + ['x-appwrite-session' => $this->getRoot()['session']]);
            $this->assertSame(400, $response['headers']['status-code'], $method . ' ' . $path);
            $this->assertSame('Admin mode is not allowed for account changes', $response['body']['message'], $method . ' ' . $path);
        }

        $response = $this->client->call(Client::METHOD_DELETE, '/account/targets/' . Id::unique() . '/push', $key);
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame(Exception::USER_TARGET_NOT_FOUND, $response['body']['type']);

        $response = $this->client->call(Client::METHOD_POST, '/account', $key, [
            'userId' => Id::unique(),
            'email' => \uniqid() . 'admin.mode@localhost.test',
            'password' => 'password',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        foreach (['/account/jwts', '/account/devices'] as $path) {
            $response = $this->client->call(Client::METHOD_POST, $path, $headers);
            $this->assertSame(201, $response['headers']['status-code'], $path);
        }

        $response = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($this->getRoot()['$id'], $response['body']['$id']);
        $this->assertSame($this->getRoot()['name'], $response['body']['name']);

        $response = $this->client->call(Client::METHOD_HEAD, '/account', $headers);
        $this->assertSame(200, $response['headers']['status-code']);
    }
}
