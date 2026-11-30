<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\System\System;

final class ChecksCustomServerTest extends Scope
{
    use ChecksBase;
    use DistributionBase;
    use MockStores;
    use ProjectCustom;
    use SideServer;

    private const int STORE_APP_MISSING = 13;
    private const int SIGNING_MISSING = 14;
    private const int READY = 16;
    private const int CONNECTION_UNAUTHORIZED = 17;
    private const int SIGNING_EXPIRING = 18;

    private const string BUNDLE_ID = 'io.appwrite.distribution.ios';

    private const string IPA = __DIR__ . '/../../../resources/distribution/io.appwrite.distribution.ios.ipa';

    private const string EXPIRED_IPA = __DIR__ . '/../../../resources/distribution/io.appwrite.distribution.ios.expired.ipa';

    public function testCreateCheckStoreAppMissing(): void
    {
        $signingIdentity = $this->createCheckSigningIdentity();
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $prepared = $this->prepareGoogleTarget(self::STORE_APP_MISSING, [
            'signingIdentityId' => $signingIdentity['body']['$id'],
        ]);

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId']]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);
        $this->assertSame(['store_app_missing'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertNotEmpty($issue['message']);
        $this->assertNotEmpty($issue['remediation']);
    }

    public function testCreateCheckSigningMissing(): void
    {
        $prepared = $this->prepareGoogleTarget(self::SIGNING_MISSING);
        $this->seedGoogleApplication($prepared['identifier'], $prepared['email']);

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId']]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);
        $this->assertSame(['signing_missing'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('signingIdentityId', $issue['field']);
        $this->assertNotEmpty($issue['message']);
        $this->assertNotEmpty($issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
    }

    public function testCreateCheckReady(): void
    {
        $signingIdentity = $this->createCheckSigningIdentity();
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $prepared = $this->prepareGoogleTarget(self::READY, [
            'signingIdentityId' => $signingIdentity['body']['$id'],
        ]);
        $this->seedGoogleApplication($prepared['identifier'], $prepared['email']);

        /**
         * Test for SUCCESS
         */
        foreach (['default' => [], 'internal' => ['track' => 'internal']] as $track => $params) {
            $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId'], ...$params]);
            $this->assertSame(200, $check['headers']['status-code'], $track);
            $this->assertSame([], \array_column($check['body']['issues'], 'code'), $track);
            $this->assertTrue($check['body']['ready'], $track);
        }

        $uploads = $this->googleUploads($prepared['identifier']);
        $this->assertSame(0, $uploads['sessions'], 'a check opened an upload session');
    }

    public function testCreateCheckConnectionUnauthorized(): void
    {
        $signingIdentity = $this->createCheckSigningIdentity();
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $prepared = $this->prepareGoogleTarget(self::CONNECTION_UNAUTHORIZED, [
            'signingIdentityId' => $signingIdentity['body']['$id'],
        ]);
        $this->seedGoogleApplication($prepared['identifier'], $prepared['email']);

        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($key);
        $rotated = $this->client->call(Client::METHOD_POST, '/mock/distribution/google/seeds/service-accounts', $this->mockHeaders(), [
            'email' => $prepared['email'],
            'publicKey' => \openssl_pkey_get_details($key)['key'],
        ]);
        $this->assertSame(201, $rotated['headers']['status-code']);

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId']]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);
        $this->assertSame(['connection_unauthorized'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('connectionId', $issue['field']);
        $this->assertNotEmpty($issue['message']);
        $this->assertNotEmpty($issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
    }

    public function testCreateCheckSigningExpiring(): void
    {
        $signingIdentity = $this->createCheckSigningIdentity(days: 3);
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $prepared = $this->prepareGoogleTarget(self::SIGNING_EXPIRING, [
            'signingIdentityId' => $signingIdentity['body']['$id'],
        ]);
        $this->seedGoogleApplication($prepared['identifier'], $prepared['email']);

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId']]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertTrue($check['body']['ready'], 'A warning does not block.');
        $this->assertSame(['signing_expired'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('warning', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('signingIdentityId', $issue['field']);
        $this->assertNotEmpty($issue['message']);
        $this->assertNotEmpty($issue['remediation']);
    }

    public function testCreateCheckRunnerUnavailable(): void
    {
        $app = $this->createApp();
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, [
            'platform' => 'ios',
            'configuration' => ['xcode' => 'unavailable-' . \uniqid(), 'usesNonExemptEncryption' => 'false'],
        ]);
        $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));

        $check = $this->createCheck($appId, ['targetId' => $target['body']['$id'], 'track' => 'testflight']);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);

        $unavailable = \array_values(\array_filter($check['body']['issues'], static fn (array $issue): bool => $issue['code'] === 'runner_unavailable'));
        $this->assertCount(1, $unavailable, \json_encode($check['body']['issues']));
        $this->assertSame('error', $unavailable[0]['severity']);
        $this->assertSame('ios', $unavailable[0]['platform']);
        $this->assertSame('configuration.xcode', $unavailable[0]['field']);
        $this->assertNotEmpty($unavailable[0]['message']);
        $this->assertNotEmpty($unavailable[0]['remediation']);
        $this->assertFalse($unavailable[0]['manualActionRequired']);
    }

    public function testCreateCheckRunnerAvailable(): void
    {
        $xcode = \bin2hex(\random_bytes(8));
        $runner = $this->enrolCheckRunner(['xcode-' . $xcode]);

        try {
            $app = $this->createApp();
            $this->assertSame(201, $app['headers']['status-code']);
            $appId = $app['body']['$id'];

            $target = $this->createTarget($appId, [
                'platform' => 'ios',
                'configuration' => ['xcode' => $xcode, 'usesNonExemptEncryption' => 'false'],
            ]);
            $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));

            $check = $this->createCheck($appId, ['targetId' => $target['body']['$id'], 'track' => 'testflight']);

            /**
             * Test for SUCCESS
             */
            $this->assertSame(200, $check['headers']['status-code']);
            $this->assertNotContains('runner_unavailable', \array_column($check['body']['issues'], 'code'), \json_encode($check['body']['issues']));
        } finally {
            $this->retireCheckRunner($runner, ['xcode-' . $xcode]);
        }
    }

    /**
     * Enrols the way the agent does: with the enrolment secret and without the project header.
     *
     * @param list<string> $labels
     * @return array{runnerId: string, token: string}
     */
    private function enrolCheckRunner(array $labels): array
    {
        $secret = System::getEnv('_APP_DISTRIBUTION_RUNNER_SECRET', '');
        $this->assertNotSame('', $secret, 'The runner enrolment secret _APP_DISTRIBUTION_RUNNER_SECRET must be set in the test container.');

        $enrolled = $this->client->call(Client::METHOD_POST, '/distribution/runners', [
            'content-type' => 'application/json',
            'authorization' => 'Bearer ' . $secret,
        ], [
            'name' => 'Runner ' . \uniqid(),
            'platform' => 'macos',
            'labels' => $labels,
            'capacity' => 1,
            'version' => '1.0.0',
        ]);
        $this->assertSame(201, $enrolled['headers']['status-code'], \json_encode($enrolled['body']));

        return ['runnerId' => $enrolled['body']['runnerId'], 'token' => $enrolled['body']['token']];
    }

    /**
     * Sends the `offline` heartbeat the agent sends at exit, so no later check counts the runner.
     *
     * @param array{runnerId: string, token: string} $runner
     * @param list<string> $labels
     */
    private function retireCheckRunner(array $runner, array $labels): void
    {
        $retired = $this->client->call(Client::METHOD_PATCH, '/distribution/runners/' . $runner['runnerId'], [
            'content-type' => 'application/json',
            'authorization' => 'Bearer ' . $runner['token'],
        ], [
            'status' => 'offline',
            'version' => '1.0.0',
            'labels' => $labels,
        ]);
        $this->assertSame(200, $retired['headers']['status-code'], \json_encode($retired['body']));
    }

    public function testCreateCheckWithArtifact(): void
    {
        $prepared = $this->prepareAppleArtifact(self::IPA);
        $artifactId = $prepared['artifactId'];

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId'], 'artifactId' => $artifactId]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertSame([], \array_column($check['body']['issues'], 'code'), 'A ready, signed artifact needs no signing identity on the target.');
        $this->assertTrue($check['body']['ready']);

        $android = $this->createTarget($prepared['appId'], [
            'platform' => 'android',
            'identifier' => 'io.appwrite.distribution.other',
            'track' => 'internal',
        ]);
        $this->assertSame(201, $android['headers']['status-code']);

        $mismatch = $this->createCheck($prepared['appId'], ['targetId' => $android['body']['$id'], 'artifactId' => $artifactId]);
        $this->assertSame(200, $mismatch['headers']['status-code']);
        $this->assertFalse($mismatch['body']['ready']);
        $this->assertSame(['connection_missing', 'artifact_identifier_mismatch'], \array_column($mismatch['body']['issues'], 'code'));

        $issue = $mismatch['body']['issues'][1];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('artifactId', $issue['field']);
        $this->assertSame("Artifact '{$artifactId}' was built for '" . self::BUNDLE_ID . "' on ios, but the target ships 'io.appwrite.distribution.other' on android.", $issue['message']);
        $this->assertNotEmpty($issue['remediation']);
    }

    public function testCreateCheckExpiredProfileArtifact(): void
    {
        $prepared = $this->prepareAppleArtifact(self::EXPIRED_IPA);
        $this->assertSame('2025-01-01T00:00:00Z', $prepared['profileExpiresAt']);

        $check = $this->createCheck($prepared['appId'], ['targetId' => $prepared['targetId'], 'artifactId' => $prepared['artifactId']]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);
        $this->assertSame(['signing_expired'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('ios', $issue['platform']);
        $this->assertSame('profileExpiresAt', $issue['field']);
        $this->assertSame('The provisioning profile of the artifact expired on 2025-01-01T00:00:00+00:00.', $issue['message']);
        $this->assertNotEmpty($issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
    }

    /**
     * @return array{appId: string, targetId: string, artifactId: string, profileExpiresAt: string}
     */
    private function prepareAppleArtifact(string $path): array
    {
        $key = $this->seedAppleKey();
        $this->seedAppleApp($key['issuerId'], self::BUNDLE_ID);
        $connection = $this->createAppleConnection([], $key);
        $this->assertSame(201, $connection['headers']['status-code']);

        $app = $this->createApp(['framework' => 'flutter']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, [
            'platform' => 'ios',
            'identifier' => self::BUNDLE_ID,
            'connectionId' => $connection['body']['$id'],
            'track' => 'testflight',
            'configuration' => ['usesNonExemptEncryption' => 'false'],
        ]);
        $this->assertSame(201, $target['headers']['status-code']);

        $uploaded = $this->uploadBundle($appId, $path);
        $this->assertSame(202, $uploaded['headers']['status-code']);
        $artifact = $this->awaitBundle($appId, $uploaded['body']['$id']);
        $this->assertSame('ready', $artifact['status'], $artifact['errorCode'] . ' ' . $artifact['errorMessage']);
        $this->assertTrue($artifact['signed']);

        return [
            'appId' => $appId,
            'targetId' => $target['body']['$id'],
            'artifactId' => $artifact['$id'],
            'profileExpiresAt' => (string) $artifact['manifest']['profileExpiresAt'],
        ];
    }

    /**
     * @param array<string, mixed> $params
     * @return array{appId: string, targetId: string, identifier: string, email: string}
     */
    private function prepareGoogleTarget(int $variant, array $params = []): array
    {
        $identifier = 'io.appwrite.distribution.e2e' . $variant;

        $serviceAccount = $this->seedGoogleServiceAccount();
        $connection = $this->createGoogleConnection(['serviceAccount' => $serviceAccount]);
        $this->assertSame(201, $connection['headers']['status-code']);

        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, \array_merge([
            'platform' => 'android',
            'identifier' => $identifier,
            'connectionId' => $connection['body']['$id'],
            'track' => 'internal',
        ], $params));
        $this->assertSame(201, $target['headers']['status-code']);

        return [
            'appId' => $appId,
            'targetId' => $target['body']['$id'],
            'identifier' => $identifier,
            'email' => $serviceAccount['client_email'],
        ];
    }
}
