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
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\NotFound;
use Utopia\Distribution\JWT;
use Utopia\Distribution\Release;
use Utopia\Distribution\State;
use Utopia\Distribution\Store;
use Utopia\Distribution\Store\Apple\Webhook;
use Utopia\Distribution\Upload;
use Utopia\Storage\Device\Local;

final class MockAppleReleasesTest extends Scope
{
    use ProjectNone;
    use SideNone;

    private const string PREFIX = '/mock/distribution/apple';
    private const int UPLOAD_SIZE = 1_572_864;

    public function testUpload(): void
    {
        $key = $this->seedKey();
        $bundleId = 'io.appwrite.mock' . \uniqid();
        $appId = $this->seedApp($key['issuerId'], $bundleId);
        $store = $this->store($key);
        $path = $this->archive();

        /**
         * Test for SUCCESS
         */
        $external = $store->upload($this->upload($path, $bundleId, '1.0.0', '1'), null);
        $this->assertSame($appId, $external['appId']);
        $this->assertSame('1', $external['build']);
        $this->assertNotEmpty($external['buildUploadId']);
        $this->assertNotEmpty($external['buildUploadFileId']);

        $processed = $store->processed($external);
        $this->assertNotNull($processed);
        $this->assertNotEmpty($processed['buildId']);
        $this->assertSame(1, $store->latestVersionCode($bundleId));

        $buildUpload = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploads/' . $external['buildUploadId'], $this->bearer($key), [
            'include' => 'build',
        ]);
        $this->assertSame(200, $buildUpload['headers']['status-code']);
        $this->assertSame('COMPLETE', $buildUpload['body']['data']['attributes']['state']['state']);
        $this->assertSame($processed['buildId'], $buildUpload['body']['data']['relationships']['build']['data']['id']);

        $file = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploadFiles/' . $external['buildUploadFileId'], $this->bearer($key));
        $this->assertSame(200, $file['headers']['status-code']);
        $this->assertSame(self::UPLOAD_SIZE, $file['body']['data']['attributes']['fileSize']);

        $build = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $processed['buildId'], $this->bearer($key));
        $this->assertSame(200, $build['headers']['status-code']);
        $this->assertSame('1', $build['body']['data']['attributes']['version']);
        $this->assertSame('VALID', $build['body']['data']['attributes']['processingState']);

        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/uploads', $this->mockHeaders(), [
            'appId' => $appId,
            'build' => '2',
            'state' => 'FAILED',
            'errors' => [['code' => 'STATE_ERROR.VALIDATION_ERROR', 'description' => 'Invalid binary']],
        ]);
        $this->assertSame(201, $seeded['headers']['status-code']);

        $rejected = $store->upload($this->upload($path, $bundleId, '1.0.0', '2'), null);

        try {
            $store->processed($rejected);
            $this->fail('A failed build upload must not resolve to a build');
        } catch (Invalid $invalid) {
            $this->assertStringContainsString('Invalid binary', $invalid->getMessage());
        }

        $reserved = $this->createBuildUpload($key, $appId, '1.0.0', '3');
        $this->assertSame(201, $reserved['headers']['status-code']);
        $this->assertSame('AWAITING_UPLOAD', $reserved['body']['data']['attributes']['state']['state']);

        $discarded = $this->client->call(Client::METHOD_DELETE, self::PREFIX . '/v1/buildUploads/' . $reserved['body']['data']['id'], $this->bearer($key));
        $this->assertSame(204, $discarded['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploads/' . $reserved['body']['data']['id'], $this->bearer($key)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->createBuildUpload($key, $appId, '1.0.0', '1'), 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE');
        $this->assertStoreError($this->createBuildUpload($key, 'unknown', '1.0.0', '4'), 409, 'ENTITY_ERROR.RELATIONSHIP.INVALID');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploads/' . $external['buildUploadId'], ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');

        $foreign = $this->seedKey();
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploads/' . $external['buildUploadId'], $this->bearer($foreign)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $processed['buildId'], $this->bearer($foreign)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/buildUploadFiles/unknown', $this->bearer($key)), 404, 'NOT_FOUND');

        $orphan = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/uploads', $this->mockHeaders(), [
            'appId' => 'unknown',
            'build' => '1',
        ]);
        $this->assertSame(400, $orphan['headers']['status-code']);
        $this->assertSame('general_mock', $orphan['body']['type']);

        \unlink($path);
    }

    public function testTestFlight(): void
    {
        $key = $this->seedKey();
        $bundleId = 'io.appwrite.mock' . \uniqid();
        $appId = $this->seedApp($key['issuerId'], $bundleId);
        $buildId = $this->seedBuild($appId, '1', '1.0.0');
        $internal = $this->seedGroup($appId, true);
        $externalGroup = $this->seedGroup($appId, false);
        $store = $this->store($key);
        $external = ['appId' => $appId, 'buildId' => $buildId];

        /**
         * Test for SUCCESS
         */
        $released = $store->release(new Release($bundleId, Release::TRACK_TESTFLIGHT, '1.0.0', '1', notes: ['en-US' => 'Try the new flow'], groups: [$internal], encryption: false), $external);
        $this->assertSame(Release::TRACK_TESTFLIGHT, $released['track']);

        $build = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId, $this->bearer($key));
        $this->assertSame(200, $build['headers']['status-code']);
        $this->assertFalse($build['body']['data']['attributes']['usesNonExemptEncryption']);

        $store->release(new Release($bundleId, Release::TRACK_TESTFLIGHT, '1.0.0', '1', notes: ['en-US' => 'Try the newer flow']), $external);

        $localizations = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId . '/betaBuildLocalizations', $this->bearer($key));
        $this->assertSame(200, $localizations['headers']['status-code']);
        $this->assertCount(1, $localizations['body']['data']);
        $this->assertSame('en-US', $localizations['body']['data'][0]['attributes']['locale']);
        $this->assertSame('Try the newer flow', $localizations['body']['data'][0]['attributes']['whatsNew']);

        $state = $store->state($released, Release::TRACK_TESTFLIGHT);
        $this->assertSame(State::STATUS_APPROVED, $state->status);
        $this->assertSame('READY_FOR_BETA_TESTING', $state->raw);

        $submitted = $store->release(new Release($bundleId, Release::TRACK_TESTFLIGHT_EXTERNAL, '1.0.0', '1', groups: [$externalGroup]), $external);
        $this->assertNotEmpty($submitted['betaReviewSubmissionId']);
        $this->assertSame(State::STATUS_PENDING, $store->state($submitted, Release::TRACK_TESTFLIGHT_EXTERNAL)->status);

        $resubmitted = $store->release(new Release($bundleId, Release::TRACK_TESTFLIGHT_EXTERNAL, '1.0.0', '1'), $external);
        $this->assertSame($submitted['betaReviewSubmissionId'], $resubmitted['betaReviewSubmissionId']);

        $review = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId . '/betaAppReviewSubmission', $this->bearer($key));
        $this->assertSame(200, $review['headers']['status-code']);
        $this->assertSame($submitted['betaReviewSubmissionId'], $review['body']['data']['id']);
        $this->assertSame('WAITING_FOR_REVIEW', $review['body']['data']['attributes']['betaReviewState']);

        $approved = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/beta-reviews', $this->mockHeaders(), [
            'appId' => $appId,
            'build' => '1',
            'state' => 'BETA_APPROVED',
        ]);
        $this->assertContains($approved['headers']['status-code'], [201, 202]);

        $state = $store->state($submitted, Release::TRACK_TESTFLIGHT_EXTERNAL);
        $this->assertSame(State::STATUS_APPROVED, $state->status);
        $this->assertSame('BETA_APPROVED', $state->raw);

        $detail = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId . '/buildBetaDetail', $this->bearer($key));
        $this->assertSame(200, $detail['headers']['status-code']);
        $this->assertSame('BETA_APPROVED', $detail['body']['data']['attributes']['externalBuildState']);

        /**
         * Test for FAILURE
         */
        $duplicate = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/betaAppReviewSubmissions', $this->bearer($key), [
            'data' => ['type' => 'betaAppReviewSubmissions', 'relationships' => ['build' => ['data' => ['type' => 'builds', 'id' => $buildId]]]],
        ]);
        $this->assertStoreError($duplicate, 409, 'STATE_ERROR');

        $group = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/builds/' . $buildId . '/relationships/betaGroups', $this->bearer($key), [
            'data' => [['type' => 'betaGroups', 'id' => 'unknown']],
        ]);
        $this->assertStoreError($group, 404, 'NOT_FOUND');

        $foreign = $this->seedKey();
        $this->assertStoreError($this->client->call(Client::METHOD_PATCH, self::PREFIX . '/v1/builds/' . $buildId, $this->bearer($foreign), [
            'data' => ['type' => 'builds', 'id' => $buildId, 'attributes' => ['usesNonExemptEncryption' => false]],
        ]), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId . '/buildBetaDetail', $this->bearer($foreign)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/builds/' . $buildId . '/betaBuildLocalizations', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');

        $this->expectException(NotFound::class);
        $store->state(['buildId' => 'unknown'], Release::TRACK_TESTFLIGHT);
    }

    public function testAppStore(): void
    {
        $key = $this->seedKey();
        $bundleId = 'io.appwrite.mock' . \uniqid();
        $appId = $this->seedApp($key['issuerId'], $bundleId);
        $store = $this->store($key);

        /**
         * Test for SUCCESS
         */
        $first = $store->release(new Release($bundleId, Release::TRACK_PRODUCTION, '1.0.0', '1'), ['appId' => $appId, 'buildId' => $this->seedCompliantBuild($key, $appId, '1', '1.0.0')]);
        $this->assertSame(Release::TRACK_PRODUCTION, $first['track']);
        $this->assertNotEmpty($first['versionId']);
        $this->assertNotEmpty($first['reviewSubmissionId']);
        $this->assertArrayNotHasKey('phasedReleaseId', $first);
        $this->assertSame('WAITING_FOR_REVIEW', $store->state($first, Release::TRACK_PRODUCTION)->raw);

        $this->seedReview($appId, '1.0.0', 'READY_FOR_DISTRIBUTION');
        $this->assertSame(State::STATUS_PUBLISHED, $store->state($first, Release::TRACK_PRODUCTION)->status);

        $versions = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps/' . $appId . '/appStoreVersions', $this->bearer($key), [
            'filter' => ['versionString' => '1.0.0'],
        ]);
        $this->assertSame(200, $versions['headers']['status-code']);
        $this->assertSame([$first['versionId']], \array_column($versions['body']['data'], 'id'));
        $this->assertSame('READY_FOR_DISTRIBUTION', $versions['body']['data'][0]['attributes']['appVersionState']);

        $phased = $store->release(
            new Release($bundleId, Release::TRACK_PRODUCTION, '1.1.0', '2', fraction: 0.5, notes: ['en-US' => 'Faster sync']),
            ['appId' => $appId, 'buildId' => $this->seedCompliantBuild($key, $appId, '2', '1.1.0')],
        );
        $this->assertNotEmpty($phased['phasedReleaseId']);

        $localizations = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/appStoreVersions/' . $phased['versionId'] . '/appStoreVersionLocalizations', $this->bearer($key));
        $this->assertSame(200, $localizations['headers']['status-code']);
        $this->assertSame('Faster sync', $localizations['body']['data'][0]['attributes']['whatsNew']);

        $this->seedReview($appId, '1.1.0', 'READY_FOR_DISTRIBUTION', 3);
        $state = $store->state($phased, Release::TRACK_PRODUCTION);
        $this->assertSame(State::STATUS_PUBLISHED, $state->status);
        $this->assertEqualsWithDelta(0.05, $state->fraction, PHP_FLOAT_EPSILON);

        $store->halt($phased, Release::TRACK_PRODUCTION);
        $this->assertSame(State::STATUS_HALTED, $store->state($phased, Release::TRACK_PRODUCTION)->status);

        $store->resume($phased, Release::TRACK_PRODUCTION);
        $this->assertSame(State::STATUS_PUBLISHED, $store->state($phased, Release::TRACK_PRODUCTION)->status);

        $store->rollout($phased, Release::TRACK_PRODUCTION, 1.0);
        $phasedRelease = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/appStoreVersions/' . $phased['versionId'] . '/appStoreVersionPhasedRelease', $this->bearer($key));
        $this->assertSame(200, $phasedRelease['headers']['status-code']);
        $this->assertSame('COMPLETE', $phasedRelease['body']['data']['attributes']['phasedReleaseState']);
        $this->assertEqualsWithDelta(1.0, $store->state($phased, Release::TRACK_PRODUCTION)->fraction, PHP_FLOAT_EPSILON);

        $manual = $store->release(
            new Release($bundleId, Release::TRACK_PRODUCTION, '1.2.0', '3', fraction: 0.5, automatic: false),
            ['appId' => $appId, 'buildId' => $this->seedCompliantBuild($key, $appId, '3', '1.2.0')],
        );
        $this->assertNotEmpty($manual['phasedReleaseId']);

        $version = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/appStoreVersions/' . $manual['versionId'], $this->bearer($key));
        $this->assertSame(200, $version['headers']['status-code']);
        $this->assertSame('MANUAL', $version['body']['data']['attributes']['releaseType']);

        $this->seedReview($appId, '1.2.0', 'PENDING_DEVELOPER_RELEASE');
        $this->assertSame(State::STATUS_APPROVED, $store->state($manual, Release::TRACK_PRODUCTION)->status);

        $store->rollout($manual, Release::TRACK_PRODUCTION, 1.0);
        $this->assertSame('READY_FOR_DISTRIBUTION', $store->state($manual, Release::TRACK_PRODUCTION)->raw);

        $withdrawn = $store->release(new Release($bundleId, Release::TRACK_PRODUCTION, '1.3.0', '4'), ['appId' => $appId, 'buildId' => $this->seedCompliantBuild($key, $appId, '4', '1.3.0')]);
        $store->withdraw($withdrawn);
        $state = $store->state($withdrawn, Release::TRACK_PRODUCTION);
        $this->assertSame(State::STATUS_REJECTED, $state->status);
        $this->assertSame('DEVELOPER_REJECTED', $state->raw);

        $submissions = $this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/reviewSubmissions', $this->bearer($key), [
            'filter' => ['app' => $appId],
        ]);
        $this->assertSame(200, $submissions['headers']['status-code']);
        $this->assertContains($withdrawn['reviewSubmissionId'], \array_column($submissions['body']['data'], 'id'));

        /**
         * Test for FAILURE
         */
        $mismatch = $this->client->call(Client::METHOD_PATCH, self::PREFIX . '/v1/appStoreVersions/' . $withdrawn['versionId'] . '/relationships/build', $this->bearer($key), [
            'data' => ['type' => 'builds', 'id' => $this->seedBuild($appId, '5', '9.9.9')],
        ]);
        $this->assertStoreError($mismatch, 409, 'ENTITY_ERROR.RELATIONSHIP.INVALID');

        $request = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/appStoreVersionReleaseRequests', $this->bearer($key), [
            'data' => ['type' => 'appStoreVersionReleaseRequests', 'relationships' => ['appStoreVersion' => ['data' => ['type' => 'appStoreVersions', 'id' => $first['versionId']]]]],
        ]);
        $this->assertStoreError($request, 409, 'STATE_ERROR');

        $ambiguous = $this->client->call(Client::METHOD_PATCH, self::PREFIX . '/v1/reviewSubmissions/' . $withdrawn['reviewSubmissionId'], $this->bearer($key), [
            'data' => ['type' => 'reviewSubmissions', 'id' => $withdrawn['reviewSubmissionId'], 'attributes' => ['submitted' => true, 'canceled' => true]],
        ]);
        $this->assertStoreError($ambiguous, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        $foreign = $this->seedKey();
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/appStoreVersions/' . $first['versionId'], $this->bearer($foreign)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/appStoreVersions/unknown', $this->bearer($key)), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps/' . $appId . '/appStoreVersions', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');

        $review = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/reviews', $this->mockHeaders(), [
            'appId' => $appId,
            'version' => '1.0.0',
            'state' => 'UNKNOWN_STATE',
        ]);
        $this->assertSame(400, $review['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $review['body']['type']);
    }

    public function testWebhooks(): void
    {
        $key = $this->seedKey();
        $appId = $this->seedApp($key['issuerId'], 'io.appwrite.mock' . \uniqid());
        $store = $this->store($key);
        $path = '/apple/' . \uniqid();
        $secret = \bin2hex(\random_bytes(16));

        /**
         * Test for SUCCESS
         */
        $webhook = $store->createWebhook($appId, 'http://request-catcher-webhook:5000' . $path, $secret);
        $this->assertNotEmpty($webhook->id);
        $this->assertSame(Webhook::NAME, $webhook->name);
        $this->assertSame(Webhook::EVENTS, $webhook->events);
        $this->assertTrue($webhook->enabled);

        $this->assertSame([$webhook->id], \array_map(fn (Webhook $listed): string => $listed->id, $store->listWebhooks($appId)));

        $store->createWebhookPing($webhook->id);

        $delivery = $this->getLastRequestForProject('mock', self::REQUEST_TYPE_WEBHOOK, ['url' => $path], 10, 500, function (array $request): void {
            $this->assertSame('webhookPingCreated', $request['data']['data']['type'] ?? null);
        });
        $this->assertNotSame([], $delivery, 'No webhook ping reached ' . $path);
        $headers = \array_change_key_case($delivery['headers']);
        $this->assertTrue(Webhook::verify($delivery['body'], $secret, $headers[Webhook::HEADER] ?? ''));

        $store->deleteWebhook($webhook->id);
        $this->assertSame([], $store->listWebhooks($appId));

        /**
         * Test for FAILURE
         */
        try {
            $store->deleteWebhook($webhook->id);
            $this->fail('Deleting a deleted webhook must fail');
        } catch (NotFound) {
        }

        try {
            $store->createWebhookPing($webhook->id);
            $this->fail('Pinging a deleted webhook must fail');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.RELATIONSHIP.INVALID', $invalid->getIssues()[0]->code);
        }

        try {
            $store->createWebhook('unknown', 'http://request-catcher-webhook:5000' . $path, $secret);
            $this->fail('A webhook for an unknown app must fail');
        } catch (Invalid $invalid) {
            $this->assertSame('ENTITY_ERROR.RELATIONSHIP.INVALID', $invalid->getIssues()[0]->code);
        }

        $scheme = $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/webhooks', $this->bearer($key), [
            'data' => [
                'type' => 'webhooks',
                'attributes' => ['enabled' => true, 'eventTypes' => Webhook::EVENTS, 'name' => 'Appwrite', 'secret' => $secret, 'url' => 'ftp://example.com/hook'],
                'relationships' => ['app' => ['data' => ['type' => 'apps', 'id' => $appId]]],
            ],
        ]);
        $this->assertStoreError($scheme, 409, 'ENTITY_ERROR.ATTRIBUTE.INVALID');

        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps/' . $appId . '/webhooks', $this->bearer($this->seedKey())), 404, 'NOT_FOUND');
        $this->assertStoreError($this->client->call(Client::METHOD_GET, self::PREFIX . '/v1/apps/' . $appId . '/webhooks', ['content-type' => 'application/json']), 401, 'NOT_AUTHORIZED');
    }

    /**
     * @return array{keyId: string, issuerId: string, privateKey: string}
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

        return ['keyId' => $keyId, 'issuerId' => $issuerId, 'privateKey' => $privateKey];
    }

    private function seedApp(string $issuerId, string $bundleId): string
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/apps', $this->mockHeaders(), [
            'issuerId' => $issuerId,
            'bundleId' => $bundleId,
            'name' => 'App ' . \uniqid(),
        ]);
        $this->assertSame(201, $seeded['headers']['status-code']);

        return $seeded['body']['data']['id'];
    }

    private function seedBuild(string $appId, string $version, string $marketingVersion): string
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/builds', $this->mockHeaders(), [
            'appId' => $appId,
            'version' => $version,
            'marketingVersion' => $marketingVersion,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code']);

        return $seeded['body']['data']['id'];
    }

    /**
     * @param array{keyId: string, issuerId: string, privateKey: string} $key
     */
    private function seedCompliantBuild(array $key, string $appId, string $version, string $marketingVersion): string
    {
        $buildId = $this->seedBuild($appId, $version, $marketingVersion);

        $answered = $this->client->call(Client::METHOD_PATCH, self::PREFIX . '/v1/builds/' . $buildId, $this->bearer($key), [
            'data' => ['type' => 'builds', 'id' => $buildId, 'attributes' => ['usesNonExemptEncryption' => false]],
        ]);
        $this->assertSame(200, $answered['headers']['status-code']);

        return $buildId;
    }

    private function seedGroup(string $appId, bool $internal): string
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/groups', $this->mockHeaders(), [
            'appId' => $appId,
            'name' => 'Testers ' . \uniqid(),
            'internal' => $internal,
        ]);
        $this->assertSame(201, $seeded['headers']['status-code']);

        return $seeded['body']['data']['id'];
    }

    private function seedReview(string $appId, string $version, string $state, ?int $phasedDay = null): void
    {
        $seeded = $this->client->call(Client::METHOD_POST, self::PREFIX . '/seeds/reviews', $this->mockHeaders(), \array_filter([
            'appId' => $appId,
            'version' => $version,
            'state' => $state,
            'phasedDay' => $phasedDay,
        ], fn (mixed $value): bool => $value !== null));
        $this->assertSame(201, $seeded['headers']['status-code']);
        $this->assertTrue($seeded['body']['applied']);
    }

    /**
     * @param array{keyId: string, issuerId: string, privateKey: string} $key
     * @return array<string, mixed>
     */
    private function createBuildUpload(array $key, string $appId, string $version, string $build): array
    {
        return $this->client->call(Client::METHOD_POST, self::PREFIX . '/v1/buildUploads', $this->bearer($key), [
            'data' => [
                'type' => 'buildUploads',
                'attributes' => ['cfBundleShortVersionString' => $version, 'cfBundleVersion' => $build, 'platform' => 'IOS'],
                'relationships' => ['app' => ['data' => ['type' => 'apps', 'id' => $appId]]],
            ],
        ]);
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

    private function archive(): string
    {
        $path = \tempnam(\sys_get_temp_dir(), 'ipa');
        $this->assertNotFalse($path);
        $this->assertSame(self::UPLOAD_SIZE, \file_put_contents($path, \random_bytes(self::UPLOAD_SIZE)));

        return $path;
    }

    private function upload(string $path, string $bundleId, string $version, string $build): Upload
    {
        return new Upload(new Local(), $path, 'App.ipa', self::UPLOAD_SIZE, $bundleId, $version, $build, Upload::PLATFORM_IOS);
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
