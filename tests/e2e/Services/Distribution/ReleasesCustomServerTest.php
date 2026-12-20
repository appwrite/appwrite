<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Query;
use Utopia\Distribution\Signing\Keystore;

final class ReleasesCustomServerTest extends Scope
{
    use DistributionBase;
    use MockStores;
    use ReleasesBase;
    use ProjectCustom;
    use SideServer;

    private const int MIXED = 39;

    private const string BUNDLE_ID = 'io.appwrite.distribution.ios';

    private const string VERSION = '1.0.0';

    private const string IN_REVIEW = 'IN_REVIEW';

    private const array EXEMPT = ['usesNonExemptEncryption' => 'false'];

    private const string RESOURCES = __DIR__ . '/../../../resources/distribution/';

    public function testReleaseWithMixedPlatformStates(): void
    {
        $app = $this->createApp(['framework' => 'flutter']);
        $this->assertSame(201, $app['headers']['status-code'], \json_encode($app['body']));
        $appId = $app['body']['$id'];
        $android = $this->prepareGoogleTarget($appId);
        $ios = $this->prepareAppleTarget($appId);
        $this->seedAppleReview($ios['storeAppId'], self::VERSION, self::IN_REVIEW);
        $release = $this->createRelease($appId);
        $this->assertSame(201, $release['headers']['status-code']);
        $releaseId = $release['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $google = $this->createSubmission($appId, [
            'releaseId' => $releaseId,
            'targetId' => $android['targetId'],
            'artifactId' => $android['artifactId'],
            'track' => 'production',
        ]);
        $this->assertSame(201, $google['headers']['status-code'], \json_encode($google['body']));
        $this->assertSame('android', $google['body']['platform']);
        $googleId = $google['body']['$id'];

        $published = $this->awaitSubmission($appId, $googleId, 'published');
        $this->assertSame('', $published['errorCode']);
        $live = $this->getRelease($appId, $releaseId);
        $this->assertSame(200, $live['headers']['status-code']);
        $this->assertSame('published', $live['body']['status'], 'A release whose only target is live in production is published.');

        $apple = $this->createSubmission($appId, [
            'releaseId' => $releaseId,
            'targetId' => $ios['targetId'],
            'artifactId' => $ios['artifactId'],
            'track' => 'production',
        ]);
        $this->assertSame(201, $apple['headers']['status-code'], \json_encode($apple['body']));
        $this->assertSame('ios', $apple['body']['platform']);
        $appleId = $apple['body']['$id'];

        $reviewing = $this->awaitSubmission($appId, $appleId, 'reviewing');
        $this->assertSame(self::IN_REVIEW, $reviewing['storeStatus']);
        $this->assertSame('', $reviewing['errorCode']);
        $this->assertEmpty($reviewing['publishedAt']);

        $mixed = $this->getRelease($appId, $releaseId);
        $this->assertSame(200, $mixed['headers']['status-code']);
        $this->assertSame('active', $mixed['body']['status'], 'A release with one target live and another in review is active.');

        $listed = $this->listSubmissions($appId, [Query::equal('releaseId', [$releaseId])->toString()]);
        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertSame(2, $listed['body']['total']);
        $statuses = \array_column($listed['body']['submissions'], 'status', '$id');
        $this->assertSame('published', $statuses[$googleId] ?? null, 'The Android submission keeps its own status.');
        $this->assertSame('reviewing', $statuses[$appleId] ?? null, 'The iOS submission keeps its own status.');
    }

    public function testGetReleaseOfAnotherProject(): void
    {
        ['path' => $path, 'release' => $release, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $fetched = $this->client->call(Client::METHOD_GET, $path . '/' . $release['$id'], $headers);
        $this->assertSame(404, $fetched['headers']['status-code']);
        $this->assertSame('distribution_release_not_found', $fetched['body']['type']);
    }

    public function testUpdateReleaseOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'release' => $release, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $updated = $this->client->call(Client::METHOD_PATCH, $path . '/' . $release['$id'], $headers, ['version' => '9.9.9']);
        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('distribution_release_not_found', $updated['body']['type']);

        $original = $this->getRelease($appId, $release['$id']);
        $this->assertSame(200, $original['headers']['status-code']);
        $this->assertSame($release['version'], $original['body']['version']);
    }

    public function testDeleteReleaseOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'release' => $release, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $deleted = $this->client->call(Client::METHOD_DELETE, $path . '/' . $release['$id'], $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);
        $this->assertSame('distribution_release_not_found', $deleted['body']['type']);

        $original = $this->getRelease($appId, $release['$id']);
        $this->assertSame(200, $original['headers']['status-code']);
        $this->assertSame($release['version'], $original['body']['version']);
    }

    public function testListReleasesExcludesAnotherProject(): void
    {
        ['path' => $path, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $list = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertSame([], $list['body']['releases']);
    }

    /**
     * Creates a release in this project and an app with the same ID in another project.
     *
     * @return array{appId: string, path: string, release: array<string, mixed>, headers: array<string, string>}
     */
    private function arrange(): array
    {
        $app = $this->createApp();
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $created = $this->createRelease($appId);
        $this->assertSame(201, $created['headers']['status-code']);

        $headers = $this->otherProjectHeaders();
        $this->mirrorApp($appId, $headers);

        return [
            'appId' => $appId,
            'path' => '/distribution/apps/' . $appId . '/releases',
            'release' => $created['body'],
            'headers' => $headers,
        ];
    }

    /**
     * An Android target of the app with a store connection and an upload key, and its signed bundle.
     *
     * @return array{targetId: string, artifactId: string}
     */
    private function prepareGoogleTarget(string $appId): array
    {
        $identifier = 'io.appwrite.distribution.e2e' . self::MIXED;
        $path = self::RESOURCES . $identifier . '.aab';
        $this->assertFileExists($path);

        $serviceAccount = $this->seedGoogleServiceAccount();
        $this->seedGoogleApplication($identifier, $serviceAccount['client_email']);
        $connection = $this->createGoogleConnection(['serviceAccount' => $serviceAccount]);
        $this->assertSame(201, $connection['headers']['status-code'], \json_encode($connection['body']));

        $signingIdentity = $this->createKeystoreIdentity(Keystore::generate('upload', ['CN' => 'Appwrite Releases']));
        $this->assertSame(201, $signingIdentity['headers']['status-code'], \json_encode($signingIdentity['body']));

        $target = $this->createTarget($appId, [
            'platform' => 'android',
            'identifier' => $identifier,
            'connectionId' => $connection['body']['$id'],
            'signingIdentityId' => $signingIdentity['body']['$id'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));

        $artifact = $this->uploadBundle($appId, $path);
        $this->assertSame(202, $artifact['headers']['status-code'], \json_encode($artifact['body']));
        $ready = $this->awaitBundle($appId, $artifact['body']['$id']);
        $this->assertSame('ready', $ready['status'], $ready['errorCode'] . ' ' . $ready['errorMessage']);
        $this->assertTrue($ready['signed']);
        $this->assertSame($target['body']['$id'], $ready['targetId']);

        return [
            'targetId' => $target['body']['$id'],
            'artifactId' => $ready['$id'],
        ];
    }

    /**
     * An iOS target of the app with a store connection and an App Store app record, and its signed IPA.
     *
     * @return array{targetId: string, artifactId: string, storeAppId: string}
     */
    private function prepareAppleTarget(string $appId): array
    {
        $key = $this->seedAppleKey();
        $storeAppId = $this->seedAppleApp($key['issuerId'], self::BUNDLE_ID);
        $connection = $this->createAppleConnection([], $key);
        $this->assertSame(201, $connection['headers']['status-code'], \json_encode($connection['body']));

        $target = $this->createTarget($appId, [
            'platform' => 'ios',
            'identifier' => self::BUNDLE_ID,
            'connectionId' => $connection['body']['$id'],
            'track' => 'testflight',
            'configuration' => self::EXEMPT,
        ]);
        $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));

        $artifact = $this->uploadBundle($appId, self::RESOURCES . self::BUNDLE_ID . '.ipa');
        $this->assertSame(202, $artifact['headers']['status-code'], \json_encode($artifact['body']));
        $ready = $this->awaitBundle($appId, $artifact['body']['$id']);
        $this->assertSame('ready', $ready['status'], $ready['errorCode'] . ' ' . $ready['errorMessage']);
        $this->assertTrue($ready['signed']);
        $this->assertSame($target['body']['$id'], $ready['targetId']);
        $this->assertSame(self::VERSION, $ready['versionName']);

        return [
            'targetId' => $target['body']['$id'],
            'artifactId' => $ready['$id'],
            'storeAppId' => $storeAppId,
        ];
    }
}
