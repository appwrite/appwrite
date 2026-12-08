<?php

namespace Tests\E2E\Services\Distribution;

use Appwrite\ID;
use Tests\E2E\Client;
use Utopia\Distribution\Signing\Certificate;
use Utopia\Distribution\Signing\Keystore;

trait ChecksBase
{
    public function testCreateCheckConnectionMissing(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $signingIdentity = $this->createCheckSigningIdentity();
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $target = $this->createTarget($appId, [
            'platform' => 'android',
            'signingIdentityId' => $signingIdentity['body']['$id'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $target['headers']['status-code']);

        $check = $this->createCheck($appId, [
            'targetId' => $target['body']['$id'],
            'track' => 'internal',
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);
        $this->assertSame(['connection_missing'], \array_column($check['body']['issues'], 'code'));

        $issue = $check['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('connectionId', $issue['field']);
        $this->assertNotEmpty($issue['message']);
        $this->assertNotEmpty($issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
    }

    public function testCreateCheckRefusals(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, ['platform' => 'android']);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $track = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'testflight']);
        $this->assertSame(200, $track['headers']['status-code']);
        $this->assertFalse($track['body']['ready']);
        $this->assertSame(['track_invalid', 'connection_missing', 'signing_missing'], \array_column($track['body']['issues'], 'code'));

        $issue = $track['body']['issues'][0];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('track', $issue['field']);
        $this->assertSame("Track 'testflight' is not a valid track for android.", $issue['message']);
        $this->assertSame('Use one of: internal, alpha, beta, production.', $issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);

        /**
         * Test for FAILURE
         */
        $incomplete = $this->createCheck($appId, ['track' => 'internal']);
        $this->assertSame(400, $incomplete['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $incomplete['body']['type']);

        $missingTarget = $this->createCheck($appId, ['targetId' => ID::unique(), 'track' => 'internal']);
        $this->assertSame(404, $missingTarget['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $missingTarget['body']['type']);

        $missingApp = $this->createCheck(ID::unique(), ['targetId' => $targetId, 'track' => 'internal']);
        $this->assertSame(404, $missingApp['headers']['status-code']);
        $this->assertSame('distribution_app_not_found', $missingApp['body']['type']);

        $elsewhere = $this->createApp();
        $this->assertSame(201, $elsewhere['headers']['status-code']);
        $foreignTarget = $this->createCheck($elsewhere['body']['$id'], ['targetId' => $targetId, 'track' => 'internal']);
        $this->assertSame(404, $foreignTarget['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $foreignTarget['body']['type']);
    }

    public function testCreateCheckManualItems(): void
    {
        $ios = $this->createApp();
        $this->assertSame(201, $ios['headers']['status-code']);
        $iosTarget = $this->createTarget($ios['body']['$id'], ['platform' => 'ios']);
        $this->assertSame(201, $iosTarget['headers']['status-code'], \json_encode($iosTarget['body']));

        $exempt = $this->createApp();
        $this->assertSame(201, $exempt['headers']['status-code']);
        $exemptTarget = $this->createTarget($exempt['body']['$id'], ['platform' => 'ios', 'configuration' => ['usesNonExemptEncryption' => 'false']]);
        $this->assertSame(201, $exemptTarget['headers']['status-code'], \json_encode($exemptTarget['body']));

        $android = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $android['headers']['status-code']);
        $androidTarget = $this->createTarget($android['body']['$id'], ['platform' => 'android']);
        $this->assertSame(201, $androidTarget['headers']['status-code'], \json_encode($androidTarget['body']));

        /**
         * Test for SUCCESS
         */
        $cases = [
            'apple production' => [$ios, $iosTarget, 'production', ['privacy_labels_missing', 'export_compliance_missing']],
            'apple testing' => [$ios, $iosTarget, 'testflight', ['export_compliance_missing']],
            'apple production without encryption' => [$exempt, $exemptTarget, 'production', ['privacy_labels_missing']],
            'google production' => [$android, $androidTarget, 'production', ['data_safety_missing']],
            'google testing' => [$android, $androidTarget, 'internal', []],
        ];

        foreach ($cases as $case => [$app, $target, $track, $codes]) {
            $check = $this->createCheck($app['body']['$id'], ['targetId' => $target['body']['$id'], 'track' => $track]);
            $this->assertSame(200, $check['headers']['status-code'], $case);

            $manual = \array_values(\array_filter($check['body']['issues'], static fn (array $issue): bool => $issue['manualActionRequired']));
            $this->assertSame($codes, \array_column($manual, 'code'), $case);

            foreach ($manual as $issue) {
                $this->assertSame('warning', $issue['severity'], $case);
                $this->assertSame($target['body']['platform'], $issue['platform'], $case);
                $this->assertNotEmpty($issue['message'], $case);
                $this->assertNotEmpty($issue['remediation'], $case);
            }
        }
    }

    public function testCreateCheckXcodeBelowTheMinimum(): void
    {
        $app = $this->createApp();
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $old = $this->createTarget($appId, ['platform' => 'ios', 'configuration' => ['xcode' => '16.2']]);
        $this->assertSame(201, $old['headers']['status-code'], \json_encode($old['body']));

        $check = $this->createCheck($appId, ['targetId' => $old['body']['$id'], 'track' => 'testflight']);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $check['headers']['status-code']);
        $this->assertFalse($check['body']['ready']);

        $deployment = \array_values(\array_filter($check['body']['issues'], static fn (array $issue): bool => $issue['code'] === 'deployment_target_too_low'));
        $this->assertCount(1, $deployment, \json_encode($check['body']['issues']));
        $this->assertSame('error', $deployment[0]['severity']);
        $this->assertSame('ios', $deployment[0]['platform']);
        $this->assertSame('configuration.xcode', $deployment[0]['field']);
        $this->assertFalse($deployment[0]['manualActionRequired']);
    }

    public function testCreateCheckArtifactNotReady(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, ['platform' => 'android', 'track' => 'internal']);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $artifact = $this->uploadCheckArtifact($appId, \random_bytes(4096), 'random.aab');
        $this->assertSame(202, $artifact['headers']['status-code']);
        $artifactId = $artifact['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $processing = $this->createCheck($appId, ['targetId' => $targetId, 'artifactId' => $artifactId]);
        $this->assertSame(200, $processing['headers']['status-code']);
        $this->assertFalse($processing['body']['ready']);
        $this->assertContains('artifact_not_ready', \array_column($processing['body']['issues'], 'code'), 'An artifact still being inspected, or already refused, is not ready.');

        $this->assertSame('invalid', $this->awaitCheckArtifact($appId, $artifactId)['status']);

        $invalid = $this->createCheck($appId, ['targetId' => $targetId, 'artifactId' => $artifactId]);
        $this->assertSame(200, $invalid['headers']['status-code']);
        $this->assertFalse($invalid['body']['ready']);
        $this->assertSame(['connection_missing', 'artifact_not_ready'], \array_column($invalid['body']['issues'], 'code'), 'The signing identity of the target is not checked against an artifact.');

        $issue = $invalid['body']['issues'][1];
        $this->assertSame('error', $issue['severity']);
        $this->assertSame('android', $issue['platform']);
        $this->assertSame('artifactId', $issue['field']);
        $this->assertSame("Artifact '{$artifactId}' is 'invalid'. Only a ready artifact can be submitted.", $issue['message']);
        $this->assertNotEmpty($issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
    }

    public function testCreateCheckArtifactOfAnotherApp(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, ['platform' => 'android', 'track' => 'internal']);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $elsewhere = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $elsewhere['headers']['status-code']);

        $artifact = $this->uploadCheckArtifact($elsewhere['body']['$id'], \random_bytes(4096), 'random.aab');
        $this->assertSame(202, $artifact['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $foreign = $this->createCheck($appId, ['targetId' => $targetId, 'artifactId' => $artifact['body']['$id']]);
        $this->assertSame(404, $foreign['headers']['status-code']);
        $this->assertSame('distribution_artifact_not_found', $foreign['body']['type']);

        $missing = $this->createCheck($appId, ['targetId' => $targetId, 'artifactId' => ID::unique()]);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('distribution_artifact_not_found', $missing['body']['type']);

        $overlong = $this->createCheck($appId, ['targetId' => $targetId, 'artifactId' => \str_repeat('a', 256)]);
        $this->assertSame(400, $overlong['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $overlong['body']['type']);
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    protected function createCheck(string $appId, array $params): array
    {
        return $this->client->call(Client::METHOD_POST, '/distribution/apps/' . $appId . '/checks', $this->headers(), $params);
    }

    /**
     * @return array<string, mixed>
     */
    protected function uploadCheckArtifact(string $appId, string $content, string $name): array
    {
        return $this->client->call(Client::METHOD_POST, '/distribution/apps/' . $appId . '/artifacts', \array_merge($this->headers(), [
            'content-type' => 'multipart/form-data',
        ]), [
            'file' => new \CURLFile('data://application/octet-stream;base64,' . \base64_encode($content), 'application/octet-stream', $name),
        ]);
    }

    /**
     * @return array<string, mixed>
     */
    protected function awaitCheckArtifact(string $appId, string $artifactId): array
    {
        $artifact = [];

        $this->assertEventually(function () use ($appId, $artifactId, &$artifact): void {
            $fetched = $this->client->call(Client::METHOD_GET, '/distribution/apps/' . $appId . '/artifacts/' . $artifactId, $this->headers());
            $this->assertSame(200, $fetched['headers']['status-code']);
            $artifact = $fetched['body'];
            $this->assertContains($artifact['status'], ['ready', 'invalid']);
        }, 180_000, 1_000);

        return $artifact;
    }

    /**
     * @return array<string, mixed>
     */
    protected function createCheckSigningIdentity(?int $days = null): array
    {
        if ($days === null) {
            $keystore = Keystore::generate('upload', ['CN' => 'Appwrite Test']);
            $archive = $keystore->archive;
            $password = $keystore->password;
        } else {
            $key = Certificate::key();
            $signed = \openssl_csr_sign(Certificate::request($key, ['CN' => 'Appwrite Test']), null, $key, $days, ['digest_alg' => 'sha256', 'config' => Certificate::CONFIG], \random_int(1, PHP_INT_MAX));
            $this->assertNotFalse($signed);

            $pem = null;
            $this->assertTrue(\openssl_x509_export($signed, $pem));
            $this->assertIsString($pem);

            $password = \bin2hex(\random_bytes(12));
            $archive = (new Certificate($pem))->export($key, $password, 'upload');
        }

        return $this->client->call(Client::METHOD_POST, '/distribution/signing-identities/android', $this->headers(), [
            'signingIdentityId' => ID::unique(),
            'name' => 'Keystore ' . \uniqid(),
            'keystore' => \base64_encode($archive),
            'storePassword' => $password,
            'keyAlias' => 'upload',
            'keyPassword' => $password,
        ]);
    }
}
