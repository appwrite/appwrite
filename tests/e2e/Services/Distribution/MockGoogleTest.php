<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectNone;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideNone;
use Utopia\Distribution\JWT;
use Utopia\Distribution\Store;

final class MockGoogleTest extends Scope
{
    use ProjectNone;
    use SideNone;

    private const string PREFIX = '/mock/distribution/google';
    private const string APPLICATIONS = self::PREFIX . '/androidpublisher/v3/applications';

    public function testCreateToken(): void
    {
        $account = $this->seedServiceAccount();

        /**
         * Test for SUCCESS
         */
        $token = $this->requestToken($this->assertion($account));

        $this->assertSame(200, $token['headers']['status-code']);
        $this->assertSame('Bearer', $token['body']['token_type']);
        $this->assertSame(Store\Google::TOKEN_LIFETIME, $token['body']['expires_in']);
        $this->assertSame(Store\Google::SCOPE, $token['body']['scope']);
        $this->assertSame(64, \strlen($token['body']['access_token']));

        /**
         * Test for FAILURE
         */
        $other = $this->seedServiceAccount();
        $forged = $this->assertion(['email' => $account['email'], 'privateKey' => $other['privateKey']]);
        $this->assertGrantError($this->requestToken($forged), 'Invalid JWT Signature.');

        $unknown = $this->assertion(['email' => 'unknown' . \uniqid() . '@appwrite-test.iam.gserviceaccount.com', 'privateKey' => $account['privateKey']]);
        $this->assertGrantError($this->requestToken($unknown), 'Invalid JWT Signature.');

        $this->assertGrantError($this->requestToken('not-a-jwt'), 'Invalid JWT Signature.');

        $audience = $this->assertion($account, ['aud' => 'https://example.com/token']);
        $this->assertGrantError($this->requestToken($audience), 'Invalid JWT: Failed audience check.');

        $scope = $this->assertion($account, ['scope' => 'https://www.googleapis.com/auth/cloud-platform']);
        $this->assertGrantError($this->requestToken($scope), 'Invalid JWT: Missing required scope.');

        $expired = $this->requestToken($this->assertion($account, ['iat' => \time() - 7200, 'exp' => \time() - 3600]));
        $this->assertSame(400, $expired['headers']['status-code']);
        $this->assertStringStartsWith('Invalid JWT: Token must be a short-lived token', $expired['body']['error_description']);

        $lasting = $this->requestToken($this->assertion($account, ['iat' => \time(), 'exp' => \time() + Store\Google::TOKEN_LIFETIME + 60]));
        $this->assertSame(400, $lasting['headers']['status-code']);
        $this->assertStringStartsWith('Invalid JWT: Token must be a short-lived token', $lasting['body']['error_description']);

        $grant = $this->requestToken($this->assertion($account), 'client_credentials');
        $this->assertSame(400, $grant['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $grant['body']['type']);
    }

    public function testCreateServiceAccount(): void
    {
        /**
         * Test for FAILURE
         */
        $invalid = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/service-accounts', $this->mockHeaders(), [
            'email' => 'sa' . \uniqid() . '@appwrite-test.iam.gserviceaccount.com',
            'publicKey' => 'not a key',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_mock', $invalid['body']['type']);

        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        $this->assertNotFalse($key);

        $elliptic = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/service-accounts', $this->mockHeaders(), [
            'email' => 'sa' . \uniqid() . '@appwrite-test.iam.gserviceaccount.com',
            'publicKey' => \openssl_pkey_get_details($key)['key'],
        ]);
        $this->assertSame(400, $elliptic['headers']['status-code']);
        $this->assertSame('general_mock', $elliptic['body']['type']);

        $email = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/service-accounts', $this->mockHeaders(), [
            'email' => 'not-an-email',
            'publicKey' => $this->seedServiceAccount()['publicKey'],
        ]);
        $this->assertSame(400, $email['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $email['body']['type']);
    }

    public function testCreateApplication(): void
    {
        $packageName = 'io.appwrite.mock.' . \uniqid();
        $first = $this->seedServiceAccount();
        $second = $this->seedServiceAccount();

        /**
         * Test for SUCCESS
         */
        $seeded = $this->seedApplication($packageName, [$first['email']]);
        $this->assertSame(201, $seeded['headers']['status-code']);
        $this->assertSame($packageName, $seeded['body']['packageName']);
        $this->assertSame([$first['email']], $seeded['body']['emails']);
        $this->assertSame(['production', 'beta', 'alpha', 'internal'], \array_column($seeded['body']['tracks'], 'track'));

        $merged = $this->seedApplication($packageName, [$second['email']]);
        $this->assertSame(201, $merged['headers']['status-code']);
        $this->assertSame([$first['email'], $second['email']], $merged['body']['emails']);
        $this->assertSame(['production', 'beta', 'alpha', 'internal'], \array_column($merged['body']['tracks'], 'track'));

        $replaced = $this->seedApplication($packageName, [], [['track' => 'internal', 'releases' => [['versionCodes' => ['7'], 'status' => 'completed']]]]);
        $this->assertSame(201, $replaced['headers']['status-code']);
        $this->assertSame(['internal'], \array_column($replaced['body']['tracks'], 'track'));
        $this->assertSame(['7'], $replaced['body']['tracks'][0]['releases'][0]['versionCodes']);

        /**
         * Test for FAILURE
         */
        $unnamed = $this->seedApplication($packageName, [], [['releases' => []]]);
        $this->assertSame(400, $unnamed['headers']['status-code']);
        $this->assertSame('general_mock', $unnamed['body']['type']);

        $keyed = $this->seedApplication($packageName, [], ['production' => ['releases' => []]]);
        $this->assertSame(400, $keyed['headers']['status-code']);
        $this->assertSame('general_mock', $keyed['body']['type']);
    }

    public function testEdits(): void
    {
        $packageName = 'io.appwrite.mock.' . \uniqid();
        $account = $this->seedServiceAccount();
        $this->assertSame(201, $this->seedApplication($packageName, [$account['email']])['headers']['status-code']);
        $headers = $this->bearer($this->accessToken($account));
        $edits = self::APPLICATIONS . '/' . $packageName . '/edits';

        /**
         * Test for SUCCESS
         */
        $edit = $this->client->call(Client::METHOD_POST, $edits, $headers);
        $this->assertSame(200, $edit['headers']['status-code']);
        $this->assertNotEmpty($edit['body']['id']);
        $this->assertGreaterThan(\time(), (int) $edit['body']['expiryTimeSeconds']);
        $editId = $edit['body']['id'];

        $fetched = $this->client->call(Client::METHOD_GET, $edits . '/' . $editId, $headers);
        $this->assertSame(200, $fetched['headers']['status-code']);
        $this->assertSame($edit['body'], $fetched['body']);

        $validated = $this->client->call(Client::METHOD_POST, $edits . '/' . $editId . ':validate', $headers);
        $this->assertSame(200, $validated['headers']['status-code']);
        $this->assertSame($editId, $validated['body']['id']);

        $tracks = $this->client->call(Client::METHOD_GET, $edits . '/' . $editId . '/tracks', $headers);
        $this->assertSame(200, $tracks['headers']['status-code']);
        $this->assertSame('androidpublisher#tracksListResponse', $tracks['body']['kind']);
        $this->assertSame(['production', 'beta', 'alpha', 'internal'], \array_column($tracks['body']['tracks'], 'track'));

        $deleted = $this->client->call(Client::METHOD_DELETE, $edits . '/' . $editId, $headers);
        $this->assertSame(204, $deleted['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertStoreError($this->client->call(Client::METHOD_GET, $edits . '/' . $editId, $headers), 404, 'editNotFound');

        $first = $this->client->call(Client::METHOD_POST, $edits, $headers);
        $second = $this->client->call(Client::METHOD_POST, $edits, $headers);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertStoreError($this->client->call(Client::METHOD_GET, $edits . '/' . $first['body']['id'], $headers), 404, 'editNotFound');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, $edits . '/unknown', $headers), 404, 'editNotFound');
        $this->assertStoreError($this->client->call(Client::METHOD_POST, $edits . '/' . $second['body']['id'] . ':unknown', $headers), 404, 'notFound');

        $this->assertStoreError($this->client->call(Client::METHOD_POST, $edits), 401, 'authError');
        $this->assertStoreError($this->client->call(Client::METHOD_POST, $edits, $this->bearer('unknown')), 401, 'authError');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, $edits . '/' . $second['body']['id'] . '/tracks', $this->bearer('unknown')), 401, 'authError');

        $this->assertStoreError($this->client->call(Client::METHOD_POST, self::APPLICATIONS . '/io.appwrite.mock.unknown' . \uniqid() . '/edits', $headers), 404, 'applicationNotFound');

        $stranger = $this->bearer($this->accessToken($this->seedServiceAccount()));
        $this->assertStoreError($this->client->call(Client::METHOD_POST, $edits, $stranger), 403, 'forbidden');
        $this->assertStoreError($this->client->call(Client::METHOD_DELETE, $edits . '/' . $second['body']['id'], $stranger), 403, 'forbidden');
    }

    /**
     * @return array{email: string, privateKey: string, publicKey: string}
     */
    private function seedServiceAccount(): array
    {
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($key);
        $this->assertTrue(\openssl_pkey_export($key, $privateKey));

        $email = 'sa' . \uniqid() . '@appwrite-test.iam.gserviceaccount.com';
        $publicKey = \openssl_pkey_get_details($key)['key'];

        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/service-accounts', $this->mockHeaders(), [
            'email' => $email,
            'publicKey' => $publicKey,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code'], 'Seeding a Google service account requires _APP_ENV=development.');
        $this->assertSame($email, $seeded['body']['email']);

        return ['email' => $email, 'privateKey' => $privateKey, 'publicKey' => $publicKey];
    }

    /**
     * @param list<string> $emails
     * @param array<mixed> $tracks
     * @return array<string, mixed>
     */
    private function seedApplication(string $packageName, array $emails, array $tracks = []): array
    {
        return $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/applications', $this->mockHeaders(), [
            'packageName' => $packageName,
            'emails' => $emails,
            'tracks' => $tracks,
        ]);
    }

    /**
     * @param array{email: string, privateKey: string} $account
     * @param array<string, mixed> $claims
     */
    private function assertion(array $account, array $claims = []): string
    {
        $issued = \time();

        return (new JWT($account['privateKey'], JWT::RS256))->encode(\array_merge([
            'iss' => $account['email'],
            'scope' => Store\Google::SCOPE,
            'aud' => Store\Google::TOKEN,
            'iat' => $issued,
            'exp' => $issued + Store\Google::TOKEN_LIFETIME,
        ], $claims));
    }

    /**
     * @return array<string, mixed>
     */
    private function requestToken(string $assertion, string $grant = Store\Google::GRANT): array
    {
        return $this->client->call(Client::METHOD_POST, self::PREFIX . '/token', [
            'content-type' => 'application/x-www-form-urlencoded',
        ], [
            'grant_type' => $grant,
            'assertion' => $assertion,
        ]);
    }

    /**
     * @param array{email: string, privateKey: string} $account
     */
    private function accessToken(array $account): string
    {
        $token = $this->requestToken($this->assertion($account));
        $this->assertSame(200, $token['headers']['status-code']);

        return $token['body']['access_token'];
    }

    /**
     * @param array<string, mixed> $response
     */
    private function assertGrantError(array $response, string $description): void
    {
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('invalid_grant', $response['body']['error']);
        $this->assertSame($description, $response['body']['error_description']);
    }

    /**
     * @param array<string, mixed> $response
     */
    private function assertStoreError(array $response, int $code, string $reason): void
    {
        $this->assertSame($code, $response['headers']['status-code']);
        $this->assertSame($code, $response['body']['error']['code']);
        $this->assertSame($reason, $response['body']['error']['errors'][0]['reason']);
    }

    /**
     * @return array<string, string>
     */
    private function bearer(string $token): array
    {
        return [
            'content-type' => 'application/json',
            'authorization' => 'Bearer ' . $token,
        ];
    }

    /**
     * @return array<string, string>
     */
    private function mockHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ];
    }
}
