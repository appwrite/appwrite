<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectNone;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideNone;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client as HttpClient;
use Utopia\Distribution\Credential;
use Utopia\Distribution\Exception\Conflict;
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\NotFound;
use Utopia\Distribution\Exception\Unauthorized;
use Utopia\Distribution\JWT;
use Utopia\Distribution\Signing;
use Utopia\Distribution\Store;
use Utopia\Distribution\Store\Apple\Bundle;
use Utopia\Distribution\Store\Apple\Certificate;
use Utopia\Distribution\Store\Apple\Profile;

final class MockAppleProvisioningTest extends Scope
{
    use ProjectNone;
    use SideNone;

    private const string PREFIX = '/mock/distribution/apple';

    public function testCertificates(): void
    {
        $key = $this->seedKey();
        $this->seedTeam($key, certificates: 1);
        $store = $this->store($key);
        $privateKey = Signing\Certificate::key();

        /**
         * Test for SUCCESS
         */
        $certificate = $store->createCertificate(Signing\Certificate::request($privateKey, ['commonName' => 'Appwrite Distribution']));
        $this->assertNotEmpty($certificate->id);
        $this->assertSame(Certificate::TYPE_DISTRIBUTION, $certificate->type);
        $this->assertNotEmpty($certificate->serial);
        $this->assertGreaterThan(new \DateTimeImmutable(), $certificate->expiresAt);
        $this->assertTrue(\openssl_x509_check_private_key($certificate->certificate->pem, $privateKey));

        $listed = $store->listCertificates();
        $this->assertSame([$certificate->id], \array_map(fn (Certificate $listed): string => $listed->id, $listed));
        $this->assertSame($certificate->certificate->fingerprint(), $listed[0]->certificate->fingerprint());
        $this->assertSame([], $store->listCertificates(Certificate::TYPE_DEVELOPMENT));

        $store->deleteCertificate($certificate->id);
        $this->assertSame([], $store->listCertificates());

        $replacement = $store->createCertificate(Signing\Certificate::request($privateKey, ['commonName' => 'Appwrite Distribution']));
        $this->assertNotSame($certificate->id, $replacement->id);

        /**
         * Test for FAILURE
         */
        try {
            $store->createCertificate(Signing\Certificate::request(Signing\Certificate::key(), ['commonName' => 'Appwrite Distribution']));
            $this->fail('A team at its certificate limit must refuse another certificate');
        } catch (Conflict) {
        }

        try {
            $store->deleteCertificate($certificate->id);
            $this->fail('Revoking a revoked certificate must fail');
        } catch (NotFound) {
        }

        $this->seedTeam($key);
        $csr = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/certificates', $this->bearer($key), [
            'data' => ['type' => 'certificates', 'attributes' => ['certificateType' => Certificate::TYPE_DISTRIBUTION, 'csrContent' => 'not a request']],
        ]);
        $this->assertStoreError($csr, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        $type = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/certificates', $this->bearer($key), [
            'data' => ['type' => 'certificates', 'attributes' => ['certificateType' => 'UNKNOWN', 'csrContent' => Signing\Certificate::request($privateKey, ['commonName' => 'Appwrite'])]],
        ]);
        $this->assertStoreError($type, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        $this->assertSame([], $this->store($this->seedKey())->listCertificates());
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/certificates', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');

        $locked = $this->seedKey();
        $this->seedTeam($locked, provisioning: false);
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/certificates', $this->bearer($locked)), 403, 'FORBIDDEN_ERROR');

        $this->expectException(Unauthorized::class);
        $this->store($locked)->listCertificates();
    }

    public function testBundles(): void
    {
        $key = $this->seedKey();
        $this->seedTeam($key);
        $store = $this->store($key);
        $identifier = 'io.appwrite.mock' . \uniqid();

        /**
         * Test for SUCCESS
         */
        $bundle = $store->createBundle($identifier, 'Mock App');
        $this->assertNotEmpty($bundle->id);
        $this->assertSame($identifier, $bundle->identifier);
        $this->assertSame('Mock App', $bundle->name);
        $this->assertSame(Bundle::PLATFORM_IOS, $bundle->platform);
        $this->assertSame($key['teamId'], $bundle->seed);
        $this->assertSame([], $bundle->capabilities);

        $store->createCapability($bundle->id, Bundle::CAPABILITY_PUSH_NOTIFICATIONS);
        $store->createCapability($bundle->id, Bundle::CAPABILITY_PUSH_NOTIFICATIONS);

        $fetched = $store->getBundle($identifier);
        $this->assertSame($bundle->id, $fetched->id);
        $this->assertSame([Bundle::CAPABILITY_PUSH_NOTIFICATIONS], $fetched->capabilities);

        $store->createBundle($identifier . '.widget', 'Mock Widget');
        $this->assertSame($bundle->id, $store->getBundle($identifier)->id);

        /**
         * Test for FAILURE
         */
        try {
            $store->createBundle($identifier, 'Duplicate');
            $this->fail('A taken identifier must be refused');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.ATTRIBUTE.INVALID', $invalid->getIssues()[0]->code);
        }

        try {
            $store->createCapability('unknown', Bundle::CAPABILITY_PUSH_NOTIFICATIONS);
            $this->fail('A capability for an unknown bundle id must be refused');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.RELATIONSHIP.INVALID', $invalid->getIssues()[0]->code);
        }

        $capability = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/bundleIdCapabilities', $this->bearer($key), [
            'data' => [
                'type' => 'bundleIdCapabilities',
                'attributes' => ['capabilityType' => 'UNKNOWN'],
                'relationships' => ['bundleId' => ['data' => ['type' => 'bundleIds', 'id' => $bundle->id]]],
            ],
        ]);
        $this->assertStoreError($capability, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        try {
            $store->getBundle('io.appwrite.mock.unknown' . \uniqid());
            $this->fail('An unknown identifier must not resolve');
        } catch (NotFound) {
        }

        $foreign = $this->seedKey();
        $this->seedTeam($foreign);

        try {
            $this->store($foreign)->getBundle($identifier);
            $this->fail('Another team must not see the bundle id');
        } catch (NotFound) {
        }

        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/bundleIds', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');
    }

    public function testProfiles(): void
    {
        $key = $this->seedKey();
        $this->seedTeam($key);
        $store = $this->store($key);
        $identifier = 'io.appwrite.mock' . \uniqid();
        $privateKey = Signing\Certificate::key();
        $certificate = $store->createCertificate(Signing\Certificate::request($privateKey, ['commonName' => 'Appwrite Distribution']));
        $bundle = $store->createBundle($identifier, 'Mock App');

        /**
         * Test for SUCCESS
         */
        $profile = $store->createProfile('Appwrite ' . $identifier, Profile::TYPE_IOS_APP_STORE, $bundle->id, [$certificate->id]);
        $this->assertNotEmpty($profile->id);
        $this->assertSame('Appwrite ' . $identifier, $profile->name);
        $this->assertSame(Profile::TYPE_IOS_APP_STORE, $profile->type);
        $this->assertSame(Profile::STATE_ACTIVE, $profile->state);
        $this->assertGreaterThan(new \DateTimeImmutable(), $profile->expiresAt);

        $parsed = Signing\Profile::parse($profile->content);
        $this->assertSame($profile->uuid, $parsed->uuid);
        $this->assertSame($key['teamId'], $parsed->team);
        $this->assertSame($identifier, $parsed->identifier);
        $this->assertSame(Signing\Profile::TYPE_APP_STORE, $parsed->type);
        $this->assertTrue($parsed->contains($certificate->certificate));

        $listed = $store->listProfiles($bundle->id);
        $this->assertSame([$profile->id], \array_map(fn (Profile $listed): string => $listed->id, $listed));
        $this->assertSame($profile->content, $listed[0]->content);

        $store->deleteCertificate($certificate->id);
        $this->assertSame(Profile::STATE_INVALID, $store->listProfiles($bundle->id)[0]->state);

        $store->deleteProfile($profile->id);
        $this->assertSame([], $store->listProfiles($bundle->id));

        /**
         * Test for FAILURE
         */
        try {
            $store->deleteProfile($profile->id);
            $this->fail('Deleting a deleted profile must fail');
        } catch (NotFound) {
        }

        try {
            $store->createProfile('Appwrite ' . $identifier, Profile::TYPE_IOS_APP_STORE, $bundle->id, [$certificate->id]);
            $this->fail('A profile with a revoked certificate must be refused');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.RELATIONSHIP.INVALID', $invalid->getIssues()[0]->code);
        }

        $current = $store->createCertificate(Signing\Certificate::request($privateKey, ['commonName' => 'Appwrite Distribution']));

        try {
            $store->createProfile('Appwrite ' . $identifier, Profile::TYPE_IOS_APP_STORE, 'unknown', [$current->id]);
            $this->fail('A profile for an unknown bundle id must be refused');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.RELATIONSHIP.INVALID', $invalid->getIssues()[0]->code);
        }

        $type = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/profiles', $this->bearer($key), [
            'data' => [
                'type' => 'profiles',
                'attributes' => ['name' => 'Appwrite ' . $identifier, 'profileType' => 'UNKNOWN'],
                'relationships' => [
                    'bundleId' => ['data' => ['type' => 'bundleIds', 'id' => $bundle->id]],
                    'certificates' => ['data' => [['type' => 'certificates', 'id' => $current->id]]],
                ],
            ],
        ]);
        $this->assertStoreError($type, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        $foreign = $this->seedKey();
        $this->seedTeam($foreign);
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/bundleIds/' . $bundle->id . '/profiles', $this->bearer($foreign)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_DELETE, self::PREFIX . '/v1/profiles/unknown', $this->bearer($key)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/bundleIds/' . $bundle->id . '/profiles', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');
    }

    public function testCreateTeam(): void
    {
        /**
         * Test for FAILURE
         */
        $lowercase = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/teams', $this->mockHeaders(), [
            'issuerId' => 'issuer' . \uniqid(),
            'teamId' => 'abcde12345',
        ]);
        $this->assertSame(400, $lowercase['headers']['status-code']);
        $this->assertSame('general_mock', $lowercase['body']['type']);

        $short = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/teams', $this->mockHeaders(), [
            'issuerId' => 'issuer' . \uniqid(),
            'teamId' => 'ABC',
        ]);
        $this->assertSame(400, $short['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $short['body']['type']);
    }

    /**
     * @return array{keyId: string, issuerId: string, privateKey: string, teamId: string}
     */
    private function seedKey(): array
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
        ]);
        $this->assertSame(201, $seeded['headers']['status-code'], 'Seeding an App Store Connect key requires _APP_ENV=development.');

        return [
            'keyId' => $keyId,
            'issuerId' => $issuerId,
            'privateKey' => $privateKey,
            'teamId' => \strtoupper(\bin2hex(\random_bytes(5))),
        ];
    }

    /**
     * @param array{issuerId: string, teamId: string} $key
     */
    private function seedTeam(array $key, int $certificates = 3, bool $provisioning = true): void
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/teams', $this->mockHeaders(), [
            'issuerId' => $key['issuerId'],
            'teamId' => $key['teamId'],
            'certificates' => $certificates,
            'provisioning' => $provisioning,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code']);
    }

    /**
     * @param array{keyId: string, issuerId: string, privateKey: string} $key
     */
    private function store(array $key): Store\Apple
    {
        return new Store\Apple(
            new Credential\Apple($key['keyId'], $key['issuerId'], $key['privateKey']),
            new HttpClient(new CurlAdapter()),
            $this->client->getEndpoint() . self::PREFIX,
        );
    }

    /**
     * @param array<string, mixed> $response
     */
    private function assertStoreError(array $response, int $status, string $code): void
    {
        $this->assertSame($status, $response['headers']['status-code']);
        $this->assertSame((string) $status, $response['body']['errors'][0]['status']);
        $this->assertSame($code, $response['body']['errors'][0]['code']);
    }

    /**
     * @param array{keyId: string, issuerId: string, privateKey: string} $key
     * @return array<string, string>
     */
    private function bearer(array $key): array
    {
        $issued = \time() - 60;

        return [
            'content-type' => 'application/json',
            'authorization' => 'Bearer ' . (new JWT($key['privateKey'], JWT::ES256, $key['keyId']))->encode([
                'iss' => $key['issuerId'],
                'iat' => $issued,
                'exp' => $issued + Store\Apple::TOKEN_LIFETIME,
                'aud' => Store\Apple::AUDIENCE,
            ]),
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
