<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectNone;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideNone;
use Utopia\Distribution\JWT;
use Utopia\Distribution\Store;

final class MockAppleTest extends Scope
{
    use ProjectNone;
    use SideNone;

    private const string PREFIX = '/mock/distribution/apple';

    public function testListApps(): void
    {
        $key = $this->seedKey();
        $bundleId = 'io.appwrite.mock' . \uniqid();
        $appId = $this->seedApp($key['issuerId'], $bundleId . '.app', 'Mock App');
        $widgetId = $this->seedApp($key['issuerId'], $bundleId . '.widget', 'Mock Widget');
        $this->seedApp($this->seedKey()['issuerId'], $bundleId . '.foreign', 'Foreign App');

        /**
         * Test for SUCCESS
         */
        $apps = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key)), [
            'filter' => ['bundleId' => $bundleId],
        ]);
        $this->assertSame(200, $apps['headers']['status-code']);
        $this->assertSame([$appId, $widgetId], \array_column($apps['body']['data'], 'id'));
        $this->assertSame('apps', $apps['body']['data'][0]['type']);
        $this->assertSame($bundleId . '.app', $apps['body']['data'][0]['attributes']['bundleId']);
        $this->assertSame('Mock App', $apps['body']['data'][0]['attributes']['name']);
        $this->assertSame($bundleId . '.app', $apps['body']['data'][0]['attributes']['sku']);
        $this->assertSame('en-US', $apps['body']['data'][0]['attributes']['primaryLocale']);
        $this->assertStringContainsString('/v1/apps', (string) $apps['body']['links']['self']);
        $this->assertStringStartsWith('user-hour-lim:3500;user-hour-rem:', $apps['headers']['x-rate-limit']);

        $sparse = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key)), [
            'filter' => ['bundleId' => $bundleId . '.widget,' . $bundleId . '.missing'],
            'fields' => ['apps' => 'name'],
        ]);
        $this->assertSame(200, $sparse['headers']['status-code']);
        $this->assertSame([$widgetId], \array_column($sparse['body']['data'], 'id'));
        $this->assertSame(['name' => 'Mock Widget'], $sparse['body']['data'][0]['attributes']);

        $limited = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key)), [
            'filter' => ['bundleId' => $bundleId],
            'limit' => 1,
        ]);
        $this->assertSame(200, $limited['headers']['status-code']);
        $this->assertSame([$appId], \array_column($limited['body']['data'], 'id'));

        /**
         * Test for FAILURE
         */
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', [
            'content-type' => 'application/json',
        ]), 401, 'NOT_AUTHORIZED');

        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer('not.a.token')), 401, 'NOT_AUTHORIZED');

        $unknown = ['keyId' => 'UNKNOWN' . \strtoupper(\bin2hex(\random_bytes(2))), 'issuerId' => $key['issuerId'], 'privateKey' => $key['privateKey']];
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($unknown))), 401, 'NOT_AUTHORIZED');

        $forged = ['keyId' => $key['keyId'], 'issuerId' => $key['issuerId'], 'privateKey' => $this->seedKey()['privateKey']];
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($forged))), 401, 'NOT_AUTHORIZED');

        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key, ['aud' => 'appstoreconnect-v2']))), 401, 'NOT_AUTHORIZED');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key, ['iss' => 'another-issuer']))), 401, 'NOT_AUTHORIZED');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key, ['iat' => \time() - 3600, 'exp' => \time() - 2400]))), 401, 'NOT_AUTHORIZED');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key, ['exp' => \time() + Store\Apple::TOKEN_LIFETIME + 120]))), 401, 'NOT_AUTHORIZED');

        $unsigned = $this->seedKey(agreements: false);
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($unsigned))), 403, 'FORBIDDEN.REQUIRED_AGREEMENTS_MISSING_OR_EXPIRED');

        $invalid = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps', $this->bearer($this->token($key)), [
            'filter' => ['bundleId' => [$bundleId]],
        ]);
        $this->assertStoreError($invalid, 400, 'PARAMETER_ERROR.INVALID');
        $this->assertSame('filter[bundleId]', $invalid['body']['errors'][0]['source']['parameter']);
    }

    public function testListBuilds(): void
    {
        $key = $this->seedKey();
        $appId = $this->seedApp($key['issuerId'], 'io.appwrite.mock' . \uniqid(), 'Mock App');
        $older = $this->seedBuild($appId, '1', '2024-01-01T00:00:00.000+00:00');
        $newer = $this->seedBuild($appId, '2', '2024-02-01T00:00:00.000+00:00');
        $foreignApp = $this->seedApp($this->seedKey()['issuerId'], 'io.appwrite.mock' . \uniqid(), 'Foreign App');
        $this->seedBuild($foreignApp, '1');

        /**
         * Test for SUCCESS
         */
        $builds = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', $this->bearer($this->token($key)), [
            'filter' => ['app' => $appId],
        ]);
        $this->assertSame(200, $builds['headers']['status-code']);
        $this->assertSame([$newer, $older], \array_column($builds['body']['data'], 'id'));
        $this->assertSame('builds', $builds['body']['data'][0]['type']);
        $this->assertSame('2', $builds['body']['data'][0]['attributes']['version']);
        $this->assertSame('VALID', $builds['body']['data'][0]['attributes']['processingState']);

        $ascending = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', $this->bearer($this->token($key)), [
            'filter' => ['app' => $appId],
            'sort' => 'uploadedDate',
            'fields' => ['builds' => 'version'],
            'limit' => 1,
        ]);
        $this->assertSame(200, $ascending['headers']['status-code']);
        $this->assertSame([$older], \array_column($ascending['body']['data'], 'id'));
        $this->assertSame(['version' => '1'], $ascending['body']['data'][0]['attributes']);

        $foreign = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', $this->bearer($this->token($key)), [
            'filter' => ['app' => $foreignApp],
        ]);
        $this->assertSame(200, $foreign['headers']['status-code']);
        $this->assertSame([], $foreign['body']['data']);

        /**
         * Test for FAILURE
         */
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', [
            'content-type' => 'application/json',
        ], [
            'filter' => ['app' => $appId],
        ]), 401, 'NOT_AUTHORIZED');

        $required = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', $this->bearer($this->token($key)));
        $this->assertStoreError($required, 400, 'PARAMETER_ERROR.REQUIRED');
        $this->assertSame('filter[app]', $required['body']['errors'][0]['source']['parameter']);

        $sort = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds', $this->bearer($this->token($key)), [
            'filter' => ['app' => $appId],
            'sort' => 'version',
        ]);
        $this->assertStoreError($sort, 400, 'PARAMETER_ERROR.INVALID');
        $this->assertSame('sort', $sort['body']['errors'][0]['source']['parameter']);
    }

    public function testCreateSeeds(): void
    {
        $key = $this->seedKey();
        $bundleId = 'io.appwrite.mock' . \uniqid();
        $this->seedApp($key['issuerId'], $bundleId, 'Mock App');

        /**
         * Test for FAILURE
         */
        $rsa = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($rsa);

        $wrongKey = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/keys', $this->mockHeaders(), [
            'keyId' => 'RSA' . \strtoupper(\bin2hex(\random_bytes(3))),
            'issuerId' => $key['issuerId'],
            'publicKey' => \openssl_pkey_get_details($rsa)['key'],
        ]);
        $this->assertSame(400, $wrongKey['headers']['status-code']);
        $this->assertSame('general_mock', $wrongKey['body']['type']);

        $duplicate = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/apps', $this->mockHeaders(), [
            'issuerId' => $key['issuerId'],
            'bundleId' => $bundleId,
            'name' => 'Duplicate',
        ]);
        $this->assertSame(400, $duplicate['headers']['status-code']);
        $this->assertSame('general_mock', $duplicate['body']['type']);

        $orphan = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/builds', $this->mockHeaders(), [
            'appId' => 'unknown' . \uniqid(),
            'version' => '1',
        ]);
        $this->assertSame(400, $orphan['headers']['status-code']);
        $this->assertSame('general_mock', $orphan['body']['type']);
    }

    /**
     * @return array{keyId: string, issuerId: string, privateKey: string}
     */
    private function seedKey(bool $agreements = true): array
    {
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        $this->assertNotFalse($key);
        $this->assertTrue(\openssl_pkey_export($key, $privateKey));

        $keyId = \strtoupper(\bin2hex(\random_bytes(5)));
        $issuerId = \vsprintf('%s%s-%s-%s-%s-%s%s%s', \str_split(\bin2hex(\random_bytes(16)), 4));

        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/keys', $this->mockHeaders(), [
            'keyId' => $keyId,
            'issuerId' => $issuerId,
            'publicKey' => \openssl_pkey_get_details($key)['key'],
            'agreements' => $agreements,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code'], 'Seeding an App Store Connect key requires _APP_ENV=development.');
        $this->assertSame($keyId, $seeded['body']['data']['id']);
        $this->assertSame($agreements, $seeded['body']['data']['attributes']['agreements']);

        return ['keyId' => $keyId, 'issuerId' => $issuerId, 'privateKey' => $privateKey];
    }

    private function seedApp(string $issuerId, string $bundleId, string $name): string
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/apps', $this->mockHeaders(), [
            'issuerId' => $issuerId,
            'bundleId' => $bundleId,
            'name' => $name,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code'], 'Seeding an App Store Connect app requires _APP_ENV=development.');
        $this->assertSame($bundleId, $seeded['body']['data']['attributes']['bundleId']);

        return $seeded['body']['data']['id'];
    }

    private function seedBuild(string $appId, string $version, ?string $uploadedDate = null): string
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/builds', $this->mockHeaders(), \array_filter([
            'appId' => $appId,
            'version' => $version,
            'uploadedDate' => $uploadedDate,
        ], fn (?string $value): bool => $value !== null));
        $this->assertSame(201, $seeded['headers']['status-code'], 'Seeding an App Store Connect build requires _APP_ENV=development.');

        return $seeded['body']['data']['id'];
    }

    /**
     * @param array{keyId: string, issuerId: string, privateKey: string} $key
     * @param array<string, mixed> $claims
     */
    private function token(array $key, array $claims = []): string
    {
        $issued = \time() - 60;

        return (new JWT($key['privateKey'], JWT::ES256, $key['keyId']))->encode(\array_merge([
            'iss' => $key['issuerId'],
            'iat' => $issued,
            'exp' => $issued + Store\Apple::TOKEN_LIFETIME,
            'aud' => Store\Apple::AUDIENCE,
        ], $claims));
    }

    /**
     * @param array<string, mixed> $response
     */
    private function assertStoreError(array $response, int $status, string $code): void
    {
        $this->assertSame($status, $response['headers']['status-code']);
        $this->assertSame((string) $status, $response['body']['errors'][0]['status']);
        $this->assertSame($code, $response['body']['errors'][0]['code']);
        $this->assertNotEmpty($response['body']['errors'][0]['id']);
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
