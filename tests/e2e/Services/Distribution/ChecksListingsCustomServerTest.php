<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Appwrite\ID;
use CURLFile;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Distribution\Signing\Keystore;

final class ChecksListingsCustomServerTest extends Scope
{
    use DistributionBase;
    use MockStores;
    use ProjectCustom;
    use SideServer;

    private const string ATTESTED = 'aiGeneratedStateNotAiGenerated';

    private const string UNATTESTED = 'aiGeneratedStateUnspecified';

    private const string GROUP = 'IPHONE_DYNAMIC_ISLAND_LARGE_PROFILE';

    private const array CODES = [
        'listing_field_missing',
        'listing_field_invalid',
        'screenshot_set_invalid',
        'screenshot_dimensions_invalid',
    ];

    public function testCreateCheckProductionListing(): void
    {
        $signingIdentity = $this->createKeystoreIdentity(Keystore::generate('upload', ['CN' => 'Appwrite Test']));
        $this->assertSame(201, $signingIdentity['headers']['status-code']);

        $identifier = 'io.appwrite.distribution.listing' . \uniqid();
        $serviceAccount = $this->seedGoogleServiceAccount();
        $connection = $this->createGoogleConnection(['serviceAccount' => $serviceAccount]);
        $this->assertSame(201, $connection['headers']['status-code']);
        $this->seedGoogleApplication($identifier, $serviceAccount['client_email']);

        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, [
            'platform' => 'android',
            'identifier' => $identifier,
            'connectionId' => $connection['body']['$id'],
            'signingIdentityId' => $signingIdentity['body']['$id'],
            'track' => 'production',
        ]);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $missing = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'production']);
        $this->assertSame(200, $missing['headers']['status-code'], \json_encode($missing['body']));
        $this->assertTrue($missing['body']['ready'], 'The store keeps the listing it has, so a missing listing only warns.');
        $this->assertSame([['listing_field_missing', 'warning', 'locale']], $this->listingIssues($missing));

        $internal = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'internal']);
        $this->assertSame(200, $internal['headers']['status-code']);
        $this->assertSame([], $this->listingIssues($internal), 'Only production syncs the listing.');

        $listing = $this->createListing($appId, 'android', ['name' => \str_repeat('a', 31)]);
        $this->assertSame(201, $listing['headers']['status-code'], \json_encode($listing['body']));
        $listingId = $listing['body']['$id'];

        $phoneId = ID::unique();
        $featureId = ID::unique();
        $unattestedId = ID::unique();
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, $phoneId, $this->image(1080, 1920), 'phoneScreenshots', self::ATTESTED)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, $featureId, $this->image(1000, 500), 'featureGraphic', self::ATTESTED)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, $unattestedId, $this->image(1080, 1920), 'phoneScreenshots', self::UNATTESTED)['headers']['status-code']);

        $incomplete = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'production']);
        $this->assertSame(200, $incomplete['headers']['status-code']);
        $this->assertFalse($incomplete['body']['ready']);
        $this->assertSame([
            ['listing_field_missing', 'warning', 'fields.shortDescription'],
            ['listing_field_missing', 'warning', 'fields.description'],
            ['listing_field_invalid', 'error', 'fields.name'],
            ['screenshot_dimensions_invalid', 'error', 'screenshots.' . $featureId],
            ['listing_field_missing', 'warning', 'screenshots.' . $unattestedId . '.aiGeneratedState'],
            ['listing_field_missing', 'warning', 'screenshots'],
        ], $this->listingIssues($incomplete));

        foreach ($incomplete['body']['issues'] as $issue) {
            $this->assertSame('android', $issue['platform']);
            $this->assertNotEmpty($issue['message']);
            $this->assertNotEmpty($issue['remediation']);
        }

        $updated = $this->client->call(Client::METHOD_PATCH, '/distribution/apps/' . $appId . '/listings/' . $listingId, $this->headers(), [
            'fields' => [
                'name' => 'Appwrite',
                'shortDescription' => 'Build fast.',
                'description' => 'Build like a team of hundreds.',
            ],
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(204, $this->deleteListingScreenshot($appId, $listingId, $featureId)['headers']['status-code']);
        $this->assertSame(204, $this->deleteListingScreenshot($appId, $listingId, $unattestedId)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, ID::unique(), $this->image(1024, 500), 'featureGraphic', self::ATTESTED)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, ID::unique(), $this->image(512, 512), 'icon', self::ATTESTED)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, ID::unique(), $this->image(1080, 1920), 'phoneScreenshots', self::ATTESTED)['headers']['status-code']);

        $complete = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'production']);
        $this->assertSame(200, $complete['headers']['status-code']);
        $this->assertSame([], $this->listingIssues($complete));
        $this->assertTrue($complete['body']['ready'], \json_encode($complete['body']['issues']));

        $uploads = $this->googleUploads($identifier);
        $this->assertSame(0, $uploads['sessions'], 'A check opened an upload session.');
    }

    public function testCreateCheckAppleScreenshotDimensions(): void
    {
        $identifier = 'io.appwrite.distribution.listing.ios' . \uniqid();
        $key = $this->seedAppleKey();
        $this->seedAppleApp($key['issuerId'], $identifier);
        $connection = $this->createAppleConnection([], $key);
        $this->assertSame(201, $connection['headers']['status-code']);

        $app = $this->createApp(['framework' => 'ios']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];

        $target = $this->createTarget($appId, [
            'platform' => 'ios',
            'identifier' => $identifier,
            'connectionId' => $connection['body']['$id'],
            'track' => 'production',
        ]);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];

        $listing = $this->createListing($appId, 'ios', [
            'name' => 'Appwrite',
            'description' => 'Build like a team of hundreds.',
            'keywords' => 'backend,database',
            'supportUrl' => 'https://appwrite.io/support',
            'privacyUrl' => 'https://appwrite.io/privacy',
        ]);
        $this->assertSame(201, $listing['headers']['status-code'], \json_encode($listing['body']));
        $listingId = $listing['body']['$id'];

        $wrongId = ID::unique();
        $unknownId = ID::unique();
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, ID::unique(), $this->image(1320, 2868), self::GROUP)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, $wrongId, $this->image(2064, 2752), self::GROUP)['headers']['status-code']);
        $this->assertSame(201, $this->createListingScreenshot($appId, $listingId, $unknownId, $this->image(1320, 2868), 'NOT_A_PLACEMENT_GROUP')['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $testflight = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'testflight']);
        $this->assertSame(200, $testflight['headers']['status-code'], \json_encode($testflight['body']));
        $this->assertSame([], $this->listingIssues($testflight));

        $invalid = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'production']);
        $this->assertSame(200, $invalid['headers']['status-code'], \json_encode($invalid['body']));
        $this->assertFalse($invalid['body']['ready']);
        $this->assertSame([
            ['screenshot_dimensions_invalid', 'error', 'screenshots.' . $wrongId],
            ['screenshot_set_invalid', 'error', 'screenshots.' . $unknownId . '.set'],
        ], $this->listingIssues($invalid));

        $this->assertSame(204, $this->deleteListingScreenshot($appId, $listingId, $wrongId)['headers']['status-code']);
        $this->assertSame(204, $this->deleteListingScreenshot($appId, $listingId, $unknownId)['headers']['status-code']);

        $valid = $this->createCheck($appId, ['targetId' => $targetId, 'track' => 'production']);
        $this->assertSame(200, $valid['headers']['status-code']);
        $this->assertSame([], $this->listingIssues($valid), \json_encode($valid['body']['issues']));
    }

    /**
     * @param array<string, mixed> $check
     * @return list<array{string, string, string}>
     */
    private function listingIssues(array $check): array
    {
        $issues = \array_filter($check['body']['issues'] ?? [], fn (array $issue): bool => \in_array($issue['code'], self::CODES, true));

        return \array_values(\array_map(fn (array $issue): array => [$issue['code'], $issue['severity'], $issue['field']], $issues));
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    private function createCheck(string $appId, array $params): array
    {
        return $this->client->call(Client::METHOD_POST, '/distribution/apps/' . $appId . '/checks', $this->headers(), $params);
    }

    /**
     * @param array<string, string> $fields
     * @return array<string, mixed>
     */
    private function createListing(string $appId, string $platform, array $fields): array
    {
        return $this->client->call(Client::METHOD_POST, '/distribution/apps/' . $appId . '/listings', $this->headers(), [
            'listingId' => ID::unique(),
            'platform' => $platform,
            'locale' => 'en-US',
            'fields' => $fields,
        ]);
    }

    /**
     * @return array<string, mixed>
     */
    private function createListingScreenshot(string $appId, string $listingId, string $screenshotId, string $content, string $set, ?string $aiGeneratedState = null): array
    {
        return $this->client->call(Client::METHOD_POST, '/distribution/apps/' . $appId . '/listings/' . $listingId . '/screenshots', [...$this->headers(), 'content-type' => 'multipart/form-data'], [
            ...\array_filter([
                'screenshotId' => $screenshotId,
                'set' => $set,
                'aiGeneratedState' => $aiGeneratedState,
            ], fn (?string $value): bool => $value !== null),
            'file' => new CURLFile('data://image/png;base64,' . \base64_encode($content), 'image/png', 'screenshot.png'),
        ]);
    }

    /**
     * @return array<string, mixed>
     */
    private function deleteListingScreenshot(string $appId, string $listingId, string $screenshotId): array
    {
        return $this->client->call(Client::METHOD_DELETE, '/distribution/apps/' . $appId . '/listings/' . $listingId . '/screenshots/' . $screenshotId, $this->headers());
    }

    private function image(int $width, int $height): string
    {
        $canvas = \imagecreatetruecolor($width, $height);
        $this->assertNotFalse($canvas);
        \imagefill($canvas, 0, 0, \random_int(0, 0xFFFFFF));

        \ob_start();
        $this->assertTrue(\imagepng($canvas));

        return (string) \ob_get_clean();
    }
}
