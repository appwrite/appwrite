<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\Query;

/**
 * The video DRM provider routes: create, update, get, list and delete for each
 * provider type, and that a credential never comes back in any answer.
 *
 * A project connects one provider per type, so each test starts from none.
 */
trait ProvidersBase
{
    /** Google's published test account. */
    private const WIDEVINE_SECRET = '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9';

    private const WIDEVINE_IV = 'd58ce954203b7c9a9a9d467f59839249';

    /** A key server's address: never called by these tests, only validated. */
    private const FAIRPLAY_ENDPOINT = 'https://example.com/fairplay';

    private const FAIRPLAY_SECRET = 'a-secret-shared-with-the-fairplay-key-server';

    /**
     * @return array<string, string>
     */
    private function providerHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    private function clearProviders(): void
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders());
        $this->assertSame(200, $list['headers']['status-code']);

        foreach ($list['body']['providers'] as $provider) {
            $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $provider['$id'], $this->providerHeaders());
        }
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    private function createProvider(string $type, array $params = []): array
    {
        $defaults = match ($type) {
            'widevine' => ['signer' => 'widevine_test', 'secret' => self::WIDEVINE_SECRET, 'iv' => self::WIDEVINE_IV, 'endpoint' => 'https://license.uat.widevine.com'],
            'playready' => ['endpoint' => 'https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:base64},ckt:{type})'],
            'fairplay' => ['certificate' => \base64_encode(self::fairPlayCertificate()), 'endpoint' => self::FAIRPLAY_ENDPOINT, 'secret' => self::FAIRPLAY_SECRET],
            default => [],
        };

        return $this->client->call(Client::METHOD_POST, '/project/videos/providers/' . $type, $this->providerHeaders(), \array_merge([
            'providerId' => Id::unique(),
            'name' => \ucfirst($type),
        ], $defaults, $params));
    }

    /** A FairPlay application certificate, DER: self-signed for tests, its private key never kept. */
    private static function fairPlayCertificate(): string
    {
        return (string) \file_get_contents(__DIR__ . '/../../../resources/fairplay.cer');
    }

    /**
     * No answer may carry a credential, whatever it is asked.
     *
     * @param array<string, mixed> $response
     */
    private function assertNoSecrets(array $response): void
    {
        $body = (string) \json_encode($response['body']);

        foreach ([self::WIDEVINE_SECRET, self::WIDEVINE_IV, self::FAIRPLAY_SECRET] as $secret) {
            $this->assertStringNotContainsString($secret, $body);
        }

        $this->assertArrayNotHasKey('credentials', \is_array($response['body']) ? $response['body'] : []);
    }

    public function testCreateWidevineProvider(): void
    {
        $this->clearProviders();

        $created = $this->createProvider('widevine', ['duration' => 3600]);

        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('widevine', $created['body']['provider']);
        $this->assertSame('Widevine', $created['body']['name']);
        $this->assertTrue($created['body']['enabled']);
        $this->assertSame([
            'signer' => 'widevine_test',
            'endpoint' => 'https://license.uat.widevine.com',
            'duration' => 3600,
        ], $created['body']['options']);
        $this->assertNoSecrets($created);

        $got = $this->client->call(Client::METHOD_GET, '/project/videos/providers/' . $created['body']['$id'], $this->providerHeaders());
        $this->assertSame(200, $got['headers']['status-code']);
        $this->assertSame($created['body']['$id'], $got['body']['$id']);
        $this->assertNoSecrets($got);

        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders());
        $this->assertSame(1, $list['body']['total']);
        $this->assertNoSecrets($list);
    }

    public function testCreatePlayReadyProvider(): void
    {
        $this->clearProviders();

        $created = $this->createProvider('playready');

        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('playready', $created['body']['provider']);
        $this->assertStringContainsString('contentkey:{key:base64}', $created['body']['options']['endpoint']);
        $this->assertNoSecrets($created);
    }

    public function testCreateFairPlayProvider(): void
    {
        $this->clearProviders();

        $created = $this->createProvider('fairplay', ['duration' => 86400]);

        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('fairplay', $created['body']['provider']);
        $this->assertSame(['endpoint' => self::FAIRPLAY_ENDPOINT, 'duration' => 86400], $created['body']['options']);
        $this->assertNoSecrets($created);

        // The key server and Apple's credentials are the account holder's:
        // Appwrite takes the address and a secret to sign with, nothing else.
        $short = $this->createProvider('fairplay', ['secret' => 'short']);
        $this->assertSame(400, $short['headers']['status-code']);

        $noServer = $this->createProvider('fairplay', ['endpoint' => '']);
        $this->assertSame(400, $noServer['headers']['status-code']);
    }

    /**
     * The certificate and the secret belong to the key server they were given
     * for, so pointing the provider at another one needs both again.
     */
    public function testMovingTheFairPlayKeyServerNeedsItsCredentialsAgain(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('fairplay')['body']['$id'];
        $path = '/project/videos/providers/fairplay/' . $id;

        $moved = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => 'https://example.org/fairplay',
            'secret' => self::FAIRPLAY_SECRET,
        ]);
        $this->assertSame(400, $moved['headers']['status-code']);
        $this->assertStringContainsString('"certificate" is required when changing the endpoint', $moved['body']['message']);

        $given = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => 'https://example.org/fairplay',
            'certificate' => \base64_encode(self::fairPlayCertificate()),
            'secret' => self::FAIRPLAY_SECRET,
        ]);
        $this->assertSame(200, $given['headers']['status-code']);
        $this->assertSame('https://example.org/fairplay', $given['body']['options']['endpoint']);
        $this->assertNoSecrets($given);

        // Left out, the secret is kept; cleared, the provider cannot stay enabled.
        $renamed = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), ['name' => 'Key server']);
        $this->assertSame(200, $renamed['headers']['status-code']);

        $cleared = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), ['secret' => '']);
        $this->assertSame(400, $cleared['headers']['status-code']);
        $this->assertSame('video_provider_missing_credentials', $cleared['body']['type']);
    }

    /**
     * A cleared endpoint points the stored certificate and secret at no server,
     * so clearing it needs neither again. Pointing it at a server afterwards does.
     */
    public function testClearingTheFairPlayKeyServerNeedsNoCredentials(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('fairplay')['body']['$id'];
        $path = '/project/videos/providers/fairplay/' . $id;

        // Test for SUCCESS

        $cleared = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => '',
            'enabled' => false,
        ]);
        $this->assertSame(200, $cleared['headers']['status-code'], \json_encode($cleared['body']) ?: '');
        $this->assertFalse($cleared['body']['enabled']);
        $this->assertArrayNotHasKey('endpoint', $cleared['body']['options']);
        $this->assertNoSecrets($cleared);

        // Test for FAILURE

        // Without a key server, the provider cannot be enabled.
        $enabled = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), ['enabled' => true]);
        $this->assertSame(400, $enabled['headers']['status-code']);
        $this->assertSame('video_provider_missing_credentials', $enabled['body']['type']);

        // Pointed at a server again, the credentials have to come with it.
        $pointed = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), ['endpoint' => self::FAIRPLAY_ENDPOINT]);
        $this->assertSame(400, $pointed['headers']['status-code']);
        $this->assertStringContainsString('"certificate" is required when changing the endpoint', $pointed['body']['message']);
    }

    /**
     * The e2e stack runs in development mode, the only one that offers it.
     */
    public function testCreateClearKeyProvider(): void
    {
        $this->clearProviders();

        $created = $this->createProvider('clearkey');

        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('clearkey', $created['body']['provider']);
    }

    public function testAProjectConnectsOneProviderPerType(): void
    {
        $this->clearProviders();

        $this->assertSame(201, $this->createProvider('widevine')['headers']['status-code']);

        $second = $this->createProvider('widevine');
        $this->assertSame(409, $second['headers']['status-code']);
        $this->assertSame('video_provider_already_exists', $second['body']['type']);

        $id = Id::unique();
        $this->assertSame(201, $this->createProvider('fairplay', ['providerId' => $id])['headers']['status-code']);

        $duplicate = $this->createProvider('clearkey', ['providerId' => $id]);
        $this->assertSame(409, $duplicate['headers']['status-code']);
    }

    public function testUpdateProvider(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('widevine')['body']['$id'];
        $path = '/project/videos/providers/widevine/' . $id;

        // Left out, a secret is kept.
        $renamed = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'name' => 'Widevine production',
            'duration' => 600,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame('Widevine production', $renamed['body']['name']);
        $this->assertSame(600, $renamed['body']['options']['duration']);
        $this->assertTrue($renamed['body']['enabled']);
        $this->assertNoSecrets($renamed);

        // Cleared, it cannot stay enabled.
        $cleared = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'secret' => '',
        ]);
        $this->assertSame(400, $cleared['headers']['status-code']);
        $this->assertSame('video_provider_missing_credentials', $cleared['body']['type']);

        $disabled = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'secret' => '',
            'enabled' => false,
        ]);
        $this->assertSame(200, $disabled['headers']['status-code']);
        $this->assertFalse($disabled['body']['enabled']);

        $enabled = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'enabled' => true,
        ]);
        $this->assertSame(400, $enabled['headers']['status-code']);
        $this->assertSame('video_provider_missing_credentials', $enabled['body']['type']);
        $this->assertStringContainsString('secret', $enabled['body']['message']);

        $restored = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'secret' => self::WIDEVINE_SECRET,
            'enabled' => true,
        ]);
        $this->assertSame(200, $restored['headers']['status-code']);
        $this->assertTrue($restored['body']['enabled']);
        $this->assertNoSecrets($restored);
    }

    /**
     * A stored secret is only reused for the server it was given for.
     */
    public function testChangingTheEndpointNeedsTheSecretsAgain(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('widevine')['body']['$id'];
        $path = '/project/videos/providers/widevine/' . $id;

        $moved = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => 'https://license.widevine.com',
        ]);
        $this->assertSame(400, $moved['headers']['status-code']);
        $this->assertStringContainsString('required when changing the endpoint', $moved['body']['message']);

        $given = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => 'https://license.widevine.com',
            'secret' => self::WIDEVINE_SECRET,
            'iv' => self::WIDEVINE_IV,
        ]);
        $this->assertSame(200, $given['headers']['status-code']);
        $this->assertSame('https://license.widevine.com', $given['body']['options']['endpoint']);
    }

    public function testUpdatingThroughAnotherTypeIsRefused(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('widevine')['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/playready/' . $id, $this->providerHeaders(), [
            'name' => 'PlayReady',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('video_provider_incorrect_type', $response['body']['type']);
    }

    public function testCredentialsTheLibraryCannotUseAreRefused(): void
    {
        $this->clearProviders();

        $notHex = $this->createProvider('widevine', ['secret' => \str_repeat('z', 64)]);
        $this->assertSame(400, $notHex['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $notHex['body']['type']);

        $notBase64 = $this->createProvider('fairplay', ['certificate' => '***']);
        $this->assertSame(400, $notBase64['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $notBase64['body']['type']);

        $notACertificate = $this->createProvider('fairplay', ['certificate' => \base64_encode('certificate')]);
        $this->assertSame(400, $notACertificate['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $notACertificate['body']['type']);

        // Devices fetch the certificate: a private key given in its place
        // would be published to every one of them.
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($key);
        $this->assertTrue(\openssl_pkey_export($key, $pem));
        $lines = \array_filter(\explode("\n", (string) $pem), fn (string $line): bool => $line !== '' && !\str_starts_with($line, '-----'));
        $privateKey = $this->createProvider('fairplay', ['certificate' => \implode('', $lines)]);
        $this->assertSame(400, $privateKey['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $privateKey['body']['type']);
        $this->assertStringContainsString('Never the private key', $privateKey['body']['message']);

        $unknownPlaceholder = $this->createProvider('playready', ['endpoint' => 'https://test.playready.microsoft.com/?k={secret}&ck={key:base64}']);
        $this->assertSame(400, $unknownPlaceholder['headers']['status-code']);

        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders());
        $this->assertSame(0, $list['body']['total']);
    }

    /**
     * Appwrite makes every key, so a PlayReady licence server can only learn
     * it from the endpoint: one without the key is refused, created or updated.
     */
    public function testAPlayReadyEndpointWithoutTheKeyIsRefused(): void
    {
        $this->clearProviders();
        $withoutKey = 'https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(kid:{kid},ckt:{type})';

        // Test for FAILURE

        $created = $this->createProvider('playready', ['endpoint' => $withoutKey]);
        $this->assertSame(400, $created['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $created['body']['type']);
        $this->assertStringContainsString('{key:base64} or {key:hex}', $created['body']['message']);

        $id = $this->createProvider('playready')['body']['$id'];
        $path = '/project/videos/providers/playready/' . $id;

        $updated = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), ['endpoint' => $withoutKey]);
        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $updated['body']['type']);

        // Test for SUCCESS

        // The key in hex serves as well as in base64.
        $hex = $this->client->call(Client::METHOD_PATCH, $path, $this->providerHeaders(), [
            'endpoint' => 'https://test.playready.microsoft.com/service/rightsmanager.asmx?cfg=(kid:{kid},contentkey:{key:hex},ckt:{type})',
        ]);
        $this->assertSame(200, $hex['headers']['status-code'], \json_encode($hex['body']) ?: '');
        $this->assertStringContainsString('contentkey:{key:hex}', $hex['body']['options']['endpoint']);
    }

    public function testALicenceServerOnAPrivateAddressIsRefused(): void
    {
        $this->clearProviders();

        // Each carries the key, so only its address can be what is refused.
        foreach (['http://10.0.0.1/licence?ck={key:base64}', 'https://192.168.1.10/licence?ck={key:base64}', 'http://localhost.example/licence?ck={key:base64}'] as $endpoint) {
            $response = $this->createProvider('playready', ['endpoint' => $endpoint]);
            $this->assertSame(400, $response['headers']['status-code'], $endpoint);
        }

        $widevine = $this->createProvider('widevine', ['endpoint' => 'http://10.0.0.1']);
        $this->assertSame(400, $widevine['headers']['status-code']);

        $fairplay = $this->createProvider('fairplay', ['endpoint' => 'https://192.168.1.10/ksm']);
        $this->assertSame(400, $fairplay['headers']['status-code']);
    }

    public function testListProviders(): void
    {
        $this->clearProviders();
        $this->createProvider('widevine');
        $this->createProvider('fairplay', ['enabled' => false]);

        $all = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders());
        $this->assertSame(200, $all['headers']['status-code']);
        $this->assertSame(2, $all['body']['total']);

        $enabled = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders(), [
            'queries' => [Query::equal('enabled', [true])->toString()],
        ]);
        $this->assertSame(['widevine'], \array_column($enabled['body']['providers'], 'provider'));

        $byType = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders(), [
            'queries' => [Query::equal('provider', ['fairplay'])->toString()],
        ]);
        $this->assertSame(['fairplay'], \array_column($byType['body']['providers'], 'provider'));

        $searched = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders(), [
            'queries' => [Query::search('search', 'Fairplay')->toString()],
        ]);
        $this->assertSame(['fairplay'], \array_column($searched['body']['providers'], 'provider'));

        $invalid = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->providerHeaders(), [
            'queries' => [Query::equal('credentials', ['x'])->toString()],
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
    }

    public function testGetUnknownProvider(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/providers/unknown', $this->providerHeaders());

        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('video_provider_not_found', $response['body']['type']);

        $update = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/widevine/unknown', $this->providerHeaders(), ['name' => 'x']);
        $this->assertSame(404, $update['headers']['status-code']);
    }

    public function testDeleteProvider(): void
    {
        $this->clearProviders();
        $id = $this->createProvider('clearkey')['body']['$id'];

        $deleted = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $id, $this->providerHeaders());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $again = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $id, $this->providerHeaders());
        $this->assertSame(404, $again['headers']['status-code']);

        // The type is free again.
        $this->assertSame(201, $this->createProvider('clearkey')['headers']['status-code']);
    }
}
