<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution;

use Appwrite\Distribution\Artifact\Status as ArtifactStatus;
use Appwrite\Distribution\Check\Code;
use Appwrite\Distribution\Check\Severity;
use Appwrite\Distribution\Checks;
use Appwrite\Distribution\Connection\Status as ConnectionStatus;
use Appwrite\Distribution\Platform;
use Appwrite\Distribution\Provider;
use Appwrite\Distribution\Runner\Platform as RunnerPlatform;
use Appwrite\Distribution\Runner\Status as RunnerStatus;
use Appwrite\Distribution\Signing\Status as SigningStatus;
use Appwrite\Distribution\Stores;
use Appwrite\Distribution\Submission\Status as SubmissionStatus;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Distribution\Fakes\MemoryDatabase;
use Tests\Unit\Distribution\Fakes\ScriptedStore;
use Tests\Unit\Distribution\Fakes\ScriptedStores;
use Tests\Unit\Distribution\Fakes\SpecifiedApple;
use Tests\Unit\Distribution\Fakes\SubmissionDatabase;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Distribution\Exception\Conflict;
use Utopia\Distribution\Exception\Invalid;
use Utopia\Distribution\Exception\NotFound;
use Utopia\Distribution\Exception\RateLimited;
use Utopia\Distribution\Exception\Unauthorized;
use Utopia\Distribution\Exception\Unavailable;
use Utopia\Distribution\Issue;
use Utopia\Distribution\Listing;
use Utopia\Distribution\Release;
use Utopia\Distribution\Store\Apple\Specifications;
use Utopia\Distribution\Tests\Transport;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream\Factory as StreamFactory;

final class ChecksTest extends TestCase
{
    private const string PACKAGE = 'io.example.app';

    private const string TRACK = 'internal';

    private const string RELEASED_ARTIFACT = '41';

    private const string PRODUCTION = 'production';

    private const string ATTESTED = 'aiGeneratedStateNotAiGenerated';

    private const string GROUP = 'IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE';

    private const array GROUPS = [
        self::GROUP => [['width' => 1320, 'height' => 2868], ['width' => 2868, 'height' => 1320]],
    ];

    private const array LISTING_CODES = [
        Code::ListingFieldMissing,
        Code::ListingFieldInvalid,
        Code::ScreenshotSetInvalid,
        Code::ScreenshotDimensionsInvalid,
    ];

    private const array EXEMPT = [Stores::CONFIGURATION_ENCRYPTION => Stores::ENCRYPTION_EXEMPT];

    private static string $privateKey;

    private SubmissionDatabase $database;

    private ScriptedStore $store;

    private Checks $checks;

    private Document $app;

    public static function setUpBeforeClass(): void
    {
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        self::assertNotFalse($key);
        self::assertTrue(\openssl_pkey_export($key, $privateKey));
        self::assertIsString($privateKey);

        self::$privateKey = $privateKey;
    }

    protected function setUp(): void
    {
        $this->database = new SubmissionDatabase();
        $this->store = new ScriptedStore();
        $this->checks = new Checks($this->database, new ScriptedStores($this->store));
        $this->app = $this->database->seed('distributionApps', ['$id' => 'app', 'name' => 'App']);
        $this->database->seed('distributionConnections', [
            '$id' => 'connection',
            'provider' => Provider::Google->value,
            'status' => ConnectionStatus::Active->value,
            'credentials' => ['clientEmail' => 'checks@example.iam.gserviceaccount.com', 'privateKey' => 'key'],
        ]);
        $this->database->seed('distributionSigningIdentities', [
            '$id' => 'keystore',
            'platform' => Platform::Android->value,
            'status' => SigningStatus::Active->value,
            'identifiers' => [],
            'expiresAt' => DateTime::addSeconds(new \DateTime(), 86400 * 365),
        ]);
    }

    public function testCleanTargetIsReady(): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertTrue($check['ready']);
        $this->assertSame([], $check['issues']);
        $this->assertSame(['app'], $this->store->calls, 'Without an artifact only the store app is looked up.');
    }

    public function testHigherVersionPasses(): void
    {
        $this->store->latest = 4;

        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['versionCode' => 5]));

        $this->assertTrue($check['ready']);
        $this->assertSame(['latestVersionCode'], $this->store->calls, 'The version lookup also answers a missing app, so no second edit is opened.');
    }

    /**
     * @param array<string, mixed> $target
     * @param array<string, mixed>|null $connection
     * @param array<string, mixed>|null $signingIdentity
     * @param array<string, \Throwable> $failures
     * @param array<string, mixed>|null $artifact
     */
    #[DataProvider('issues')]
    public function testReportsIssue(
        array $target,
        ?array $connection,
        ?array $signingIdentity,
        array $failures,
        int $latest,
        ?array $artifact,
        Code $code,
        Severity $severity,
        string $field,
        bool $manual,
    ): void {
        if ($connection !== null) {
            $this->database->seed('distributionConnections', ['$id' => 'other-connection', 'provider' => Provider::Google->value, ...$connection]);
        }

        if ($signingIdentity !== null) {
            $this->database->seed('distributionSigningIdentities', ['$id' => 'other-keystore', 'platform' => Platform::Android->value, ...$signingIdentity]);
        }

        $this->store->failures = $failures;
        $this->store->latest = $latest;

        $check = $this->checks->run($this->app, $this->target($target), self::TRACK, $artifact === null ? null : $this->artifact($artifact));

        $this->assertCount(1, $check['issues'], 'Exactly the scripted issue is reported: ' . \json_encode($check['issues']));
        $issue = $check['issues'][0];
        $this->assertSame($code->value, $issue['code']);
        $this->assertSame($severity->value, $issue['severity']);
        $this->assertSame(Platform::Android->value, $issue['platform']);
        $this->assertSame($field, $issue['field']);
        $this->assertSame($manual, $issue['manualActionRequired']);
        $this->assertNotSame('', $issue['message']);
        $this->assertNotSame('', $issue['remediation']);
        $this->assertSame($severity !== Severity::Error, $check['ready']);
    }

    /**
     * @return iterable<string, array{array<string, mixed>, array<string, mixed>|null, array<string, mixed>|null, array<string, \Throwable>, int, array<string, mixed>|null, Code, Severity, string, bool}>
     */
    public static function issues(): iterable
    {
        $expired = DateTime::addSeconds(new \DateTime(), -60);
        $expiring = DateTime::addSeconds(new \DateTime(), 86400);
        $agreements = new Issue('FORBIDDEN.REQUIRED_AGREEMENTS_MISSING_OR_EXPIRED', 'Agreements are missing', manual: true);

        yield 'connection_missing without a connection' => [['connectionId' => ''], null, null, [], 0, null, Code::ConnectionMissing, Severity::Error, 'connectionId', false];
        yield 'connection_missing for a deleted connection' => [['connectionId' => 'deleted'], null, null, [], 0, null, Code::ConnectionMissing, Severity::Error, 'connectionId', false];
        yield 'connection_unauthorized for an invalid connection' => [['connectionId' => 'other-connection'], ['status' => ConnectionStatus::Invalid->value, 'error' => 'invalid_grant'], null, [], 0, null, Code::ConnectionUnauthorized, Severity::Error, 'connectionId', false];
        yield 'connection_unauthorized for rejected credentials' => [[], null, null, ['app' => new Unauthorized('Google rejected the service account assertion', credential: true)], 0, null, Code::ConnectionUnauthorized, Severity::Error, 'connectionId', false];
        yield 'connection_unauthorized for an invalid grant' => [[], null, null, ['app' => new Unauthorized('Google rejected the service account assertion', [new Issue('invalid_grant', 'Invalid JWT')])], 0, null, Code::ConnectionUnauthorized, Severity::Error, 'connectionId', false];
        yield 'connection_role_insufficient' => [[], null, null, ['app' => new Unauthorized('Google Play returned 403: The caller does not have permission', [new Issue('permissionDenied', 'The caller does not have permission')])], 0, null, Code::ConnectionRoleInsufficient, Severity::Error, 'connectionId', true];
        yield 'store_agreement_required' => [[], null, null, ['app' => new Unauthorized('App Store Connect returned 403', [$agreements])], 0, null, Code::StoreAgreementRequired, Severity::Error, 'connectionId', true];
        yield 'store_app_missing' => [[], null, null, ['app' => new NotFound('Google Play returned 404', [new Issue('applicationNotFound', 'No application was found')])], 0, null, Code::StoreAppMissing, Severity::Error, 'identifier', true];
        yield 'store_app_missing on the version lookup' => [[], null, null, ['latestVersionCode' => new NotFound('Google Play returned 404')], 0, ['versionCode' => 2], Code::StoreAppMissing, Severity::Error, 'identifier', true];
        yield 'signing_missing without an identity' => [['signingIdentityId' => ''], null, null, [], 0, null, Code::SigningMissing, Severity::Error, 'signingIdentityId', false];
        yield 'signing_missing for a deleted identity' => [['signingIdentityId' => 'deleted'], null, null, [], 0, null, Code::SigningMissing, Severity::Error, 'signingIdentityId', false];
        yield 'signing_expired past its expiry' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Active->value, 'expiresAt' => $expired], [], 0, null, Code::SigningExpired, Severity::Error, 'signingIdentityId', false];
        yield 'signing_expired by status' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Expired->value], [], 0, null, Code::SigningExpired, Severity::Error, 'signingIdentityId', false];
        yield 'signing_expired when revoked' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Revoked->value], [], 0, null, Code::SigningExpired, Severity::Error, 'signingIdentityId', false];
        yield 'signing_expired warning within a week' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Active->value, 'expiresAt' => $expiring], [], 0, null, Code::SigningExpired, Severity::Warning, 'signingIdentityId', false];
        yield 'signing_expired warning by status' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Expiring->value], [], 0, null, Code::SigningExpired, Severity::Warning, 'signingIdentityId', false];
        yield 'signing_identifier_mismatch' => [['signingIdentityId' => 'other-keystore'], null, ['status' => SigningStatus::Active->value, 'identifiers' => ['io.example.other', 'io.other.*']], [], 0, null, Code::SigningIdentifierMismatch, Severity::Error, 'identifier', false];
        yield 'version_not_increasing for an equal version code' => [[], null, null, [], 7, ['versionCode' => 7], Code::VersionNotIncreasing, Severity::Error, 'versionCode', false];
        yield 'version_not_increasing for a lower version code' => [[], null, null, [], 9, ['versionCode' => 1], Code::VersionNotIncreasing, Severity::Error, 'versionCode', false];
        yield 'target_sdk_too_low' => [[], null, null, [], 0, ['manifest' => ['targetSdk' => Checks::TARGET_SDK - 1]], Code::TargetSdkTooLow, Severity::Error, 'targetSdk', false];
        yield 'signing_missing once for an unsigned artifact without an identity' => [['signingIdentityId' => ''], null, null, [], 0, ['versionCode' => 2, 'signed' => false], Code::SigningMissing, Severity::Error, 'artifactId', false];
    }

    /**
     * @param list<string> $identifiers
     */
    #[DataProvider('coveringIdentifiers')]
    public function testSigningIdentityCoversIdentifier(array $identifiers): void
    {
        $this->database->seed('distributionSigningIdentities', ['$id' => 'profile', 'platform' => Platform::Android->value, 'identifiers' => $identifiers]);

        $check = $this->checks->run($this->app, $this->target(['signingIdentityId' => 'profile']), self::TRACK);

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
    }

    /**
     * @return iterable<string, array{list<string>}>
     */
    public static function coveringIdentifiers(): iterable
    {
        yield 'exact' => [['io.example.other', self::PACKAGE]];
        yield 'wildcard' => [['*']];
        yield 'prefix wildcard' => [['io.example.*']];
    }

    public function testUnusableCredentialsAreUnauthorized(): void
    {
        $this->database->seed('distributionConnections', ['$id' => 'unusable', 'provider' => Provider::Google->value, 'status' => ConnectionStatus::Active->value, 'credentials' => ['clientEmail' => 'checks@example.iam.gserviceaccount.com']]);
        $checks = new Checks($this->database, new Stores(production: false, client: new Transport()));

        $check = $checks->run($this->app, $this->target(['connectionId' => 'unusable']), self::TRACK);

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::ConnectionUnauthorized->value], \array_column($check['issues'], 'code'));
        $this->assertSame('connectionId', $check['issues'][0]['field']);
    }

    public function testNoStoreSkipsStoreCalls(): void
    {
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['versionCode' => 1]), store: false);

        $this->assertTrue($check['ready']);
        $this->assertSame([], $this->store->calls, 'No store call may open a Google edit while an upload holds one.');
    }

    public function testNoStoreStillReportsLocalIssues(): void
    {
        $check = $this->checks->run($this->app, $this->target(['connectionId' => '', 'signingIdentityId' => '']), self::TRACK, store: false);

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::ConnectionMissing->value, Code::SigningMissing->value], \array_column($check['issues'], 'code'));
    }

    public function testVersionIsCheckedOnlyWithAnArtifact(): void
    {
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertTrue($check['ready']);
        $this->assertNotContains('latestVersionCode', $this->store->calls);
    }

    public function testVersionIsSkippedForANonNumericBuild(): void
    {
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(['platform' => Platform::Ios->value]), 'testflight', $this->artifact(['platform' => Platform::Ios->value, 'buildNumber' => '1.2.3']));

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
        $this->assertSame(['app'], $this->store->calls);
    }

    public function testArtifactLooksUpOnlyTheVersion(): void
    {
        $this->store->failures = ['latestVersionCode' => new NotFound('Google Play returned 404')];

        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['versionCode' => 1]));

        $this->assertSame([Code::StoreAppMissing->value], \array_column($check['issues'], 'code'));
        $this->assertSame(['latestVersionCode'], $this->store->calls);
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function tracks(): iterable
    {
        yield 'internal' => [Platform::Android->value, 'internal'];
        yield 'alpha' => [Platform::Android->value, 'alpha'];
        yield 'beta' => [Platform::Android->value, 'beta'];
        yield 'android production' => [Platform::Android->value, 'production'];
        yield 'testflight' => [Platform::Ios->value, 'testflight'];
        yield 'external testflight' => [Platform::Ios->value, 'testflight-external'];
        yield 'ios production' => [Platform::Ios->value, 'production'];
    }

    #[DataProvider('tracks')]
    public function testProviderTrackPasses(string $platform, string $track): void
    {
        $check = $this->checks->run($this->app, $this->target(['platform' => $platform, 'configuration' => ['betaGroups' => 'group-1']]), $track);

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
    }

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function groupless(): iterable
    {
        yield 'no configuration' => [[]];
        yield 'no betaGroups' => [['configuration' => ['scheme' => 'App']]];
        yield 'only separators' => [['configuration' => ['betaGroups' => ' , ']]];
    }

    /**
     * @param array<string, mixed> $attributes
     */
    #[DataProvider('groupless')]
    public function testExternalTestFlightWithoutGroupsIsReported(array $attributes): void
    {
        $configuration = [...self::EXEMPT, ...($attributes['configuration'] ?? [])];
        $check = $this->checks->run($this->app, $this->target(['platform' => Platform::Ios->value, ...$attributes, 'configuration' => $configuration]), 'testflight-external');

        $this->assertFalse($check['ready']);
        $this->assertSame([[Code::TrackInvalid->value, Severity::Error->value, 'track', Checks::GROUPS_REQUIRED]], \array_map(
            static fn (array $issue): array => [$issue['code'], $issue['severity'], $issue['field'], $issue['message']],
            $check['issues'],
        ));
        $this->assertSame([], $this->store->calls);
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function invalidTracks(): iterable
    {
        yield 'apple track on android' => [Platform::Android->value, 'testflight'];
        yield 'google track on ios' => [Platform::Ios->value, 'internal'];
        yield 'unknown track' => [Platform::Android->value, 'nightly'];
        yield 'empty track' => [Platform::Android->value, ''];
    }

    #[DataProvider('invalidTracks')]
    public function testUnknownTrackIsReportedWithoutStoreCalls(string $platform, string $track): void
    {
        $check = $this->checks->run($this->app, $this->target(['platform' => $platform, 'configuration' => self::EXEMPT]), $track);

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::TrackInvalid->value], \array_column($check['issues'], 'code'), 'The signing identity of the target is still checked.');
        $issue = $check['issues'][0];
        $this->assertSame(Severity::Error->value, $issue['severity']);
        $this->assertSame($platform, $issue['platform']);
        $this->assertSame('track', $issue['field']);
        $this->assertSame("Track '{$track}' is not a valid track for {$platform}.", $issue['message']);
        $this->assertStringStartsWith('Use one of: ', $issue['remediation']);
        $this->assertFalse($issue['manualActionRequired']);
        $this->assertSame([], $this->store->calls, 'No store call is made for a track the store does not have.');
    }

    public function testUnknownTrackStillReportsLocalIssues(): void
    {
        $check = $this->checks->run($this->app, $this->target(['connectionId' => '', 'signingIdentityId' => '']), 'nightly');

        $this->assertSame([Code::TrackInvalid->value, Code::ConnectionMissing->value, Code::SigningMissing->value], \array_column($check['issues'], 'code'));
        $this->assertSame([], $this->store->calls);
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function unready(): iterable
    {
        yield 'uploading' => [ArtifactStatus::Uploading->value];
        yield 'processing' => [ArtifactStatus::Processing->value];
        yield 'invalid' => [ArtifactStatus::Invalid->value];
    }

    #[DataProvider('unready')]
    public function testArtifactNotReadyIsReported(string $status): void
    {
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['status' => $status, 'versionCode' => 1, 'signed' => false]));

        $this->assertFalse($check['ready']);
        $this->assertSame([[Code::ArtifactNotReady->value, Severity::Error->value, 'artifactId']], \array_map(
            static fn (array $issue): array => [$issue['code'], $issue['severity'], $issue['field']],
            $check['issues'],
        ), 'An artifact that is not ready has no version or signature to check yet.');
        $this->assertSame("Artifact 'artifact' is '{$status}'. Only a ready artifact can be submitted.", $check['issues'][0]['message']);
        $this->assertSame(['app'], $this->store->calls, 'The store app is still looked up, but not the version.');
    }

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function foreignArtifacts(): iterable
    {
        yield 'another platform' => [['platform' => Platform::Ios->value, 'buildNumber' => '1']];
        yield 'another identifier' => [['identifier' => 'io.example.other']];
        yield 'no identifier' => [['identifier' => '']];
    }

    /**
     * @param array<string, mixed> $attributes
     */
    #[DataProvider('foreignArtifacts')]
    public function testArtifactOfAnotherIdentifierIsReported(array $attributes): void
    {
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['versionCode' => 1, 'manifest' => ['targetSdk' => 21], ...$attributes]));

        $this->assertFalse($check['ready']);
        $this->assertSame([[Code::ArtifactIdentifierMismatch->value, Severity::Error->value, Platform::Android->value, 'artifactId']], \array_map(
            static fn (array $issue): array => [$issue['code'], $issue['severity'], $issue['platform'], $issue['field']],
            $check['issues'],
        ), 'The version and manifest of an artifact of another app say nothing about the target.');
        $this->assertStringEndsWith("but the target ships 'io.example.app' on android.", $check['issues'][0]['message']);
        $this->assertNotContains('latestVersionCode', $this->store->calls);
        $this->assertSame(['app'], $this->store->calls);
    }

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function supportedArtifacts(): iterable
    {
        yield 'target SDK at the requirement' => [['manifest' => ['targetSdk' => Checks::TARGET_SDK]]];
        yield 'target SDK above the requirement' => [['manifest' => ['targetSdk' => Checks::TARGET_SDK + 1]]];
        yield 'target SDK not inspected' => [['manifest' => []]];
        yield 'no manifest' => [[]];
    }

    /**
     * @param array<string, mixed> $artifact
     */
    #[DataProvider('supportedArtifacts')]
    public function testArtifactMeetingThePlayRequirementPasses(array $artifact): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact($artifact));

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
    }

    public function testTargetSdkIsCheckedOnlyForAndroid(): void
    {
        $check = $this->checks->run(
            $this->app,
            $this->target(['platform' => Platform::Ios->value]),
            'testflight',
            $this->artifact(['platform' => Platform::Ios->value, 'signed' => true, 'manifest' => ['targetSdk' => 21]]),
        );

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
    }

    /**
     * @return \Iterator<string, array{int, list<array{string, string}>, bool}>
     */
    public static function profiles(): \Iterator
    {
        yield 'expired' => [-60, [[Code::SigningExpired->value, Severity::Error->value]], false];
        yield 'expiring within a week' => [86400 * 3, [[Code::SigningExpired->value, Severity::Warning->value]], true];
        yield 'valid for longer than a week' => [86400 * 30, [], true];
    }

    /**
     * @param list<array{string, string}> $issues
     */
    #[DataProvider('profiles')]
    public function testProvisioningProfileOfAnIosArtifactIsChecked(int $seconds, array $issues, bool $ready): void
    {
        $check = $this->checks->run(
            $this->app,
            $this->target(['platform' => Platform::Ios->value, 'configuration' => self::EXEMPT]),
            'testflight',
            $this->artifact(['platform' => Platform::Ios->value, 'manifest' => ['profileExpiresAt' => DateTime::addSeconds(new \DateTime(), $seconds)]]),
        );

        $this->assertSame($issues, \array_map(static fn (array $issue): array => [$issue['code'], $issue['severity']], $check['issues']));
        $this->assertSame($ready, $check['ready']);
        $this->assertSame(\array_fill(0, \count($issues), 'profileExpiresAt'), \array_column($check['issues'], 'field'));
    }

    public function testProvisioningProfileIsCheckedOnlyForIos(): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['manifest' => ['profileExpiresAt' => DateTime::addSeconds(new \DateTime(), -60)]]));

        $this->assertTrue($check['ready'], \json_encode($check['issues']) ?: '');
    }

    public function testUnsignedIosArtifactIsNotReady(): void
    {
        $check = $this->checks->run(
            $this->app,
            $this->target(['platform' => Platform::Ios->value, 'configuration' => self::EXEMPT]),
            'testflight',
            $this->artifact(['platform' => Platform::Ios->value, 'signed' => false]),
        );

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::SigningMissing->value], \array_column($check['issues'], 'code'));
        $this->assertSame('artifactId', $check['issues'][0]['field']);
        $this->assertSame(Platform::Ios->value, $check['issues'][0]['platform']);
    }

    public function testUnsignedAndroidArtifactIsNotReady(): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['signed' => false]));

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::SigningMissing->value], \array_column($check['issues'], 'code'));
        $this->assertSame('artifactId', $check['issues'][0]['field']);
        $this->assertSame(Platform::Android->value, $check['issues'][0]['platform']);
        $this->assertSame('The artifact is not signed.', $check['issues'][0]['message']);
        $this->assertSame('Set a signing identity on the target and build again, or upload a bundle signed with your upload key.', $check['issues'][0]['remediation']);
    }

    public function testArtifactCheckSkipsTheTargetIdentity(): void
    {
        $this->database->seed('distributionSigningIdentities', ['$id' => 'revoked', 'platform' => Platform::Android->value, 'status' => SigningStatus::Revoked->value, 'identifiers' => ['io.example.other']]);

        $missing = $this->checks->run($this->app, $this->target(['signingIdentityId' => '']), self::TRACK, $this->artifact(['versionCode' => 1]));
        $revoked = $this->checks->run($this->app, $this->target(['signingIdentityId' => 'revoked']), self::TRACK, $this->artifact(['versionCode' => 1]));

        $this->assertTrue($missing['ready']);
        $this->assertSame([], $missing['issues'], 'A signed artifact is already signed, so the identity of the target is not needed.');
        $this->assertTrue($revoked['ready']);
        $this->assertSame([], $revoked['issues']);
    }

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function heldEdits(): iterable
    {
        yield 'live upload claim' => [['claim' => ['id' => 'claim', 'expiresAt' => '2999-01-01 00:00:00.000']]];
        yield 'upload checkpoint' => [['checkpoint' => ['offset' => 0]]];
        yield 'open edit' => [['editId' => 'edit-1']];
    }

    /**
     * @param array<string, mixed> $external
     */
    #[DataProvider('heldEdits')]
    public function testGoogleStoreIsLeftAloneWhileAnotherSubmissionHoldsAnEdit(array $external): void
    {
        $this->sibling('connection', $external);
        $this->store->latest = 99;

        $check = $this->checks->run($this->app, $this->target(['signingIdentityId' => '']), self::TRACK, $this->artifact(['versionCode' => 1, 'signed' => false]));

        $this->assertSame([], $this->store->calls, 'Opening an edit would invalidate the edit the other submission holds.');
        $this->assertSame([Code::StoreBusy->value, Code::SigningMissing->value], \array_column($check['issues'], 'code'), 'Local issues are still reported.');
        $this->assertSame(Severity::Warning->value, $check['issues'][0]['severity']);
        $this->assertSame('artifactId', $check['issues'][1]['field']);
    }

    public function testContendedCheckSaysTheStoreWasNotChecked(): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK, contended: true);

        $this->assertSame([], $this->store->calls);
        $this->assertSame([[Code::StoreBusy->value, Severity::Warning->value]], \array_map(static fn (array $issue): array => [$issue['code'], $issue['severity']], $check['issues']), 'A check that could not reach the store must not look clean.');
        $this->assertTrue($check['ready']);
    }

    public function testCheckWithoutStoreAccessIsNotBusy(): void
    {
        $check = $this->checks->run($this->app, $this->target(), self::TRACK, store: false);

        $this->assertSame([], $this->store->calls);
        $this->assertSame([], $check['issues']);
    }

    public function testContendedCheckWithLocalIssuesIsNotBusy(): void
    {
        $check = $this->checks->run($this->app, $this->target(['connectionId' => '']), self::TRACK, contended: true);

        $this->assertSame([Code::ConnectionMissing->value], \array_column($check['issues'], 'code'), 'The store would not be called anyway.');
    }

    /**
     * @return iterable<string, array{array<string, mixed>, string}>
     */
    public static function freeEdits(): iterable
    {
        yield 'expired upload claim' => [['claim' => ['id' => 'claim', 'expiresAt' => '2000-01-01 00:00:00.000']], 'uploading'];
        yield 'committed edit' => [['editId' => 'edit-1', 'committed' => true], 'reviewing'];
        yield 'finished submission' => [['editId' => 'edit-1'], 'failed'];
    }

    /**
     * @param array<string, mixed> $external
     */
    #[DataProvider('freeEdits')]
    public function testGoogleStoreIsReachedWhenNoEditIsHeld(array $external, string $status): void
    {
        $this->sibling('connection', $external, $status);

        $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertSame(['app'], $this->store->calls);
    }

    public function testGoogleStoreIsReachedWhileAnotherPackageHoldsAnEdit(): void
    {
        $this->sibling('connection', ['editId' => 'edit-1'], identifier: 'io.example.other');

        $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertSame(['app'], $this->store->calls, 'Google invalidates open edits per service account and package.');
    }

    public function testGoogleStoreIsLeftAloneWhileAnotherConnectionOfTheServiceAccountHoldsAnEdit(): void
    {
        $account = ['email' => 'checks@example.iam.gserviceaccount.com'];
        $this->database->seed('distributionConnections', [...$this->database->getDocument('distributionConnections', 'connection')->getArrayCopy(), 'account' => $account]);
        $this->database->seed('distributionConnections', ['$id' => 'shared', 'provider' => Provider::Google->value, 'status' => ConnectionStatus::Active->value, 'credentials' => [], 'account' => $account]);
        $this->sibling('shared', ['editId' => 'edit-1']);

        $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertSame([], $this->store->calls, 'A connection sharing the service account would invalidate the other edit.');
    }

    public function testGoogleStoreIsReachedWhileAnotherServiceAccountHoldsAnEdit(): void
    {
        $this->database->seed('distributionConnections', ['$id' => 'separate', 'provider' => Provider::Google->value, 'status' => ConnectionStatus::Active->value, 'credentials' => [], 'account' => ['email' => 'other@example.iam.gserviceaccount.com']]);
        $this->sibling('separate', ['editId' => 'edit-1']);

        $this->checks->run($this->app, $this->target(), self::TRACK);

        $this->assertSame(['app'], $this->store->calls);
    }

    public function testAppleStoreIsNeverContended(): void
    {
        $this->database->seed('distributionConnections', ['$id' => 'apple', 'provider' => Provider::Apple->value, 'status' => ConnectionStatus::Active->value, 'credentials' => []]);
        $this->sibling('apple', ['claim' => ['id' => 'claim', 'expiresAt' => '2999-01-01 00:00:00.000']]);

        $this->checks->run($this->app, $this->target(['connectionId' => 'apple']), self::TRACK);

        $this->assertSame(['app'], $this->store->calls);
    }

    public function testArtifactReleasedThroughAppwriteIsAPromotion(): void
    {
        $this->store->latest = 7;
        $this->released(self::RELEASED_ARTIFACT, 7);
        $this->googleListing();

        $check = $this->checks->run($this->app, $this->target(), 'production', $this->artifact(['$sequence' => self::RELEASED_ARTIFACT, 'versionCode' => 7]));

        $this->assertTrue($check['ready']);
        $this->assertSame([Code::DataSafetyMissing->value], \array_column($check['issues'], 'code'), 'Only the manual production item is left.');
        $this->assertSame(['latestVersionCode'], $this->store->calls);
    }

    /**
     * @return \Iterator<string, array{string, int}>
     */
    public static function unpromoted(): \Iterator
    {
        yield 'another version code reached the store elsewhere' => [self::RELEASED_ARTIFACT, 6];
        yield 'another artifact with the same version code' => ['99', 7];
    }

    #[DataProvider('unpromoted')]
    public function testVersionNotReleasedFromThisArtifactIsNotAPromotion(string $releasedArtifact, int $versionCode): void
    {
        $this->store->latest = 7;
        $this->released($releasedArtifact, $versionCode);
        $this->googleListing();

        $check = $this->checks->run($this->app, $this->target(), 'production', $this->artifact(['$sequence' => self::RELEASED_ARTIFACT, 'versionCode' => 7]));

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::VersionNotIncreasing->value, Code::DataSafetyMissing->value], \array_column($check['issues'], 'code'));
    }

    public function testSignedArtifactNeedsNoSigningIdentity(): void
    {
        $check = $this->checks->run($this->app, $this->target(['signingIdentityId' => '']), self::TRACK, $this->artifact(['versionCode' => 1, 'signed' => true]));

        $this->assertTrue($check['ready']);
        $this->assertSame([], $check['issues']);
    }

    public function testIssuesAcrossAreasAccumulate(): void
    {
        $this->store->failures = ['app' => new NotFound('Google Play returned 404')];

        $check = $this->checks->run($this->app, $this->target(['signingIdentityId' => '']), self::TRACK);

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::StoreAppMissing->value, Code::SigningMissing->value], \array_column($check['issues'], 'code'));
    }

    /**
     * @return iterable<string, array{\Throwable}>
     */
    public static function storeFailures(): iterable
    {
        yield 'rate limited' => [new RateLimited('Google Play returned 429')];
        yield 'unavailable' => [new Unavailable('Google Play returned 503')];
        yield 'invalid' => [new Invalid('Google Play returned 400')];
        yield 'conflict' => [new Conflict('Google Play returned 409')];
    }

    #[DataProvider('storeFailures')]
    public function testStoreOutagePropagates(\Throwable $failure): void
    {
        $this->store->failures = ['app' => $failure];

        $this->expectExceptionObject($failure);

        $this->checks->run($this->app, $this->target(), self::TRACK);
    }

    #[DataProvider('storeFailures')]
    public function testStoreOutageOnTheVersionLookupPropagates(\Throwable $failure): void
    {
        $this->store->failures = ['latestVersionCode' => $failure];

        $this->expectExceptionObject($failure);

        $this->checks->run($this->app, $this->target(), self::TRACK, $this->artifact(['versionCode' => 1]));
    }

    public function testListingIsCheckedOnlyForProduction(): void
    {
        $internal = $this->checks->run($this->app, $this->target(), self::TRACK);
        $production = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($internal));
        $this->assertSame([[Code::ListingFieldMissing->value, Severity::Warning->value, 'locale']], $this->listingIssues($production));
        $this->assertTrue($production['ready'], 'The store keeps the listing it has, so a missing listing does not block.');
        $this->assertSame(['app', 'app'], $this->store->calls, 'The listing is read from the database only.');
    }

    public function testMissingListingIsReported(): void
    {
        $this->appleListing();
        $this->database->seed('distributionListings', [
            '$id' => 'other-app',
            'appInternalId' => 'another-app',
            'platform' => Platform::Android->value,
            'locale' => 'en-US',
            'fields' => self::googleFields(),
            'screenshots' => self::googleImages(),
        ]);

        $check = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame([[Code::ListingFieldMissing->value, Severity::Warning->value, 'locale']], $this->listingIssues($check), 'Listings of another platform or app do not count.');
        $listing = \array_values(\array_filter($check['issues'], static fn (array $issue): bool => $issue['code'] === Code::ListingFieldMissing->value));
        $this->assertStringContainsString('android', $listing[0]['message']);
    }

    /**
     * @return iterable<string, array{string, string, ?string}>
     */
    public static function requiredFields(): iterable
    {
        foreach ([Listing::FIELD_NAME, Listing::FIELD_SHORT_DESCRIPTION, Listing::FIELD_DESCRIPTION] as $field) {
            yield "android {$field} absent" => [Platform::Android->value, $field, null];
        }

        foreach ([Listing::FIELD_NAME, Listing::FIELD_DESCRIPTION, Listing::FIELD_KEYWORDS, Listing::FIELD_SUPPORT_URL, Listing::FIELD_PRIVACY_URL] as $field) {
            yield "ios {$field} absent" => [Platform::Ios->value, $field, null];
        }

        yield 'android name blank' => [Platform::Android->value, Listing::FIELD_NAME, '   '];
        yield 'ios description empty' => [Platform::Ios->value, Listing::FIELD_DESCRIPTION, ''];
    }

    #[DataProvider('requiredFields')]
    public function testRequiredListingFieldIsReported(string $platform, string $field, ?string $value): void
    {
        $check = $this->production($platform, static function (array $fields) use ($field, $value): array {
            unset($fields[$field]);

            return $value === null ? $fields : [...$fields, $field => $value];
        });

        $this->assertSame([[Code::ListingFieldMissing->value, Severity::Warning->value, "fields.{$field}"]], $this->listingIssues($check));
        $this->assertTrue($check['ready'], 'The store may already hold the field, so its absence only warns.');
        $this->assertStringContainsString('en-US', $this->listingMessage($check));
    }

    public function testOptionalListingFieldsAreNotRequired(): void
    {
        $google = $this->production(Platform::Android->value);
        $apple = $this->production(Platform::Ios->value, static fn (array $fields): array => \array_diff_key($fields, \array_flip([Listing::FIELD_SUBTITLE, Listing::FIELD_PROMOTIONAL_TEXT, Listing::FIELD_MARKETING_URL])));

        $this->assertSame([], $this->listingIssues($google));
        $this->assertSame([], $this->listingIssues($apple));
        $this->assertTrue($google['ready']);
        $this->assertTrue($apple['ready']);
    }

    /**
     * @return iterable<string, array{string, string, string, bool}>
     */
    public static function fieldLengths(): iterable
    {
        foreach ([Listing::FIELD_NAME, Listing::FIELD_SHORT_DESCRIPTION, Listing::FIELD_DESCRIPTION] as $field) {
            $limit = Checks::LISTING_LIMITS[$field];
            yield "android {$field} at the limit" => [Platform::Android->value, $field, \str_repeat('a', $limit), true];
            yield "android {$field} over the limit" => [Platform::Android->value, $field, \str_repeat('a', $limit + 1), false];
        }

        foreach ([Listing::FIELD_NAME, Listing::FIELD_SUBTITLE, Listing::FIELD_DESCRIPTION, Listing::FIELD_KEYWORDS, Listing::FIELD_PROMOTIONAL_TEXT] as $field) {
            $limit = Checks::LISTING_LIMITS[$field];
            yield "ios {$field} at the limit" => [Platform::Ios->value, $field, \str_repeat('a', $limit), true];
            yield "ios {$field} over the limit" => [Platform::Ios->value, $field, \str_repeat('a', $limit + 1), false];
        }

        yield 'multibyte name counted in characters' => [Platform::Ios->value, Listing::FIELD_NAME, \str_repeat('é', Checks::LISTING_LIMITS[Listing::FIELD_NAME]), true];
        yield 'multibyte keywords counted in bytes' => [Platform::Ios->value, Listing::FIELD_KEYWORDS, \str_repeat('€', 34), false];
    }

    #[DataProvider('fieldLengths')]
    public function testOverlongListingFieldIsReported(string $platform, string $field, string $value, bool $valid): void
    {
        $check = $this->production($platform, static fn (array $fields): array => [...$fields, $field => $value]);

        $this->assertSame($valid ? [] : [[Code::ListingFieldInvalid->value, Severity::Error->value, "fields.{$field}"]], $this->listingIssues($check));
        $this->assertSame($valid, $check['ready']);
    }

    /**
     * @return iterable<string, array{string, int, int, bool}>
     */
    public static function googleDimensions(): iterable
    {
        yield 'icon at size' => ['icon', 512, 512, true];
        yield 'icon off size' => ['icon', 511, 512, false];
        yield 'feature graphic at size' => ['featureGraphic', 1024, 500, true];
        yield 'feature graphic off size' => ['featureGraphic', 1000, 500, false];
        yield 'tv banner at size' => ['tvBanner', 1280, 720, true];
        yield 'tv banner rotated' => ['tvBanner', 720, 1280, false];
        yield 'phone screenshot at the minimum and the ratio' => ['phoneScreenshots', 320, 640, true];
        yield 'phone screenshot under the minimum' => ['phoneScreenshots', 319, 638, false];
        yield 'phone screenshot past the ratio' => ['phoneScreenshots', 1080, 2161, false];
        yield 'landscape phone screenshot at the maximum' => ['phoneScreenshots', 3840, 2160, true];
        yield 'phone screenshot over the maximum' => ['phoneScreenshots', 3841, 2160, false];
        yield 'tablet screenshot' => ['tenInchScreenshots', 1920, 1200, true];
        yield 'wear screenshot under the minimum' => ['wearScreenshots', 300, 300, false];
    }

    #[DataProvider('googleDimensions')]
    public function testGooglePlayImageDimensionsAreChecked(string $set, int $width, int $height, bool $valid): void
    {
        $this->googleListing(['screenshots' => [...self::googleImages(), self::image('probe', $set, $width, $height)]]);

        $check = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame($valid ? [] : [[Code::ScreenshotDimensionsInvalid->value, Severity::Error->value, 'screenshots.probe']], $this->listingIssues($check));
        $this->assertSame($valid, $check['ready']);

        if (!$valid) {
            $this->assertStringContainsString("{$width}x{$height}", $this->listingMessage($check));
        }
    }

    /**
     * @return iterable<string, array{string, bool}>
     */
    public static function attestations(): iterable
    {
        yield 'unspecified' => ['aiGeneratedStateUnspecified', false];
        yield 'not generated' => ['aiGeneratedStateNotAiGenerated', true];
        yield 'generated and attested' => ['aiGeneratedStateAiGeneratedDeveloperAttested', true];
    }

    #[DataProvider('attestations')]
    public function testUnattestedGoogleImageWarns(string $state, bool $attested): void
    {
        $images = self::googleImages();
        $images[1]['aiGeneratedState'] = $state;
        $this->googleListing(['screenshots' => $images]);

        $check = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame($attested ? [] : [[Code::ListingFieldMissing->value, Severity::Warning->value, 'screenshots.phone-2.aiGeneratedState']], $this->listingIssues($check));
        $this->assertTrue($check['ready']);
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function requiredImages(): iterable
    {
        yield 'second phone screenshot' => ['phone-2'];
        yield 'icon' => ['icon'];
        yield 'feature graphic' => ['feature'];
    }

    #[DataProvider('requiredImages')]
    public function testMissingGoogleImageWarns(string $removed): void
    {
        $this->googleListing(['screenshots' => \array_values(\array_filter(self::googleImages(), static fn (array $image): bool => $image['$id'] !== $removed))]);

        $check = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame([[Code::ListingFieldMissing->value, Severity::Warning->value, 'screenshots']], $this->listingIssues($check));
        $this->assertTrue($check['ready']);
    }

    public function testGoogleImagesAreNeededOnceAcrossLocales(): void
    {
        $this->googleListing();
        $this->googleListing(['$id' => 'android-de-DE', 'locale' => 'de-DE', 'screenshots' => []]);

        $check = $this->checks->run($this->app, $this->target(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($check), 'Google Play shows the graphics of the default language for a translation without its own.');
    }

    public function testApplePlacementGroupIsChecked(): void
    {
        $apple = $this->apple();
        $this->appleListing(['screenshots' => [...self::appleScreenshots(), self::image('probe', 'NOT_A_PLACEMENT_GROUP', 1320, 2868, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([[Code::ScreenshotSetInvalid->value, Severity::Error->value, 'screenshots.probe.set']], $this->listingIssues($check));
        $this->assertFalse($check['ready']);
        $this->assertSame(['app', 'specifications'], $apple->calls, 'The specifications are read once per check.');
    }

    /**
     * @return iterable<string, array{int, int, bool}>
     */
    public static function appleDimensions(): iterable
    {
        yield 'portrait at a listed size' => [1320, 2868, true];
        yield 'landscape at a listed size' => [2868, 1320, true];
        yield 'size of another group' => [2064, 2752, false];
    }

    #[DataProvider('appleDimensions')]
    public function testAppleScreenshotDimensionsAreChecked(int $width, int $height, bool $valid): void
    {
        $this->apple();
        $this->appleListing(['screenshots' => [...self::appleScreenshots(), self::image('probe', self::GROUP, $width, $height, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame($valid ? [] : [[Code::ScreenshotDimensionsInvalid->value, Severity::Error->value, 'screenshots.probe']], $this->listingIssues($check));
        $this->assertSame($valid, $check['ready']);

        if (!$valid) {
            $this->assertStringContainsString('1320x2868, 2868x1320', $this->listingMessage($check));
        }
    }

    /**
     * @return iterable<string, array{array<string, mixed>, bool, list<string>}>
     */
    public static function unreachedSpecifications(): iterable
    {
        yield 'no store access' => [[], false, []];
        yield 'no connection' => [['connectionId' => ''], true, []];
        yield 'invalid connection' => [['connectionId' => 'invalid-apple'], true, []];
    }

    /**
     * @param array<string, mixed> $target
     * @param list<string> $calls
     */
    #[DataProvider('unreachedSpecifications')]
    public function testAppleListingWithoutStoreSkipsSpecifications(array $target, bool $store, array $calls): void
    {
        $apple = $this->apple();
        $this->database->seed('distributionConnections', ['$id' => 'invalid-apple', 'provider' => Provider::Apple->value, 'status' => ConnectionStatus::Invalid->value, 'credentials' => []]);
        $this->appleListing(['screenshots' => [self::image('probe', 'NOT_A_PLACEMENT_GROUP', 1, 1, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget($target), self::PRODUCTION, store: $store);

        $this->assertSame([], $this->listingIssues($check));
        $this->assertSame($calls, $apple->calls);
    }

    public function testAppleSpecificationsAreSkippedWhenTheStoreRejectsTheConnection(): void
    {
        $apple = $this->apple();
        $apple->failures = ['app' => new Unauthorized('App Store Connect returned 401', credential: true)];
        $this->appleListing(['screenshots' => [self::image('probe', 'NOT_A_PLACEMENT_GROUP', 1, 1, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(['configuration' => self::EXEMPT]), self::PRODUCTION);

        $this->assertSame([Code::ConnectionUnauthorized->value, Code::PrivacyLabelsMissing->value], \array_column($check['issues'], 'code'), 'The rejected connection is reported once.');
        $this->assertSame(['app'], $apple->calls);
    }

    /**
     * @return iterable<string, array{\Throwable}>
     */
    public static function failedSpecifications(): iterable
    {
        yield 'refused' => [new Unauthorized('App Store Connect returned 403', [new Issue('FORBIDDEN_ERROR', 'The API key in use does not allow this request')])];
        yield 'unknown path' => [new NotFound('App Store Connect returned 404')];
        yield 'rejected request' => [new Invalid('App Store Connect returned 400')];
        yield 'malformed response' => [new Unavailable('App Store Connect returned a response without a data array')];
    }

    #[DataProvider('failedSpecifications')]
    public function testFailedAppleSpecificationsLeaveScreenshotsUnchecked(\Throwable $failure): void
    {
        $apple = $this->apple();
        $apple->failures['specifications'] = $failure;
        $this->appleListing(['screenshots' => [self::image('probe', 'NOT_A_PLACEMENT_GROUP', 1, 1, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(['configuration' => self::EXEMPT]), self::PRODUCTION);

        $this->assertSame([Code::PrivacyLabelsMissing->value], \array_column($check['issues'], 'code'), 'Unverified reference data must not block a submission.');
        $this->assertTrue($check['ready']);
        $this->assertSame(['app', 'specifications'], $apple->calls);
    }

    public function testRateLimitedAppleSpecificationsPropagate(): void
    {
        $apple = $this->apple();
        $apple->failures['specifications'] = new RateLimited('App Store Connect returned 429');
        $this->appleListing();

        $this->expectException(RateLimited::class);

        $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);
    }

    public function testEmptyAppleSpecificationsLeaveScreenshotsUnchecked(): void
    {
        $this->apple(new Specifications([]));
        $this->appleListing(['screenshots' => [self::image('probe', 'NOT_A_PLACEMENT_GROUP', 1, 1, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($check), 'No screenshot group means the response shape was not understood.');
        $this->assertTrue($check['ready']);
    }

    public function testAppleGroupWithoutExactSizesSkipsTheSizeCheck(): void
    {
        $this->apple(new Specifications([...self::GROUPS, 'RANGE_PROFILE' => []]));
        $this->appleListing(['screenshots' => [...self::appleScreenshots(), self::image('probe', 'RANGE_PROFILE', 1234, 2345, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($check));
        $this->assertTrue($check['ready']);
    }

    public function testAppleScreenshotMatchesEitherOrientation(): void
    {
        $this->apple(new Specifications([self::GROUP => [['width' => 1320, 'height' => 2868]]]));
        $this->appleListing(['screenshots' => [self::image('landscape', self::GROUP, 2868, 1320, null), self::image('portrait', self::GROUP, 1320, 2868, null)]]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($check), 'A landscape screenshot matches a size listed in portrait.');
        $this->assertTrue($check['ready']);
    }

    public function testAppleListingWithoutScreenshotsWarns(): void
    {
        $apple = $this->apple();
        $this->appleListing(['screenshots' => []]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([[Code::ListingFieldMissing->value, Severity::Warning->value, 'screenshots']], $this->listingIssues($check));
        $this->assertTrue($check['ready']);
        $this->assertSame(['app'], $apple->calls, 'Without screenshots there is nothing to compare with the specifications.');
    }

    public function testCompleteAppleListingIsReady(): void
    {
        $this->apple();
        $this->appleListing();
        $this->appleListing(['$id' => 'ios-ja', 'locale' => 'ja', 'screenshots' => []]);

        $check = $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);

        $this->assertSame([], $this->listingIssues($check));
        $this->assertTrue($check['ready']);
    }

    /**
     * @return iterable<string, array{list<array<string, mixed>>, bool, string|null, list<string>, string}>
     */
    public static function runners(): iterable
    {
        $labelled = ['labels' => ['xcode-26.1']];

        yield 'an online runner with the label' => [[$labelled], true, '26.1', [], ''];
        yield 'a draining runner with the label' => [[[...$labelled, 'status' => RunnerStatus::Draining->value]], true, '26.1', [], ''];
        yield 'any online runner for a target without an Xcode version' => [[$labelled], true, null, [], ''];
        yield 'no runner' => [[], true, '26.1', [Code::RunnerUnavailable->value], 'configuration.xcode'];
        yield 'no runner for a target without an Xcode version' => [[], true, null, [Code::RunnerUnavailable->value], ''];
        yield 'a runner without the label' => [[['labels' => ['xcode-26.0']]], true, '26.1', [Code::RunnerUnavailable->value], 'configuration.xcode'];
        yield 'an offline runner with the label' => [[[...$labelled, 'status' => RunnerStatus::Offline->value]], true, '26.1', [Code::RunnerUnavailable->value], 'configuration.xcode'];
        yield 'no platform database' => [[], false, '26.1', [], ''];
    }

    /**
     * @param list<array<string, mixed>> $runners
     * @param list<string> $codes
     */
    #[DataProvider('runners')]
    public function testRunnerAvailabilityIsChecked(array $runners, bool $platform, ?string $xcode, array $codes, string $field): void
    {
        $dbForPlatform = new MemoryDatabase();
        foreach ($runners as $runner) {
            $dbForPlatform->createDocument('distributionRunners', new Document([
                'name' => 'mac-mini',
                'platform' => RunnerPlatform::Macos->value,
                'status' => RunnerStatus::Online->value,
                'seenAt' => DateTime::now(),
                ...$runner,
            ]));
        }
        $checks = new Checks($this->database, new ScriptedStores($this->store), $platform ? $dbForPlatform : null);
        $configuration = $xcode === null ? self::EXEMPT : [...self::EXEMPT, 'xcode' => $xcode];

        $check = $checks->run($this->app, $this->ios(['configuration' => $configuration]), Release::TRACK_TESTFLIGHT);

        $this->assertSame($codes, \array_column($check['issues'], 'code'), \json_encode($check['issues']) ?: '');
        $this->assertSame($codes === [], $check['ready']);

        if ($codes !== []) {
            $this->assertSame(Severity::Error->value, $check['issues'][0]['severity']);
            $this->assertSame($field, $check['issues'][0]['field']);
            $this->assertFalse($check['issues'][0]['manualActionRequired']);
        }
    }

    public function testRunnerIsCheckedOnlyForIosBuilds(): void
    {
        $checks = new Checks($this->database, new ScriptedStores($this->store), new MemoryDatabase());

        $android = $checks->run($this->app, $this->target(), self::TRACK);
        $artifact = $checks->run(
            $this->app,
            $this->ios(['configuration' => [...self::EXEMPT, 'xcode' => '16.2']]),
            Release::TRACK_TESTFLIGHT,
            $this->artifact(['platform' => Platform::Ios->value, 'buildNumber' => '1.0']),
        );

        $this->assertSame([], $android['issues'], 'Android builds run on the orchestrator, not on a runner.');
        $this->assertSame([], $artifact['issues'], 'An artifact is already built, so neither a runner nor the Xcode of the target is needed.');
    }

    /**
     * @return iterable<string, array{string|null, list<string>}>
     */
    public static function xcodes(): iterable
    {
        yield 'below the minimum' => ['16.2', [Code::DeploymentTargetTooLow->value]];
        yield 'one major version below the minimum' => [(Checks::XCODE_MINIMUM - 1) . '.4', [Code::DeploymentTargetTooLow->value]];
        yield 'the minimum' => [Checks::XCODE_MINIMUM . '.0', []];
        yield 'a major version only' => [(string) Checks::XCODE_MINIMUM, []];
        yield 'above the minimum' => [(Checks::XCODE_MINIMUM + 1) . '.1', []];
        yield 'not a version' => ['beta', []];
        yield 'empty' => ['', []];
        yield 'unset' => [null, []];
    }

    /**
     * @param list<string> $codes
     */
    #[DataProvider('xcodes')]
    public function testXcodeBelowTheMinimumIsReported(?string $xcode, array $codes): void
    {
        $configuration = $xcode === null ? self::EXEMPT : [...self::EXEMPT, 'xcode' => $xcode];

        $check = $this->checks->run($this->app, $this->ios(['configuration' => $configuration]), Release::TRACK_TESTFLIGHT);

        $this->assertSame($codes, \array_column($check['issues'], 'code'), \json_encode($check['issues']) ?: '');
        $this->assertSame($codes === [], $check['ready']);

        if ($codes !== []) {
            $this->assertSame('configuration.xcode', $check['issues'][0]['field']);
            $this->assertSame(Severity::Error->value, $check['issues'][0]['severity']);
            $this->assertStringContainsString((string) Checks::XCODE_MINIMUM, $check['issues'][0]['remediation']);
        }
    }

    /**
     * @return iterable<string, array{string, string, string, string, bool}>
     */
    public static function reviews(): iterable
    {
        yield 'google review on the track' => [Platform::Android->value, self::TRACK, self::TRACK, SubmissionStatus::Reviewing->value, true];
        yield 'google review on another track' => [Platform::Android->value, Release::TRACK_BETA, self::TRACK, SubmissionStatus::Reviewing->value, false];
        yield 'google submission past review' => [Platform::Android->value, self::TRACK, self::TRACK, SubmissionStatus::Published->value, false];
        yield 'apple production review' => [Platform::Ios->value, Release::TRACK_PRODUCTION, Release::TRACK_PRODUCTION, SubmissionStatus::Reviewing->value, true];
        yield 'apple beta review' => [Platform::Ios->value, Release::TRACK_TESTFLIGHT, Release::TRACK_TESTFLIGHT, SubmissionStatus::Reviewing->value, false];
    }

    #[DataProvider('reviews')]
    public function testReviewInProgressWarns(string $platform, string $reviewed, string $track, string $status, bool $warns): void
    {
        $target = $this->database->seed('distributionTargets', $this->target(['$id' => 'reviewed', 'platform' => $platform, 'configuration' => self::EXEMPT])->getArrayCopy());
        $this->database->seed('distributionSubmissions', [
            '$id' => 'in-review',
            'targetId' => 'reviewed',
            'targetInternalId' => $target->getSequence(),
            'track' => $reviewed,
            'status' => $status,
            'external' => [],
        ]);

        $check = $this->checks->run($this->app, $target, $track);
        $reviews = \array_values(\array_filter($check['issues'], static fn (array $issue): bool => $issue['code'] === Code::StoreReviewInProgress->value));

        $this->assertTrue($check['ready'], 'A review in progress does not block: ' . \json_encode($check['issues']));
        $this->assertCount($warns ? 1 : 0, $reviews);

        if ($warns) {
            $this->assertSame(Severity::Warning->value, $reviews[0]['severity']);
            $this->assertSame('track', $reviews[0]['field']);
            $this->assertFalse($reviews[0]['manualActionRequired']);
        }
    }

    /**
     * @return iterable<string, array{Document|null, list<string>}>
     */
    public static function projects(): iterable
    {
        yield 'REST API disabled' => [new Document(['apis' => ['rest' => false]]), [Code::RestApiDisabled->value]];
        yield 'REST API enabled' => [new Document(['apis' => ['rest' => true]]), []];
        yield 'no API settings' => [new Document(['apis' => []]), []];
        yield 'no project' => [null, []];
    }

    /**
     * @param list<string> $codes
     */
    #[DataProvider('projects')]
    public function testDisabledRestApiIsReported(?Document $project, array $codes): void
    {
        $checks = new Checks($this->database, new ScriptedStores($this->store), project: $project);

        $check = $checks->run($this->app, $this->target(), self::TRACK);

        $this->assertSame($codes, \array_column($check['issues'], 'code'));
        $this->assertSame($codes === [], $check['ready']);

        if ($codes !== []) {
            $this->assertSame(Severity::Error->value, $check['issues'][0]['severity']);
            $this->assertSame('', $check['issues'][0]['field']);
            $this->assertNotSame('', $check['issues'][0]['remediation']);
        }
    }

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function disabledPlayApis(): iterable
    {
        yield 'legacy error reason' => [['errors' => [['reason' => 'accessNotConfigured', 'domain' => 'usageLimits', 'message' => 'Google Play Android Developer API has not been used in project 1 before or it is disabled.']]]];
        yield 'error info reason' => [['details' => [['@type' => 'type.googleapis.com/google.rpc.ErrorInfo', 'reason' => 'SERVICE_DISABLED', 'domain' => 'googleapis.com']]]];
    }

    /**
     * @param array<string, mixed> $error
     */
    #[DataProvider('disabledPlayApis')]
    public function testDisabledPlayApiNeedsTheRole(array $error): void
    {
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($key);
        $this->assertTrue(\openssl_pkey_export($key, $privateKey));
        $this->database->seed('distributionConnections', [
            '$id' => 'play',
            'provider' => Provider::Google->value,
            'status' => ConnectionStatus::Active->value,
            'credentials' => ['clientEmail' => 'checks@example.iam.gserviceaccount.com', 'privateKey' => $privateKey],
        ]);
        $body = \json_encode(['error' => ['code' => 403, 'message' => 'Google Play Android Developer API has not been used in project 1 before or it is disabled.', 'status' => 'PERMISSION_DENIED', ...$error]]);
        $this->assertIsString($body);
        $disabled = (new Response(403, body: (new StreamFactory())->createStream($body)))->withHeader('Content-Type', 'application/json');
        $checks = new Checks($this->database, new Stores(production: false, client: new Transport(Transport::fixture('Google/token'), $disabled)));

        $check = $checks->run($this->app, $this->target(['connectionId' => 'play']), self::TRACK);

        $this->assertFalse($check['ready']);
        $this->assertSame([Code::ConnectionRoleInsufficient->value], \array_column($check['issues'], 'code'));
        $this->assertSame('connectionId', $check['issues'][0]['field']);
        $this->assertSame(Checks::PLAY_API_DISABLED, $check['issues'][0]['remediation']);
        $this->assertTrue($check['issues'][0]['manualActionRequired']);
    }

    /**
     * @return iterable<string, array{string, string, list<string>}>
     */
    public static function manualItems(): iterable
    {
        yield 'google production' => [Platform::Android->value, Release::TRACK_PRODUCTION, [Code::DataSafetyMissing->value]];
        yield 'apple production' => [Platform::Ios->value, Release::TRACK_PRODUCTION, [Code::PrivacyLabelsMissing->value]];
        yield 'google testing' => [Platform::Android->value, self::TRACK, []];
        yield 'apple testing' => [Platform::Ios->value, Release::TRACK_TESTFLIGHT, []];
    }

    /**
     * @param list<string> $codes
     */
    #[DataProvider('manualItems')]
    public function testManualItemsWarnOnProduction(string $platform, string $track, array $codes): void
    {
        $check = $this->checks->run($this->app, $this->target(['platform' => $platform, 'configuration' => self::EXEMPT]), $track);

        $manual = \array_values(\array_filter($check['issues'], static fn (array $issue): bool => $issue['manualActionRequired']));

        $this->assertTrue($check['ready'], 'Manual items do not block.');
        $this->assertSame($codes, \array_column($manual, 'code'));

        foreach ($manual as $issue) {
            $this->assertSame(Severity::Warning->value, $issue['severity']);
            $this->assertSame($platform, $issue['platform']);
            $this->assertNotSame('', $issue['remediation']);
        }
    }

    public function testExportComplianceWarnsWithoutTheExemption(): void
    {
        $unanswered = $this->checks->run($this->app, $this->ios(), Release::TRACK_TESTFLIGHT);
        $exempt = $this->checks->run($this->app, $this->ios(['configuration' => self::EXEMPT]), Release::TRACK_TESTFLIGHT);

        $this->assertTrue($unanswered['ready']);
        $this->assertSame([Code::ExportComplianceMissing->value], \array_column($unanswered['issues'], 'code'));
        $this->assertSame('configuration.' . Stores::CONFIGURATION_ENCRYPTION, $unanswered['issues'][0]['field']);
        $this->assertSame(Severity::Warning->value, $unanswered['issues'][0]['severity']);
        $this->assertTrue($unanswered['issues'][0]['manualActionRequired']);
        $this->assertSame([], $exempt['issues']);
    }

    /**
     * @param array<string, mixed> $external
     */
    private function sibling(string $connectionId, array $external, string $status = 'uploading', string $identifier = self::PACKAGE): void
    {
        $connection = $this->database->getDocument('distributionConnections', $connectionId);
        $sibling = $this->database->seed('distributionTargets', [
            '$id' => 'sibling-target',
            'platform' => Platform::Android->value,
            'identifier' => $identifier,
            'connectionId' => $connectionId,
            'connectionInternalId' => $connection->getSequence(),
        ]);
        $this->database->seed('distributionSubmissions', [
            '$id' => 'sibling',
            'targetId' => 'sibling-target',
            'targetInternalId' => $sibling->getSequence(),
            'status' => $status,
            'external' => $external,
        ]);
    }

    private function released(string $artifactInternalId, int $versionCode): void
    {
        $this->sibling('connection', ['packageName' => self::PACKAGE, 'editId' => 'edit-1', 'versionCode' => $versionCode, 'committed' => true], 'published');
        $this->database->updateDocument('distributionSubmissions', 'sibling', new Document(['step' => 'settled', 'artifactInternalId' => $artifactInternalId]));
    }

    /**
     * @param array{ready: bool, issues: list<array<string, mixed>>} $check
     * @return list<array{string, string, string}>
     */
    private function listingIssues(array $check): array
    {
        $codes = \array_map(static fn (Code $code): string => $code->value, self::LISTING_CODES);

        return \array_values(\array_map(
            static fn (array $issue): array => [$issue['code'], $issue['severity'], $issue['field']],
            \array_filter($check['issues'], static fn (array $issue): bool => \in_array($issue['code'], $codes, true)),
        ));
    }

    /**
     * @param array{ready: bool, issues: list<array<string, mixed>>} $check
     */
    private function listingMessage(array $check): string
    {
        $codes = \array_map(static fn (Code $code): string => $code->value, self::LISTING_CODES);

        foreach ($check['issues'] as $issue) {
            if (\in_array($issue['code'], $codes, true)) {
                return (string) $issue['message'];
            }
        }

        $this->fail('No listing issue was reported.');
    }

    /**
     * @param (\Closure(array<string, string>): array<string, string>)|null $fields
     * @return array{ready: bool, issues: list<array<string, mixed>>}
     */
    private function production(string $platform, ?\Closure $fields = null): array
    {
        if ($platform === Platform::Ios->value) {
            $this->apple();
            $this->appleListing(['fields' => $fields === null ? self::appleFields() : $fields(self::appleFields())]);

            return $this->checks->run($this->app, $this->iosTarget(), self::PRODUCTION);
        }

        $this->googleListing(['fields' => $fields === null ? self::googleFields() : $fields(self::googleFields())]);

        return $this->checks->run($this->app, $this->target(), self::PRODUCTION);
    }

    private function apple(?Specifications $specifications = null): SpecifiedApple
    {
        $this->database->seed('distributionConnections', ['$id' => 'apple', 'provider' => Provider::Apple->value, 'status' => ConnectionStatus::Active->value, 'credentials' => []]);
        $apple = new SpecifiedApple(self::$privateKey, $specifications ?? new Specifications(self::GROUPS));
        $this->checks = new Checks($this->database, new ScriptedStores($apple));

        return $apple;
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function iosTarget(array $attributes = []): Document
    {
        return $this->target(['platform' => Platform::Ios->value, 'identifier' => 'io.example.ios', 'connectionId' => 'apple', ...$attributes]);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function googleListing(array $attributes = []): void
    {
        $this->database->seed('distributionListings', [
            '$id' => 'android-en-US',
            'appInternalId' => $this->app->getSequence(),
            'platform' => Platform::Android->value,
            'locale' => 'en-US',
            'fields' => self::googleFields(),
            'screenshots' => self::googleImages(),
            ...$attributes,
        ]);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function appleListing(array $attributes = []): void
    {
        $this->database->seed('distributionListings', [
            '$id' => 'ios-en-US',
            'appInternalId' => $this->app->getSequence(),
            'platform' => Platform::Ios->value,
            'locale' => 'en-US',
            'fields' => self::appleFields(),
            'screenshots' => self::appleScreenshots(),
            ...$attributes,
        ]);
    }

    /**
     * @return array<string, string>
     */
    private static function googleFields(): array
    {
        return [
            Listing::FIELD_NAME => 'App',
            Listing::FIELD_SHORT_DESCRIPTION => 'Ship faster.',
            Listing::FIELD_DESCRIPTION => 'Build, sign and ship from one place.',
        ];
    }

    /**
     * @return array<string, string>
     */
    private static function appleFields(): array
    {
        return [
            Listing::FIELD_NAME => 'App',
            Listing::FIELD_SUBTITLE => 'Ship faster',
            Listing::FIELD_DESCRIPTION => 'Build, sign and ship from one place.',
            Listing::FIELD_KEYWORDS => 'build,ship',
            Listing::FIELD_PROMOTIONAL_TEXT => 'Now with listings.',
            Listing::FIELD_SUPPORT_URL => 'https://example.com/support',
            Listing::FIELD_MARKETING_URL => 'https://example.com',
            Listing::FIELD_PRIVACY_URL => 'https://example.com/privacy',
        ];
    }

    /**
     * @return list<array<string, mixed>>
     */
    private static function googleImages(): array
    {
        return [
            self::image('phone-1', 'phoneScreenshots', 1080, 1920),
            self::image('phone-2', 'phoneScreenshots', 1080, 1920),
            self::image('icon', 'icon', 512, 512),
            self::image('feature', 'featureGraphic', 1024, 500),
        ];
    }

    /**
     * @return list<array<string, mixed>>
     */
    private static function appleScreenshots(): array
    {
        return [
            self::image('iphone-1', self::GROUP, 1320, 2868, null),
            self::image('iphone-2', self::GROUP, 2868, 1320, null),
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private static function image(string $id, string $set, int $width, int $height, ?string $aiGeneratedState = self::ATTESTED): array
    {
        return \array_filter([
            '$id' => $id,
            'set' => $set,
            'path' => "listings/listing/{$id}.png",
            'size' => 1024,
            'width' => $width,
            'height' => $height,
            'digest' => \hash('sha256', $id),
            'aiGeneratedState' => $aiGeneratedState,
        ], static fn (mixed $value): bool => $value !== null);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function target(array $attributes = []): Document
    {
        return new Document([
            '$id' => 'target',
            'appId' => 'app',
            'platform' => Platform::Android->value,
            'identifier' => self::PACKAGE,
            'connectionId' => 'connection',
            'signingIdentityId' => 'keystore',
            'track' => self::TRACK,
            ...$attributes,
        ]);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function ios(array $attributes = []): Document
    {
        return $this->target(['platform' => Platform::Ios->value, ...$attributes]);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function artifact(array $attributes): Document
    {
        return new Document([
            '$id' => 'artifact',
            'platform' => Platform::Android->value,
            'identifier' => self::PACKAGE,
            'status' => ArtifactStatus::Ready->value,
            'signed' => true,
            ...$attributes,
        ]);
    }
}
