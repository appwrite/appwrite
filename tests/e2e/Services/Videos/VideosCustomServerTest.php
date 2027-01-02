<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use Appwrite\Platform\Modules\Mock\Http\Mock\Tests\Videos\Axinom\Licenses\Create as AxinomLicenseMock;
use Appwrite\Platform\Modules\Videos\Base;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Scopes\VideoCustom;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\System\System;

use function Swoole\Coroutine\run;

final class VideosCustomServerTest extends Scope
{
    use SideServer;
    use VideoCustom;

    /** Videos one caller may create, captions one video may add and renditions one video may encode in an hour. */
    private const int VIDEO_LIMIT = 10;
    private const int CAPTION_LIMIT = 30;
    private const int RENDITION_LIMIT = 15;

    private function headers(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    // ---------------------------------------------------------------- profiles

    /**
     * VideoCustom creates the encoding ladder after each project, otherwise no
     * rendition can be requested.
     */
    public function testListProfiles(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(6, $response['body']['total']);

        $names = \array_column($response['body']['profiles'], 'name');
        $this->assertEquals(['360p', '480p', '576p', '720p', '1080p', '2160p'], $names);

        $heights = \array_column($response['body']['profiles'], 'height');
        $this->assertSame([360, 480, 576, 720, 1080, 2160], $heights);

        foreach ($response['body']['profiles'] as $profile) {
            $this->assertEquals('h264', $profile['codec']);
            $this->assertIsInt($profile['videoBitRate']);
            $this->assertIsInt($profile['audioBitRate']);
            $this->assertIsInt($profile['width']);
            $this->assertIsInt($profile['height']);
            $this->assertNotEmpty($profile['$createdAt']);
        }

        $withoutTotal = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'total' => false,
        ]);
        $this->assertEquals(200, $withoutTotal['headers']['status-code']);
        $this->assertEquals(0, $withoutTotal['body']['total']);
        $this->assertEquals(
            \array_column($response['body']['profiles'], '$id'),
            \array_column($withoutTotal['body']['profiles'], '$id')
        );
    }

    public function testListProfilesTotalCountsEveryProfile(): void
    {
        $page = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
        ]);
        $this->assertEquals(200, $page['headers']['status-code']);
        $this->assertSame(['360p'], \array_column($page['body']['profiles'], 'name'));
        $this->assertEquals(6, $page['body']['total'], 'total counts every profile, not the page');

        $uncounted = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
            'total' => false,
        ]);
        $this->assertEquals(200, $uncounted['headers']['status-code']);
        $this->assertSame(['360p'], \array_column($uncounted['body']['profiles'], 'name'));
        $this->assertEquals(0, $uncounted['body']['total']);
    }

    public function testCreateProfile(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => 'e2e-480p',
            // Distinct from the 480p rung so the unique geometry+codec index passes.
            'videoBitRate' => 2101000,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('e2e-480p', $response['body']['name']);
        $this->assertEquals('h264', $response['body']['codec']);
        $this->assertEquals(2101000, $response['body']['videoBitRate']);
        $this->assertEquals(854, $response['body']['width']);

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $response['body']['$id'], $this->headers());

        $profileId = 'profile-' . \uniqid();
        $custom = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => $profileId,
            'name' => 'e2e-custom-id',
            'videoBitRate' => 2105000,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ]);
        $this->assertEquals(201, $custom['headers']['status-code']);
        $this->assertSame($profileId, $custom['body']['$id']);

        // Different geometry, so only the ID collides.
        $duplicate = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => $profileId,
            'name' => 'e2e-custom-id-duplicate',
            'videoBitRate' => 2106000,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ]);
        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertSame('video_profile_already_exists', $duplicate['body']['type']);

        $stored = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(200, $stored['headers']['status-code']);
        $this->assertSame('e2e-custom-id', $stored['body']['name']);
        $this->assertSame(2105000, $stored['body']['videoBitRate']);

        $byRate = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::equal('videoBitRate', [2105000])->toString()],
        ]);
        $this->assertEquals(200, $byRate['headers']['status-code']);
        $this->assertSame([$profileId], \array_column($byRate['body']['profiles'], '$id'));

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->headers());
    }

    public function testGetProfile(): void
    {
        $profileId = $this->createProfile('e2e-get', 2102000);

        $response = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($profileId, $response['body']['$id']);
        $this->assertEquals('e2e-get', $response['body']['name']);
        $this->assertEquals('h264', $response['body']['codec']);

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->headers());
    }

    public function testUpdateProfile(): void
    {
        $profileId = $this->createProfile('e2e-update', 2103000);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $profileId, $this->headers(), [
            'name' => 'e2e-update-renamed',
            'videoBitRate' => 2203000,
            'audioBitRate' => 96000,
            'width' => 854,
            'height' => 480,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('e2e-update-renamed', $response['body']['name']);
        $this->assertEquals(2203000, $response['body']['videoBitRate']);
        $this->assertEquals(96000, $response['body']['audioBitRate']);
        $this->assertEquals('h264', $response['body']['codec']);

        $renamedName = 'renamedprofile' . \uniqid();
        $renamed = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $profileId, $this->headers(), [
            'name' => $renamedName,
        ]);
        $this->assertEquals(200, $renamed['headers']['status-code']);

        $stored = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(200, $stored['headers']['status-code']);
        $this->assertSame($renamedName, $stored['body']['name']);
        $this->assertSame(2203000, $stored['body']['videoBitRate']);
        $this->assertSame(96000, $stored['body']['audioBitRate']);
        $this->assertSame(854, $stored['body']['width']);
        $this->assertSame(480, $stored['body']['height']);
        $this->assertSame('h264', $stored['body']['codec']);

        $found = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::search('search', $renamedName)->toString()],
        ]);
        $this->assertEquals(200, $found['headers']['status-code']);
        $this->assertContains($profileId, \array_column($found['body']['profiles'], '$id'));

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->headers());
    }

    /**
     * Create and update share one set of bounds; the pre-merge controller
     * validated them against different ranges.
     */
    public function testProfileValidation(): void
    {
        $invalid = [
            ['videoBitRate' => 99999000, 'audioBitRate' => 64000, 'width' => 854, 'height' => 480],
            ['videoBitRate' => 2100000, 'audioBitRate' => 99999000, 'width' => 854, 'height' => 480],
            ['videoBitRate' => 2100000, 'audioBitRate' => 64000, 'width' => 1, 'height' => 480],
            ['videoBitRate' => 2100000, 'audioBitRate' => 64000, 'width' => 854, 'height' => 99999],
        ];

        foreach ($invalid as $params) {
            $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), \array_merge(['profileId' => Id::unique(), 'name' => 'bad'], $params));
            $this->assertEquals(400, $response['headers']['status-code']);
        }

        // Bitrates are bits per second in whole kilobits, the unit encoders take.
        $profileId = 'fractional-' . \uniqid();
        $fractional = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => $profileId,
            'name' => 'fractional',
            'videoBitRate' => 890500,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ]);
        $this->assertEquals(400, $fractional['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $fractional['body']['type']);

        $missing = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(404, $missing['headers']['status-code']);

        // Odd dimensions cannot be encoded as 4:2:0, so they are refused up front
        // instead of failing every later encode.
        $odd = [
            ['width' => 641, 'height' => 360],
            ['width' => 640, 'height' => 361],
        ];

        foreach ($odd as $dimensions) {
            $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), \array_merge([
                'profileId' => Id::unique(),
                'name' => 'e2e-odd',
                'videoBitRate' => 2105000,
                'audioBitRate' => 64000,
            ], $dimensions));
            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('general_argument_invalid', $response['body']['type']);
        }

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $this->assertNotContains('e2e-odd', \array_column($profiles['body']['profiles'], 'name'), 'Odd-dimension profile was stored');

        $profileId = $this->createProfile('e2e-odd-update', 2106000);

        foreach ($odd as $dimensions) {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $profileId, $this->headers(), \array_merge([
                'name' => 'e2e-odd-update',
                'videoBitRate' => 2106000,
                'audioBitRate' => 64000,
            ], $dimensions));
            $this->assertEquals(400, $response['headers']['status-code']);
            $this->assertEquals('general_argument_invalid', $response['body']['type']);
        }

        $stored = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(200, $stored['headers']['status-code']);
        $this->assertSame(854, $stored['body']['width']);
        $this->assertSame(480, $stored['body']['height']);

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->headers());
    }

    public function testDeleteProfile(): void
    {
        $profileId = $this->createProfile('e2e-delete', 2104000);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_profile_not_found', $response['body']['type']);
    }

    public function testListCodecs(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/videos/codecs', $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['total']);
        $this->assertCount(1, $response['body']['codecs']);

        $codec = $response['body']['codecs'][0];
        $this->assertEquals('h264', $codec['$id']);
        $this->assertEquals('H.264', $codec['name']);
        $this->assertEqualsCanonicalizing(['hls', 'dash', 'cmaf'], $codec['outputs']);
        $this->assertArrayNotHasKey('enabled', $codec);

        $ids = \array_column($response['body']['codecs'], '$id');
        $this->assertNotContains('hevc', $ids);
        $this->assertNotContains('vp9', $ids);
    }

    public function testListCodecsWithQueries(): void
    {
        $list = fn (array $queries) => $this->client->call(Client::METHOD_GET, '/videos/codecs', $this->headers(), [
            'queries' => \array_map(fn (Query $query) => $query->toString(), $queries),
        ]);

        // Test for SUCCESS
        $match = $list([Query::equal('name', ['H.264'])]);
        $this->assertEquals(200, $match['headers']['status-code']);
        $this->assertEquals(['h264'], \array_column($match['body']['codecs'], '$id'));
        $this->assertEquals(1, $match['body']['total']);

        $none = $list([Query::equal('name', ['VP9'])]);
        $this->assertEquals(200, $none['headers']['status-code']);
        $this->assertCount(0, $none['body']['codecs']);
        $this->assertEquals(0, $none['body']['total']);

        $uncounted = $this->client->call(Client::METHOD_GET, '/videos/codecs', $this->headers(), ['total' => false]);
        $this->assertEquals(200, $uncounted['headers']['status-code']);
        $this->assertEquals(0, $uncounted['body']['total']);
        $this->assertCount(1, $uncounted['body']['codecs']);

        // Test for FAILURE
        $unknown = $list([Query::equal('enabled', [true])]);
        $this->assertEquals(400, $unknown['headers']['status-code']);
    }

    /**
     * The list returns every codec; one ladder is a Query.equal('codec', [...])
     * filter. Only h264 is enabled here, so no hevc or vp9 profile can exist.
     */
    #[Group('projectReads')]
    public function testListProfilesByCodec(): void
    {
        $all = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $this->assertEquals(200, $all['headers']['status-code']);
        $this->assertRustRead($all);
        $allIds = \array_column($all['body']['profiles'], '$id');
        $this->assertNotEmpty($allIds);
        $this->assertEquals(\count($allIds), $all['body']['total']);

        $h264 = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::equal('codec', ['h264'])->toString()],
        ]);
        $this->assertEquals(200, $h264['headers']['status-code']);
        $this->assertSame($allIds, \array_column($h264['body']['profiles'], '$id'));
        $this->assertEquals($all['body']['total'], $h264['body']['total']);
        $this->assertSame(['h264'], \array_values(\array_unique(\array_column($h264['body']['profiles'], 'codec'))));

        $other = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::equal('codec', ['hevc', 'vp9'])->toString()],
        ]);
        $this->assertEquals(200, $other['headers']['status-code']);
        $this->assertSame([], $other['body']['profiles']);
        $this->assertEquals(0, $other['body']['total']);

        // The removed codec param is no longer declared, so it is ignored rather than filtering.
        $legacy = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'codec' => 'vp9',
        ]);
        $this->assertEquals(200, $legacy['headers']['status-code']);
        $this->assertSame($allIds, \array_column($legacy['body']['profiles'], '$id'));

        $tall = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [
                Query::equal('codec', ['h264'])->toString(),
                Query::greaterThanEqual('height', 1080)->toString(),
            ],
        ]);
        $this->assertEquals(200, $tall['headers']['status-code']);
        $this->assertNotEmpty($tall['body']['profiles']);
        $this->assertEquals(\count($tall['body']['profiles']), $tall['body']['total']);
        foreach ($tall['body']['profiles'] as $profile) {
            $this->assertGreaterThanOrEqual(1080, $profile['height']);
        }

        $unknown = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [Query::equal('codecs', ['h264'])->toString()],
        ]);
        $this->assertEquals(400, $unknown['headers']['status-code']);
    }

    /**
     * Full-text search is Query.search('search', term) inside queries. The term
     * filters the project ladder and custom profiles; name is also filterable.
     */
    public function testListProfilesBySearch(): void
    {
        $matchName = 'zephyrprofile' . \uniqid();
        $otherName = 'quasarprofile' . \uniqid();

        $match = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => $matchName,
            'videoBitRate' => 731000,
            'audioBitRate' => 48000,
            'width' => 426,
            'height' => 240,
        ]);
        $this->assertEquals(201, $match['headers']['status-code']);

        $other = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => $otherName,
            'videoBitRate' => 732000,
            'audioBitRate' => 48000,
            'width' => 426,
            'height' => 240,
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);

        $found = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [
                Query::search('search', $matchName)->toString(),
            ],
        ]);
        $this->assertEquals(200, $found['headers']['status-code']);
        $foundIds = \array_column($found['body']['profiles'], '$id');
        $this->assertContains($match['body']['$id'], $foundIds);
        $this->assertNotContains($other['body']['$id'], $foundIds);
        $this->assertEquals([$matchName], \array_column($found['body']['profiles'], 'name'));

        $missing = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [
                Query::search('search', 'nomatchprofile' . \uniqid())->toString(),
            ],
        ]);
        $this->assertEquals(200, $missing['headers']['status-code']);
        $this->assertEquals(0, $missing['body']['total']);
        $this->assertSame([], $missing['body']['profiles']);

        $byName = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers(), [
            'queries' => [
                Query::equal('name', [$matchName])->toString(),
            ],
        ]);
        $this->assertEquals(200, $byName['headers']['status-code']);
        $this->assertSame([$match['body']['$id']], \array_column($byName['body']['profiles'], '$id'));
        $this->assertEquals(1, $byName['body']['total']);

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $match['body']['$id'], $this->headers());
        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $other['body']['$id'], $this->headers());
    }

    public function testCreateProfileCodecs(): void
    {
        $omit = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => 'codec-omit-' . \uniqid(),
            'videoBitRate' => 900000,
            'audioBitRate' => 64000,
            'width' => 642,
            'height' => 362,
        ]);
        $this->assertEquals(201, $omit['headers']['status-code']);
        $this->assertEquals('h264', $omit['body']['codec']);

        // Known but disabled codecs pass the enum and are refused by the action.
        foreach (['hevc' => 'video_codec_disabled', 'vp9' => 'video_codec_disabled', 'av1' => 'general_argument_invalid'] as $codec => $type) {
            $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
                'profileId' => Id::unique(),
                'name' => 'codec-' . $codec . '-' . \uniqid(),
                'videoBitRate' => 890000,
                'audioBitRate' => 64000,
                'width' => 640,
                'height' => 360,
                'codec' => $codec,
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], $codec);
            $this->assertEquals($type, $response['body']['type'], $codec);
        }

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $omit['body']['$id'], $this->headers());
    }

    /**
     * One profile per width, height, bitrates, and codec. A duplicate create or
     * an update onto that combination is rejected. The name may still match.
     */
    public function testProfileUniqueGeometry(): void
    {
        $payload = [
            'videoBitRate' => 701000,
            'audioBitRate' => 48000,
            'width' => 426,
            'height' => 240,
        ];

        $first = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), \array_merge($payload, [
            'profileId' => Id::unique(),
            'name' => 'unique-a-' . \uniqid(),
        ]));
        $this->assertEquals(201, $first['headers']['status-code']);

        $duplicate = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), \array_merge($payload, [
            'profileId' => Id::unique(),
            'name' => 'unique-b-' . \uniqid(),
        ]));
        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals('video_profile_already_exists', $duplicate['body']['type']);

        $other = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => 'unique-c-' . \uniqid(),
            'videoBitRate' => 702000,
            'audioBitRate' => 48000,
            'width' => 426,
            'height' => 240,
        ]);
        $this->assertEquals(201, $other['headers']['status-code']);

        $conflict = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $other['body']['$id'], $this->headers(), \array_merge($payload, [
            'name' => 'unique-c-updated',
        ]));
        $this->assertEquals(409, $conflict['headers']['status-code']);
        $this->assertEquals('video_profile_already_exists', $conflict['body']['type']);

        // A partial update is checked against the merged profile, not just the passed fields.
        $partial = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $other['body']['$id'], $this->headers(), [
            'videoBitRate' => 701000,
        ]);
        $this->assertEquals(409, $partial['headers']['status-code']);
        $this->assertEquals('video_profile_already_exists', $partial['body']['type']);

        $unchanged = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $other['body']['$id'], $this->headers());
        $this->assertSame(702000, $unchanged['body']['videoBitRate']);

        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $first['body']['$id'], $this->headers());
        $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $other['body']['$id'], $this->headers());
    }

    // ------------------------------------------------------------------ videos

    public function testCreateVideoRejectsNonVideoFile(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('video_not_valid', $response['body']['type']);
    }

    public function testCreateVideo(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals($this->getVideoBucket()['$id'], $response['body']['bucketId']);
        $this->assertEquals($this->getVideoFile()['$id'], $response['body']['fileId']);
        $this->assertEquals($this->getVideoFile()['sizeOriginal'], $response['body']['size']);
        $this->assertSame([], $response['body']['$permissions'] ?? null);
        $this->assertArrayNotHasKey('status', $response['body']);
        $this->assertArrayNotHasKey('chunksTotal', $response['body']);
        $this->assertArrayNotHasKey('chunksUploaded', $response['body']);
        $this->assertNotEmpty($response['body']['name']);
        $this->assertSame(0, (int) ($response['body']['duration'] ?? 0));
        $this->assertSame(0, (int) ($response['body']['width'] ?? 0));
        $this->assertSame('pending', $response['body']['timelineStatus']);
        $this->assertSame('', $response['body']['timelineError']);
        $this->assertSame([], $response['body']['renditions'] ?? null);

        $videoId = 'video-' . \uniqid();
        $custom = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => $videoId,
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'Custom ID',
        ]);
        $this->assertEquals(201, $custom['headers']['status-code']);
        $this->assertSame($videoId, $custom['body']['$id']);

        $duplicate = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => $videoId,
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'Custom ID duplicate',
        ]);
        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertSame('video_already_exists', $duplicate['body']['type']);

        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(200, $stored['headers']['status-code']);
        $this->assertSame('Custom ID', $stored['body']['name']);
        $this->assertSame($custom['body']['$createdAt'], $stored['body']['$createdAt']);
    }

    public function testVideoIsProbedByJob(): void
    {
        $videoId = $this->createVideo();

        $body = $this->waitForVideoProbed($videoId);

        $this->assertGreaterThan(0, $body['duration'], 'Video was not probed by the timeline job');
        $this->assertGreaterThan(0, $body['width']);
        $this->assertContains(\get_debug_type($body['videoFrameRate']), ['int', 'float']);
        $this->assertGreaterThan(0, $body['videoFrameRate']);
        $this->assertIsInt($body['audioSampleRate']);
        // Probe runs mid-timeline; jobs/ cleanup is asserted after the job ends
        // (testTmpSourceRemovedAfterTimeline, rendition tests).
    }

    /**
     * Each timeline job downloads into its own jobs/ folder and deletes it in
     * finally — no leftover folder for this video may remain under jobs/.
     */
    public function testTmpSourceRemovedAfterTimeline(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);

        $video = $this->waitForVideoProbed($videoId);
        $this->assertGreaterThan(0, $video['duration']);
        $this->assertGreaterThan(0, $video['width']);
        // The timeline response is ready once the VTT is written; scratch removal
        // runs in the worker finally, after that response.
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Probe left video tmp jobs behind');
        });
    }

    public function testGetVideo(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($videoId, $response['body']['$id']);
        $this->assertSame([], $response['body']['renditions'] ?? null);
    }

    /**
     * Ready renditions are nested on the video for get, list, and update.
     */
    public function testVideoIncludesReadyRenditions(): void
    {
        $videoId = $this->createVideo();
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $get = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertContains($renditionId, \array_column($get['body']['renditions'] ?? [], '$id'));
        $this->assertSame('ready', $get['body']['renditions'][0]['status'] ?? null);

        $list = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [Query::equal('$id', [$videoId])->toString()],
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $listed = $list['body']['videos'][0] ?? [];
        $this->assertSame($videoId, $listed['$id'] ?? null);
        $this->assertContains($renditionId, \array_column($listed['renditions'] ?? [], '$id'));

        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'name' => 'with-renditions-' . Id::unique(),
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertContains($renditionId, \array_column($update['body']['renditions'] ?? [], '$id'));
    }

    public function testGetVideoNotFound(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/videos/doesnotexist', $this->headers());

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_not_found', $response['body']['type']);
    }

    public function testListVideos(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_GET, '/videos', $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        $this->assertContains($videoId, \array_column($response['body']['videos'], '$id'));

        // Queries\Videos allows the documented attributes; the pre-merge endpoint
        // reused the *files* validator, whose attributes videos does not have.
        $response = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [
                Query::equal('fileId', [$this->getVideoFile()['$id']])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['videos']);

        $response = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [
                Query::equal('notAnAttribute', ['x'])->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
    }

    /**
     * Full-text search is Query.search('search', term) inside queries. The index
     * covers the file id and the display name, so a unique name returns only that row.
     */
    public function testListVideosBySearch(): void
    {
        $alphaName = 'zephyrvideo' . \uniqid();
        $betaName = 'quasarvideo' . \uniqid();
        $bucketId = $this->getVideoBucket()['$id'];
        $fileId = $this->getVideoFile()['$id'];

        $alpha = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => $alphaName,
        ]);
        $this->assertEquals(201, $alpha['headers']['status-code']);

        $beta = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => $betaName,
        ]);
        $this->assertEquals(201, $beta['headers']['status-code']);

        $found = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [
                Query::search('search', $alphaName)->toString(),
            ],
        ]);
        $this->assertEquals(200, $found['headers']['status-code']);
        $foundIds = \array_column($found['body']['videos'], '$id');
        $this->assertContains($alpha['body']['$id'], $foundIds);
        $this->assertNotContains($beta['body']['$id'], $foundIds);
        $this->assertEquals([$alphaName], \array_column($found['body']['videos'], 'name'));

        $missing = $this->client->call(Client::METHOD_GET, '/videos', $this->headers(), [
            'queries' => [
                Query::search('search', 'nomatchvideo' . \uniqid())->toString(),
            ],
        ]);
        $this->assertEquals(200, $missing['headers']['status-code']);
        $this->assertEquals(0, $missing['body']['total']);
        $this->assertSame([], $missing['body']['videos']);
    }

    /**
     * PUT only updates the display name; the source file is immutable.
     */
    public function testUpdateVideo(): void
    {
        $videoId = $this->createReadyVideo()['$id'];

        $permissions = [Permission::read(Role::any()), Permission::update(Role::any())];
        $granted = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'permissions' => $permissions,
        ]);
        $this->assertEquals(200, $granted['headers']['status-code']);
        $name = $granted['body']['name'];
        $this->assertNotSame('', $name);

        // Only the passed fields change: renaming keeps the permissions.
        $response = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'name' => 'Renamed demo',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($videoId, $response['body']['$id']);
        $this->assertEquals('Renamed demo', $response['body']['name']);

        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertSame('Renamed demo', $stored['body']['name']);
        $this->assertEqualsCanonicalizing($permissions, $stored['body']['$permissions']);

        // And changing permissions keeps the name.
        $narrowed = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertEquals(200, $narrowed['headers']['status-code']);

        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertSame('Renamed demo', $stored['body']['name']);
        $this->assertSame([Permission::read(Role::any())], $stored['body']['$permissions']);

        $empty = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), []);
        $this->assertEquals(200, $empty['headers']['status-code']);
        $this->assertSame('Renamed demo', $empty['body']['name']);
    }

    /**
     * The thumbnail timeline is produced when the video is created.
     * Cue URLs carry ?project= so a player can load thumbnails without a header.
     */
    public function testTimelineAvailable(): void
    {
        $videoId = $this->createVideo();

        $response = $this->waitForTimeline($videoId);
        $projectId = $this->getProject()['$id'];

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $response['body']);
        $this->assertStringNotContainsString('sprites/', (string) $response['body']);
        $this->assertMatchesRegularExpression(
            '/thumbnails\/[a-zA-Z0-9]+\?project=' . \preg_quote($projectId, '/') . '#xywh=\d+,\d+,\d+,\d+/',
            (string) $response['body']
        );

        $xywh = \explode(',', \explode("\n", \explode('#xywh=', (string) $response['body'], 2)[1], 2)[0]);
        $this->assertSame(480, (int) $xywh[2], 'timeline thumbnails should be 480px wide');

        $video = $this->waitForTimelineTerminalState($videoId);
        $this->assertSame('ready', $video['timelineStatus']);
        $this->assertSame('', $video['timelineError']);

        $thumbnailId = $this->playlistToken(
            (string) $response['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );
        // Private video: guest + ?project= alone is not enough for document ACL.
        // Headerless location-auth is covered on public videos in the client suite.
        $thumbnail = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/thumbnails/' . $thumbnailId . '?project=' . $projectId,
            $this->headers()
        );
        $this->assertEquals(200, $thumbnail['headers']['status-code']);
        $this->assertNotEmpty($thumbnail['body']);
    }

    /**
     * Video IDs are caller-chosen, so a deleted video's ID can be reused. The
     * cached thumbnails of the deleted video must not be served for the new one.
     */
    public function testCachedThumbnailNotServedForRecreatedVideo(): void
    {
        $videoId = 'video-' . \uniqid();
        $create = fn () => $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => $videoId,
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);

        $this->assertEquals(201, $create()['headers']['status-code']);

        $timeline = $this->waitForTimeline($videoId);
        $thumbnailId = $this->playlistToken(
            (string) $timeline['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );
        $path = '/videos/' . $videoId . '/thumbnails/' . $thumbnailId . '?project=' . $this->getProject()['$id'];

        $first = $this->client->call(Client::METHOD_GET, $path, $this->headers());
        $this->assertEquals(200, $first['headers']['status-code']);

        $this->assertEventually(function () use ($path) {
            $cached = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(200, $cached['headers']['status-code']);
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache'] ?? null);
        });

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $this->assertEquals(201, $create()['headers']['status-code']);

        $stale = $this->client->call(Client::METHOD_GET, $path, $this->headers());
        $this->assertNotSame('hit', $stale['headers']['x-appwrite-cache'] ?? null);
        $this->assertEquals(404, $stale['headers']['status-code']);
    }

    // --------------------------------------------------------------- captions

    public function testCreateCaption(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
            'default' => true,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('English', $response['body']['name']);
        $this->assertEquals('eng', $response['body']['language']);
        $this->assertArrayNotHasKey('code', $response['body']);
        $this->assertTrue($response['body']['default']);
        $this->assertEquals('pending', $response['body']['status']);
    }

    /**
     * Codes are validated against the ISO 639-2 `code2` keys in
     * `app/config/locale/languages.php`.
     */
    public function testCaptionValidation(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'Bad code',
            'language' => 'zzz',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // Two-letter ISO 639-1 codes are not accepted; the schema stores 639-2.
        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'Two letter',
            'language' => 'en',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        // A video file is not a caption.
        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'Not a caption',
            'language' => 'fra',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('video_caption_not_valid', $response['body']['type']);

        // The name is rendered into quote- and line-delimited manifests, so
        // structural characters are rejected by the param allowlist.
        foreach (["evil\",URI=\"http://x/pwn.m3u8", "line1\nline2", 'a<b>'] as $name) {
            $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getCaptionFile()['$id'],
                'name' => $name,
                'language' => 'eng',
            ]);
            $this->assertEquals(400, $response['headers']['status-code'], 'Caption name accepted a structural character');
            $this->assertEquals('general_argument_invalid', $response['body']['type']);
        }
    }

    /**
     * A SubRip file the parser rejects settles on `error` instead of staying
     * `pending`; the row is kept so the failure is visible in the list.
     */
    public function testCaptionErrorOnMalformedSubrip(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getBrokenCaptionFile()['$id'],
            'name' => 'Broken',
            'language' => 'heb',
            'default' => false,
        ]);

        $this->assertEquals(201, $response['headers']['status-code']);
        $this->assertEquals('pending', $response['body']['status']);
        $captionId = $response['body']['$id'];

        $body = $this->waitForCaptionTerminalState($videoId, $captionId);
        $this->assertEquals('error', $body['status'], 'Malformed SubRip did not fail the caption');
        $this->assertStringStartsWith('Caption is not a valid SubRip (.srt) or WebVTT (.vtt) file', $body['error']);
        $this->assertStringNotContainsString('/storage', (string) $body['error']);

        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertContains($captionId, \array_column($list['body']['captions'], '$id'));
    }

    /**
     * Replacing the source of a failed caption re-queues it and clears the reason.
     */
    public function testCaptionErrorClearedOnSourceReplacement(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getBrokenCaptionFile()['$id'],
            'name' => 'Broken then fixed',
            'language' => 'eng',
            'default' => false,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $captionId = $response['body']['$id'];

        $failed = $this->waitForCaptionTerminalState($videoId, $captionId);
        $this->assertEquals('error', $failed['status']);
        $this->assertNotSame('', $failed['error']);

        $replaced = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
        ]);
        $this->assertEquals(200, $replaced['headers']['status-code']);
        $this->assertEquals('pending', $replaced['body']['status']);
        $this->assertSame('', $replaced['body']['error']);

        $ready = $this->waitForCaptionTerminalState($videoId, $captionId);
        $this->assertEquals('ready', $ready['status']);
        $this->assertSame('', $ready['error']);
        $this->assertIsInt($ready['size']);
        $this->assertGreaterThan(0, $ready['size']);
        $this->assertContains(\get_debug_type($ready['targetDuration']), ['int', 'float']);
        $this->assertGreaterThan(0, $ready['targetDuration']);

    }

    public function testListCaptions(): void
    {
        $videoId = $this->createVideo();
        $captionId = $this->createReadyCaption($videoId);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        $this->assertContains($captionId, \array_column($response['body']['captions'], '$id'));

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [
                Query::equal('language', ['eng'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        $this->assertContains($captionId, \array_column($response['body']['captions'], '$id'));

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [
                Query::equal('language', ['fra'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [Query::equal('code', ['eng'])->toString()],
        ]);
        $this->assertEquals(400, $stored['headers']['status-code'], 'the stored column name is not a query attribute');

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [
                Query::equal('notAnAttribute', ['x'])->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $second = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'French',
            'language' => 'fra',
            'default' => false,
        ]);
        $this->assertEquals(201, $second['headers']['status-code']);
        $secondId = $second['body']['$id'];
        $secondReady = $this->waitForCaptionTerminalState($videoId, $secondId);
        $this->assertEquals('ready', $secondReady['status']);

        $page = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
        ]);
        $this->assertEquals(200, $page['headers']['status-code']);
        $this->assertCount(1, $page['body']['captions']);
        $this->assertEquals(2, $page['body']['total'], 'total counts every caption for the video, not the page');

        $uncounted = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
            'total' => false,
        ]);
        $this->assertEquals(200, $uncounted['headers']['status-code']);
        $this->assertCount(1, $uncounted['body']['captions']);
        $this->assertEquals(0, $uncounted['body']['total']);
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function childListsProvider(): iterable
    {
        yield 'captions' => ['captions'];
        yield 'renditions' => ['renditions'];
    }

    /**
     * A cursor must name a row of the video being listed. A row of another video
     * is rejected the same way as an ID that does not exist, so the list cannot
     * reveal whether that row exists or how it sorts against the caller's rows.
     */
    #[DataProvider('childListsProvider')]
    public function testListRejectsACursorFromAnotherVideo(string $children): void
    {
        $videoId = $this->createVideo();
        $otherVideoId = $this->createVideo();

        $createChild = fn (string $id): string => $children === 'captions'
            ? $this->createCaption($id)
            : $this->createRendition($id, 'hls');

        $ownId = $createChild($videoId);
        $otherId = $createChild($otherVideoId);

        $own = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/' . $children, $this->headers(), [
            'queries' => [Query::cursorAfter(new Document(['$id' => $ownId]))->toString()],
        ]);
        $this->assertEquals(200, $own['headers']['status-code']);

        $foreign = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/' . $children, $this->headers(), [
            'queries' => [Query::cursorAfter(new Document(['$id' => $otherId]))->toString()],
        ]);
        $this->assertEquals(400, $foreign['headers']['status-code']);
        $this->assertEquals('general_cursor_not_found', $foreign['body']['type']);
    }

    private function createCaption(string $videoId): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    public function testUpdateCaption(): void
    {
        $videoId = $this->createVideo();
        $captionId = $this->createReadyCaption($videoId);

        $response = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'French',
            'language' => 'fra',
            'default' => false,
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('French', $response['body']['name']);
        $this->assertEquals('fra', $response['body']['language']);
        $this->assertFalse($response['body']['default']);

        $response = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'name' => 'Hebrew',
            'language' => 'heb',
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Hebrew', $response['body']['name']);
        $this->assertEquals('heb', $response['body']['language']);
    }

    /**
     * A source file's content is served back through the video, so attaching one needs
     * files.read as well as the videos scope, like email attachments do.
     */
    public function testSourceFilesRequireFilesReadScope(): void
    {
        $videoId = $this->createVideo();
        $captionId = $this->createCaption($videoId);

        $videosOnly = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['videos.read', 'videos.write']),
        ];

        $video = $this->client->call(Client::METHOD_POST, '/videos', $videosOnly, [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(401, $video['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $video['body']['type']);

        $caption = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $videosOnly, [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
        ]);
        $this->assertEquals(401, $caption['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $caption['body']['type']);

        $replaced = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $videosOnly, [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
        ]);
        $this->assertEquals(401, $replaced['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $replaced['body']['type']);

        // Changing a caption without replacing its file needs no files.read.
        $renamed = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $videosOnly, [
            'name' => 'Renamed',
        ]);
        $this->assertEquals(200, $renamed['headers']['status-code']);

        // Holding files.read opens the gate.
        $withFilesRead = $this->client->call(Client::METHOD_POST, '/videos', [
            ...$videosOnly,
            'x-appwrite-key' => $this->getNewKey(['videos.read', 'videos.write', 'files.read']),
        ], [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $withFilesRead['headers']['status-code']);
    }

    public function testDeleteCaption(): void
    {
        $videoId = $this->createVideo();
        $captionId = $this->createReadyCaption($videoId);
        $this->waitUntilCaptionStored($videoId, $captionId);

        $response = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers());
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'Gone',
            'language' => 'eng',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $response['body']['type']);

        $this->waitUntilCaptionGone($videoId, $captionId);

        $source = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files/' . $this->getCaptionFile()['$id'], $this->headers());
        $this->assertEquals(200, $source['headers']['status-code']);
    }

    // -------------------------------------------------------------- renditions

    /**
     * Requesting a rendition returns 202 with the queued document, so the caller
     * has an id to poll. The pre-merge endpoint returned a bare 204.
     */
    public function testCreateRendition(): void
    {
        $videoId = $this->createReadyVideo()['$id'];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $profile = null;
        foreach ($profiles['body']['profiles'] as $candidate) {
            if (($candidate['name'] ?? '') === '360p') {
                $profile = $candidate;
                break;
            }
        }
        $this->assertNotNull($profile, '360p profile missing');

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);

        $this->assertEquals(202, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertEquals('pending', $response['body']['status']);
        $this->assertEquals('hls', $response['body']['output']);
        $this->assertEquals('h264', $response['body']['codec']);
        $this->assertEquals($profile['$id'], $response['body']['profileId']);
        $this->assertEquals(
            $profile['width'] . 'X' . $profile['height'] . '@' . \intdiv($profile['videoBitRate'] + $profile['audioBitRate'], 1000),
            $response['body']['name']
        );
        // Profiles and renditions report bitrates in bits per second.
        $this->assertSame(890000, $profile['videoBitRate']);
        $this->assertSame(64000, $profile['audioBitRate']);
        $this->assertSame(890000, $response['body']['videoBitRate']);
        $this->assertSame(64000, $response['body']['audioBitRate']);
        $this->assertSame('640X360@954', $response['body']['name']);

        $byRate = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::equal('videoBitRate', [890000])->toString()],
        ]);
        $this->assertEquals(200, $byRate['headers']['status-code']);
        $this->assertContains($response['body']['$id'], \array_column($byRate['body']['renditions'], '$id'));

        $belowRate = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::lessThan('videoBitRate', 890000)->toString()],
        ]);
        $this->assertEquals(200, $belowRate['headers']['status-code']);
        $this->assertNotContains($response['body']['$id'], \array_column($belowRate['body']['renditions'], '$id'));

        $nested = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::or([
                Query::equal('videoBitRate', [890000]),
                Query::equal('audioBitRate', [1000]),
            ])->toString()],
        ]);
        $this->assertEquals(200, $nested['headers']['status-code']);
        $this->assertContains($response['body']['$id'], \array_column($nested['body']['renditions'], '$id'));
    }

    /**
     * A rendition can be created immediately after the video document exists.
     * Encoding downloads the source in the worker and finishes without a
     * separate create-source call.
     */
    public function testCreateRenditionImmediately(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];
        $this->assertSame(0, (int) ($create['body']['duration'] ?? 0));

        $profile = $this->profile('360p');
        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $this->assertEquals('pending', $rendition['body']['status']);

        $body = $this->waitForRenditionTerminalState($videoId, $rendition['body']['$id']);
        $this->assertEquals('ready', $body['status'], 'Rendition created immediately did not finish');

        $video = $this->waitForVideoProbed($videoId);
        $this->assertGreaterThan(0, $video['duration']);
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Probe left video tmp jobs behind');
        });
    }

    /**
     * Digital silence under 3s is the input that makes loudnorm emit non-finite
     * samples. The rendition has to reach ready; a normal-audio encode would
     * still succeed if that cleanup were gone.
     */
    public function testShortSilenceRenditionReachesReady(): void
    {
        $video = $this->createReadyVideo($this->getShortSilenceFile());
        $this->assertLessThan(3000, (int) $video['duration']);
        $this->assertSame('pcm_s16le', $video['audioCodec']);

        $profile = $this->profile('360p');
        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $video['$id'] . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $this->assertEquals('pending', $rendition['body']['status']);

        $body = $this->waitForRenditionTerminalState($video['$id'], $rendition['body']['$id']);
        $this->assertEquals('ready', $body['status'], 'Short silence rendition did not finish');
        $this->assertSame(100, $body['progress']);
    }

    /**
     * loudnorm works at 192 kHz and hands that on, so without a resample after
     * it AAC writes 96 kHz audio. A rendition's audio is served at 48 kHz.
     */
    public function testRenditionAudioIs48kHz(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $this->createReadyRendition($videoId, 'hls');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $uri = '';
        foreach (\explode("\n", (string) $master['body']) as $line) {
            if (\str_starts_with($line, '#EXT-X-MEDIA:TYPE=AUDIO')) {
                $uri = $this->attributeValue($line, 'URI');
                break;
            }
        }
        $this->assertNotSame('', $uri, 'The master names no audio playlist');

        $playlist = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($uri), $this->headers());
        $this->assertEquals(200, $playlist['headers']['status-code'], 'Audio playlist unreachable: ' . $uri);
        $segmentUri = $this->firstPlaylistSegmentUri((string) $playlist['body']);
        $this->assertNotSame('', $segmentUri, 'Audio playlist has no segment: ' . $uri);

        $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($segmentUri), $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code'], 'Audio segment unreachable: ' . $segmentUri);

        // The segment goes in on stdin, so ffprobe reads it wherever this test runs.
        $stdout = '';
        $stderr = '';
        $code = Console::execute(
            (new Command('docker'))
                ->argument('exec')
                ->flag('-i')
                ->argument('appwrite-worker-videos')
                ->argument('ffprobe')
                ->argument('-v')->argument('error')
                ->argument('-select_streams')->argument('a:0')
                ->argument('-show_entries')->argument('stream=sample_rate')
                ->argument('-of')->argument('default=noprint_wrappers=1:nokey=1')
                ->argument('pipe:0'),
            (string) $segment['body'],
            $stdout,
            $stderr
        );
        $this->assertSame(0, $code, "ffprobe failed with code $code: $stderr");
        // MPEG-TS lists the stream under its program as well, so the rate comes twice.
        $this->assertSame('48000', \explode("\n", \trim($stdout))[0], 'Rendition audio sample rate');
    }

    /**
     * A source ffprobe cannot read fails the encode: the rendition settles on
     * `error` with both timestamps set, and the scratch directory is removed.
     */
    public function testRenditionErrorOnTruncatedSource(): void
    {
        $video = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getInvalidVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $video['headers']['status-code']);
        $videoId = $video['body']['$id'];

        $profile = $this->profile('360p');
        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $this->assertEquals('pending', $rendition['body']['status']);

        $body = $this->waitForRenditionTerminalState($videoId, $rendition['body']['$id']);
        $this->assertEquals('error', $body['status'], 'Truncated source did not fail the encode');
        $this->assertNotEmpty($body['startedAt']);
        $this->assertNotEmpty($body['endedAt']);
        // The source was never probed (the timeline job failed first), so the
        // encode dies at its own probe, which quotes ffprobe's verdict.
        $this->assertStringStartsWith('The requested file is not a valid video or audio file (ffprobe:', (string) $body['error']);
        $this->assertStringNotContainsString('/storage', (string) $body['error']);
        // On an S3 device ffprobe reads a presigned URL, which is a credential.
        $this->assertStringNotContainsString('://', (string) $body['error']);
        $this->assertStringNotContainsString('X-Amz-', (string) $body['error']);
        // An encrypted source is read from the API with a key, in a header.
        $this->assertStringNotContainsString('X-Appwrite-Key', (string) $body['error']);

        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch directory survived a failed encode');
        });
    }

    /**
     * A source ffprobe rejects fails the timeline job with a reason that quotes
     * ffprobe's verdict but no server path.
     */
    public function testTimelineErrorOnInvalidSource(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getInvalidVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $this->assertSame('pending', $create['body']['timelineStatus']);
        $videoId = $create['body']['$id'];

        $body = $this->waitForTimelineTerminalState($videoId);
        $this->assertSame('error', $body['timelineStatus'], 'Invalid source did not fail the timeline');
        $this->assertStringStartsWith('The requested file is not a valid video or audio file (ffprobe:', $body['timelineError']);
        $this->assertStringNotContainsString('/storage', (string) $body['timelineError']);
        $this->assertStringNotContainsString('://', (string) $body['timelineError']);
        $this->assertStringNotContainsString('X-Amz-', (string) $body['timelineError']);
        $this->assertStringNotContainsString('X-Appwrite-Key', (string) $body['timelineError']);
        $this->assertSame(0, (int) $body['duration']);

        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch directory survived a failed timeline');
        });
    }

    /**
     * A playlist only points at other media, so it is refused as a source even
     * when the upload claims a video type: storage records the type it sniffs
     * from the content, and playlist types are excluded. The worker's format
     * allowlist (hls, concat, ... left out) is the second line behind this.
     */
    public function testCreateVideoRejectsPlaylist(): void
    {
        $playlist = \tempnam(\sys_get_temp_dir(), 'playlist');
        $this->assertNotFalse($playlist);
        \file_put_contents($playlist, "#EXTM3U\n#EXT-X-TARGETDURATION:2\n#EXTINF:2,\nsegment.ts\n#EXT-X-ENDLIST\n");

        try {
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'fileId' => 'unique()',
                'file' => new \CURLFile($playlist, 'video/mp4', 'playlist.m3u8'),
            ]);
        } finally {
            \unlink($playlist);
        }
        $this->assertEquals(201, $file['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $file['body']['$id'],
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
        $this->assertEquals('video_not_valid', $response['body']['type']);
    }

    /**
     * A source that is neither encrypted nor compressed (uploaded to a bucket
     * with encryption off; every other file is encrypted whatever its size) is
     * read where it is stored: in place on a local device, over a presigned URL
     * on S3, which the s3 lane runs. The encode's scratch never holds a copy of
     * it, and the rendition still plays.
     *
     * Segments are uploaded and removed while ffmpeg runs, so scratch never
     * holds the whole rendition at once. The rendition's progress is driven
     * from the same run, so it must still climb through the encode rather than
     * jump from 0 to 100 at the end.
     */
    #[Group('s3')]
    public function testAnUnencryptedSourceIsNeverCopiedIntoScratch(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => 'unique()',
            'name' => 'Plain videos',
            'fileSecurity' => false,
            'encryption' => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $uploaded = $this->uploadVideoTo($bucketId, name: 'large-file.mp4');
        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertFalse($file['body']['encryption'], 'the source was stored encrypted');
        $videoId = $this->createReadyVideo(['$id' => $uploaded['$id'], 'bucketId' => $bucketId])['$id'];
        $renditionId = $this->createRendition($videoId, 'hls');

        // Folder checks need the Compose volume. On Kubernetes, scratch is an
        // emptyDir on the videos pod and this process cannot see it.
        $seesScratch = $this->sharesVideoScratch();

        $observed = 0;
        $copies = [];
        $progress = [];
        $mostSegments = 0;
        $deadline = \time() + 300;
        $status = 'pending';

        while (\time() < $deadline && !\in_array($status, ['ready', 'error', 'aborted'], true)) {
            foreach ($this->videoTmpJobs($videoId) as $job) {
                if (!\str_ends_with($job, '-' . $renditionId) || !\is_dir($job . '/in')) {
                    continue;
                }
                $observed++;
                foreach (\scandir($job . '/in') ?: [] as $name) {
                    if ($name[0] !== '.') {
                        $copies[$name] = true;
                    }
                }
                $mostSegments = \max($mostSegments, $this->scratchSegments($job . '/out'));
            }

            $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
            $status = (string) ($rendition['body']['status'] ?? '');
            if ($status === 'started') {
                $progress[] = (int) ($rendition['body']['progress'] ?? 0);
            }
            \usleep(250000);
        }

        $this->assertSame('ready', $status);

        $segments = 0;
        foreach ($this->renditionPlaylists($videoId, $renditionId) as $playlist) {
            $segments += \substr_count($playlist, '#EXTINF');
        }
        $this->assertGreaterThan(2, $segments, 'a 4K fixture should cut into several segments');

        if ($seesScratch) {
            $this->assertGreaterThan(0, $observed, 'the encode finished before its workspace could be inspected');
            $this->assertSame([], \array_keys($copies), 'the source was copied into scratch');
            $this->assertGreaterThan(0, $mostSegments, 'no segment was ever seen in scratch');
            $this->assertLessThan($segments, $mostSegments, 'scratch held every segment at once, so none were shipped during the encode');
        }

        $sorted = $progress;
        \sort($sorted);
        $this->assertSame($sorted, $progress, 'progress went backwards during the encode');
        $this->assertNotEmpty(
            \array_filter($progress, static fn (int $percent): bool => $percent > 0 && $percent < 100),
            'progress never moved between 0 and 100 while encoding: ' . \implode(',', \array_unique($progress))
        );
    }

    /**
     * A source in a bucket with encryption on, which is every bucket unless it
     * says otherwise, is read through the Storage download endpoint: ffmpeg
     * asks for ranges and the endpoint decrypts just those. The encode's
     * scratch never holds a decrypted copy of it, and the rendition still
     * plays.
     */
    public function testAnEncryptedSourceIsNeverCopiedIntoScratch(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => 'unique()',
            'name' => 'Encrypted videos',
            'fileSecurity' => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $uploaded = $this->uploadVideoTo($bucketId, name: 'large-file.mp4');
        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertTrue($file['body']['encryption'], 'the source was stored unencrypted');
        $this->assertSame('none', $file['body']['compression']);

        // The timeline job probes the source: a duration proves it was decrypted.
        $video = $this->createReadyVideo(['$id' => $uploaded['$id'], 'bucketId' => $bucketId]);
        $videoId = $video['$id'];
        $this->assertGreaterThan(0, (int) $video['duration']);
        $renditionId = $this->createRendition($videoId, 'hls');

        // Folder checks need the Compose volume. On Kubernetes, scratch is an
        // emptyDir on the videos pod and this process cannot see it.
        $seesScratch = $this->sharesVideoScratch();

        $observed = 0;
        $copies = [];
        $deadline = \time() + 300;
        $status = 'pending';

        while (\time() < $deadline && !\in_array($status, ['ready', 'error', 'aborted'], true)) {
            foreach ($this->videoTmpJobs($videoId) as $job) {
                if (!\str_ends_with($job, '-' . $renditionId) || !\is_dir($job . '/in')) {
                    continue;
                }
                $observed++;
                foreach (\scandir($job . '/in') ?: [] as $name) {
                    if ($name[0] !== '.') {
                        $copies[$name] = true;
                    }
                }
            }

            $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
            $status = (string) ($rendition['body']['status'] ?? '');
            \usleep(250000);
        }

        $this->assertSame('ready', $status);

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $this->assertHlsLadderPlayable((string) $master['body'])['variants']);

        // The source is larger than one range, and ffmpeg ends cleanly on a
        // source it stopped reading part way: only the length of what it wrote
        // says every range was asked for.
        $this->assertGreaterThan(1024 * 1024, (int) $uploaded['sizeOriginal']);
        $seconds = 0.0;
        foreach ($this->renditionPlaylists($videoId, $renditionId) as $playlist) {
            $played = 0.0;
            foreach (\explode("\n", $playlist) as $line) {
                if (\str_starts_with($line, '#EXTINF:')) {
                    $played += (float) \substr($line, \strlen('#EXTINF:'));
                }
            }
            $seconds = \max($seconds, $played);
        }
        $this->assertEqualsWithDelta((int) $video['duration'] / 1000, $seconds, 1.0, 'the rendition is not as long as its source');

        if ($seesScratch) {
            $this->assertGreaterThan(0, $observed, 'the encode finished before its workspace could be inspected');
            $this->assertSame([], \array_keys($copies), 'the source was decrypted into scratch');
        }
    }

    /**
     * The worker's reads of an encrypted source are requests to the Storage
     * download endpoint, and none of them is the project's traffic. Usage is
     * written after the fact, so the test asks for a few bytes of the source
     * itself last: once that request is counted, the worker's would be too.
     */
    public function testReadingAnEncryptedSourceIsNotCountedAsTraffic(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        // HTTP health can pass while the usage schema is still initializing.
        $this->assertEventually(function () {
            $health = $this->client->call(Client::METHOD_GET, '/health/usage', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getNewKey(['health.read']),
            ]);
            $this->assertSame(200, $health['headers']['status-code']);
        }, 60_000, 500);

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => 'unique()',
            'name' => 'Unmetered videos',
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $uploaded = $this->uploadVideoTo($bucketId, name: 'large-file.mp4');
        $size = (int) $uploaded['sizeOriginal'];
        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'], $headers);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertTrue($file['body']['encryption'], 'the source was stored unencrypted');
        $this->assertSame('none', $file['body']['compression']);

        // The timeline job reads the source in full, and the encode again.
        $video = $this->createReadyVideo(['$id' => $uploaded['$id'], 'bucketId' => $bucketId]);
        $this->createReadyRendition($video['$id'], 'hls');

        $path = '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'] . '/download';
        $download = $this->client->call(Client::METHOD_GET, $path, [...$headers, 'range' => 'bytes=0-99']);
        $this->assertEquals(206, $download['headers']['status-code']);

        $usageHeaders = [...$headers, 'x-appwrite-key' => $this->getNewKey(['usage.read'])];
        $this->assertEventually(function () use ($usageHeaders, $path, $size) {
            $usage = $this->client->call(Client::METHOD_GET, '/usage/events', $usageHeaders, [
                'metrics' => ['network.requests', 'network.outbound'],
                'queries' => [Query::startsWith('path', '/v1' . $path)->toString()],
            ]);
            $this->assertSame(200, $usage['headers']['status-code']);
            $this->assertEquals(
                1,
                \array_sum(\array_column($usage['body']['metrics'][0]['points'], 'value')),
                'only the request made here is the project\'s traffic'
            );
            $outbound = \array_sum(\array_column($usage['body']['metrics'][1]['points'], 'value'));
            $this->assertGreaterThan(0, $outbound);
            $this->assertLessThan(1024 * 1024, $outbound, 'a range the worker read was counted as bandwidth');
            $this->assertLessThan($size, $outbound);
        }, 60_000, 500);
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function encodedSources(): \Iterator
    {
        yield 'encrypted' => ['none'];
        yield 'encrypted and zstd compressed' => ['zstd'];
        yield 'encrypted and gzip compressed' => ['gzip'];
    }

    /**
     * An encrypted (and optionally compressed) upload cannot be handed to ffmpeg
     * as stored. One that is only encrypted is read through the Storage
     * download endpoint, which decrypts the ranges ffmpeg asks for; a compressed
     * one is decrypted and decompressed into scratch first. Either way it is
     * encoded and nothing of it is left behind. The upload is checked to really
     * be encrypted first, or the test would prove nothing. The s3 lane runs it
     * against an S3 device.
     */
    #[DataProvider('encodedSources')]
    #[Group('s3')]
    public function testAnEncryptedSourceIsDecryptedAndTranscoded(string $compression): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => 'unique()',
            'name' => 'Encrypted videos (' . $compression . ')',
            'fileSecurity' => false,
            'encryption' => true,
            'compression' => $compression,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $uploaded = $this->uploadVideoTo($bucketId);
        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertTrue($file['body']['encryption'], 'the source was stored unencrypted');
        $this->assertSame($compression, $file['body']['compression']);

        // The timeline job probes the source: a duration proves it was decoded.
        $video = $this->createReadyVideo(['$id' => $uploaded['$id'], 'bucketId' => $bucketId]);
        $videoId = $video['$id'];
        $this->assertGreaterThan(0, (int) $video['duration']);
        $this->assertGreaterThan(0, (int) $video['width']);

        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString($renditionId, (string) $master['body']);
        $this->assertGreaterThanOrEqual(1, $this->assertHlsLadderPlayable((string) $master['body'])['variants']);

        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch kept a decrypted source');
        });
    }

    /**
     * An encrypted upload is stored as ciphertext. Download decrypts it, and
     * an uncompressed file can be read across a 64 KiB segment boundary.
     * Compressed files are decrypted whole, then decompressed, and still come
     * back as the bytes that were uploaded.
     */
    #[DataProvider('encodedSources')]
    public function testAnEncryptedSourceDownloadsAsUploaded(string $compression): void
    {
        $source = __DIR__ . '/../../../resources/disk-a/small-video.mp4';
        $plain = (string) \file_get_contents($source);
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Encrypted downloads (' . $compression . ')',
            'fileSecurity' => false,
            'encryption' => true,
            'compression' => $compression,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $uploaded = $this->uploadVideoTo($bucketId);
        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertTrue($file['body']['encryption'], 'the source was stored unencrypted');
        $this->assertSame($compression, $file['body']['compression']);
        $this->assertSame(\strlen($plain), (int) $file['body']['sizeOriginal']);

        /**
         * Test for SUCCESS
         */
        $path = '/storage/buckets/' . $bucketId . '/files/' . $uploaded['$id'] . '/download';
        $download = $this->client->call(Client::METHOD_GET, $path, $this->headers());
        $this->assertEquals(200, $download['headers']['status-code']);
        $this->assertSame(\md5($plain), \md5((string) $download['body']));
        $this->assertSame($plain, (string) $download['body']);

        if ($compression === 'none') {
            $this->assertGreaterThan(65536, \strlen($plain));
            $boundary = 65536 - 10;
            $range = $this->client->call(Client::METHOD_GET, $path, [...$this->headers(), 'Range' => 'bytes=' . $boundary . '-' . ($boundary + 19)]);
            $this->assertEquals(206, $range['headers']['status-code']);
            $this->assertSame(\substr($plain, $boundary, 20), (string) $range['body']);
        }

        /**
         * Test for FAILURE
         */
        $missing = $this->client->call(Client::METHOD_GET, $path, [
            'content-type' => 'application/json',
        ]);
        $this->assertEquals(404, $missing['headers']['status-code']);
    }

    /**
     * Segments are uploaded while ffmpeg is still encoding and removed from
     * scratch. Whatever went up then, every segment every playlist names must
     * be served, the way a player walks the whole ladder, and storage must
     * hold exactly those bytes: every segment once, nothing left over.
     */
    public function testEverySegmentOfAShippedRenditionIsServed(): void
    {
        $videoId = $this->createReadyVideo($this->getLargeVideoFile())['$id'];
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $served = 0;
        $bytes = 0;
        foreach ($this->renditionPlaylists($videoId, $renditionId) as $uri => $playlist) {
            $listed = 0;
            foreach (\explode("\n", $playlist) as $raw) {
                $line = \trim($raw);
                if ($line === '' || \str_starts_with($line, '#')) {
                    continue;
                }
                $listed++;
                $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($line), $this->headers());
                $this->assertEquals(200, $segment['headers']['status-code'], 'Segment unreachable: ' . $line);
                $this->assertNotEmpty($segment['body'], 'Empty segment: ' . $line);
                $served++;
                $bytes += \strlen((string) $segment['body']);
            }
            $this->assertSame(\substr_count($playlist, '#EXTINF'), $listed, 'Playlist lists a segment without a duration: ' . $uri);
        }

        $this->assertGreaterThan(1, $served, 'a 4K fixture should cut into several segments');

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertEquals(200, $rendition['headers']['status-code']);
        [$stored, $storedBytes] = $this->storedRendition($videoId, $rendition['body']['name'], $renditionId);
        $this->assertSame($served, $stored, 'storage holds a different number of files than the playlists name');
        $this->assertSame($bytes, $storedBytes, 'storage holds different bytes than the playlists serve');

        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch directory survived a shipped encode');
        });
    }

    /**
     * A segment upload the store rejects fails the rendition: the uploader
     * keeps the error, the next hand-over throws it, ffmpeg is stopped, and
     * nothing of the rendition is left in storage or scratch. A plain file
     * where the video's storage directory should be stands in for a store
     * that is down: the local device cannot create the rendition directory
     * under it. Local device only, so not in the s3 group.
     */
    public function testAFailedSegmentUploadFailsTheRendition(): void
    {
        // A file where the video directory should be stops the local device
        // creating the rendition under it. An S3 device has no directories, so
        // the stand-in cannot block it; cloud's videos shard stores on MinIO.
        if (!$this->videosDevice() instanceof Local) {
            $this->markTestSkipped('Blocking a directory with a file only works on the local videos device.');
        }

        $videoId = $this->createReadyVideo()['$id'];
        // The timeline job writes here too; let it finish before taking the directory away.
        $this->assertEquals(200, $this->waitForTimeline($videoId)['headers']['status-code']);
        $directory = $this->videoStoragePath($videoId);
        $this->removeDirectory($directory);
        $this->assertNotFalse(\file_put_contents($directory, 'not a directory'));

        try {
            $renditionId = $this->createRendition($videoId, 'hls');
            $body = $this->waitForRenditionTerminalState($videoId, $renditionId);

            $this->assertEquals('error', $body['status'], 'A rejected upload did not fail the rendition');
            $this->assertNotEmpty($body['startedAt']);
            $this->assertNotEmpty($body['endedAt']);
            // Internal by default: the store's complaint stays on the span.
            $this->assertStringStartsWith('An internal error occurred during the ', (string) $body['error']);
            $this->assertStringNotContainsString('/storage', (string) $body['error']);
            $this->assertStringNotContainsString('://', (string) $body['error']);

            $this->assertEventually(function () use ($videoId) {
                $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch directory survived a failed upload');
            });
            \clearstatcache(true, $directory);
            $this->assertTrue(\is_file($directory), 'the rendition was written somewhere under the blocked path');
        } finally {
            @\unlink($directory);
        }
    }

    /**
     * A rendition parked while ffmpeg is still running is halted at the next
     * progress tick, and the segments already uploaded are removed. The
     * uploader is waited for before the delete, so nothing lands after it.
     */
    public function testHaltingAnEncodeRemovesTheSegmentsAlreadyUploaded(): void
    {
        $videoId = $this->createReadyVideo($this->getLargeVideoFile())['$id'];
        // A 1080p encode of the 4K fixture is still running when the park
        // lands; a 360p one is done before it, and a finished rendition stays.
        $create = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('1080p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $create['headers']['status-code']);
        $renditionId = $create['body']['$id'];
        $name = $create['body']['name'];

        // The first segment is up, so ffmpeg is running and storage has been written to.
        $this->waitUntilRenditionStored($videoId, $name, $renditionId, 120);
        $this->timeTravelRendition($this->getProject()['$id'], $renditionId, status: 'aborted');

        $this->waitUntilRenditionGone($videoId, $name, $renditionId, 120);
        $this->assertEventually(function () use ($videoId, $renditionId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Scratch directory survived a halted encode');
            $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
            $this->assertEquals(200, $rendition['headers']['status-code']);
            $this->assertEquals('aborted', $rendition['body']['status'], 'the halted run settled the rendition');
        }, 60000);
    }

    /**
     * Every HLS media playlist the master names for one rendition, keyed by URI.
     *
     * @return array<string, string>
     */
    private function renditionPlaylists(string $videoId, string $renditionId): array
    {
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $playlists = [];
        foreach (\explode("\n", (string) $master['body']) as $raw) {
            $line = \trim($raw);
            $uri = \str_starts_with($line, '#EXT-X-MEDIA:') ? $this->attributeValue($line, 'URI') : $line;
            if ($uri === '' || \str_starts_with($uri, '#') || !\str_contains($uri, '/renditions/' . $renditionId . '/') || isset($playlists[$uri])) {
                continue;
            }

            $playlist = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($uri), $this->headers());
            $this->assertEquals(200, $playlist['headers']['status-code'], 'Playlist unreachable: ' . $uri);
            $playlists[$uri] = (string) $playlist['body'];
        }
        $this->assertNotEmpty($playlists, 'the master names no playlist of this rendition');

        return $playlists;
    }

    /**
     * The device the videos worker writes renditions to. Local in CE's own CI,
     * S3 on cloud, where the bytes are not on this pod's disk.
     */
    private function videosDevice(): Device
    {
        $root = \defined('APP_STORAGE_VIDEOS') ? APP_STORAGE_VIDEOS : '/storage/videos';

        return getDevice($root . '/app-' . $this->getProject()['$id']);
    }

    /**
     * Files of one rendition and their total size, from the videos device.
     *
     * @return array{0: int, 1: int}
     */
    private function storedRendition(string $videoId, string $name, string $renditionId): array
    {
        $device = $this->videosDevice();
        $prefix = \rtrim($device->getPath($videoId . '/' . $name . '-' . $renditionId), '/') . '/';
        $count = 0;
        $bytes = 0;
        $cursor = null;
        do {
            $page = $device->listFiles($prefix, 1000, $cursor);
            foreach ($page->files as $file) {
                $count++;
                $bytes += $file->size;
            }
            $cursor = $page->cursor;
        } while ($cursor !== null);

        return [$count, $bytes];
    }

    /**
     * Whether a caption's WebVTT is on the videos device, wherever that stores it.
     */
    private function captionStored(string $videoId, string $captionId): bool
    {
        $device = $this->videosDevice();

        return $device->exists($device->getPath($videoId . '/captions/' . $captionId . '.vtt'));
    }

    private function waitUntilCaptionStored(string $videoId, string $captionId, int $timeout = 30): void
    {
        $deadline = \time() + $timeout;
        while (\time() < $deadline) {
            if ($this->captionStored($videoId, $captionId)) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Caption storage never appeared: ' . $videoId . '/captions/' . $captionId . '.vtt');
    }

    private function waitUntilCaptionGone(string $videoId, string $captionId, int $timeout = 60): void
    {
        $deadline = \time() + $timeout;
        while (\time() < $deadline) {
            if (!$this->captionStored($videoId, $captionId)) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Caption storage still present: ' . $videoId . '/captions/' . $captionId . '.vtt');
    }

    private function waitUntilRenditionStored(string $videoId, string $name, string $renditionId, int $timeout = 30): void
    {
        $deadline = \time() + $timeout;
        while (\time() < $deadline) {
            if ($this->storedRendition($videoId, $name, $renditionId)[0] > 0) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Rendition storage never appeared: ' . $videoId . '/' . $name . '-' . $renditionId);
    }

    private function waitUntilRenditionGone(string $videoId, string $name, string $renditionId, int $timeout = 60): void
    {
        $deadline = \time() + $timeout;
        while (\time() < $deadline) {
            if ($this->storedRendition($videoId, $name, $renditionId)[0] === 0) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Rendition storage still present: ' . $videoId . '/' . $name . '-' . $renditionId);
    }

    private function removeDirectory(string $directory): void
    {
        if (!\is_dir($directory)) {
            return;
        }

        $files = new \RecursiveIteratorIterator(
            new \RecursiveDirectoryIterator($directory, \FilesystemIterator::SKIP_DOTS),
            \RecursiveIteratorIterator::CHILD_FIRST
        );
        foreach ($files as $file) {
            $file->isDir() ? \rmdir($file->getPathname()) : \unlink($file->getPathname());
        }
        \rmdir($directory);
    }

    /**
     * Media segments under an encode's output scratch, finished or being written.
     */
    private function scratchSegments(string $outDir): int
    {
        if (!\is_dir($outDir)) {
            return 0;
        }

        $count = 0;
        try {
            $files = new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($outDir, \FilesystemIterator::SKIP_DOTS));
            foreach ($files as $file) {
                $name = $file->getFilename();
                if ($file->isFile() && $name[0] !== '.' && !\str_ends_with($name, '.m3u8') && !\str_ends_with($name, '.mpd')) {
                    $count++;
                }
            }
        } catch (\UnexpectedValueException) {
            // The worker removed the directory mid-walk; what was seen still counts.
        }

        return $count;
    }

    /**
     * A second rendition on the same video downloads its own copy — no
     * create-source call and no shared working copy.
     */
    public function testCreateSecondRenditionWithoutSourceCall(): void
    {
        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];

        $profile = $this->profile('360p');

        $first = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $first['headers']['status-code']);
        $firstBody = $this->waitForRenditionTerminalState($videoId, $first['body']['$id']);
        $this->assertEquals('ready', $firstBody['status']);
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'First rendition left video tmp jobs behind');
        });

        $second = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'dash',
        ]);
        $this->assertEquals(202, $second['headers']['status-code']);
        $this->assertEquals('pending', $second['body']['status']);

        $body = $this->waitForRenditionTerminalState($videoId, $second['body']['$id']);
        $this->assertEquals('ready', $body['status'], 'Second rendition did not finish');
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame([], $this->videoTmpJobs($videoId), 'Second rendition left video tmp jobs behind');
        });
    }

    public function testCreateRenditionValidation(): void
    {
        $videoId = $this->createVideo();

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $profileId = $profiles['body']['profiles'][0]['$id'];

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profileId,
            'output' => 'mkv',
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => 'doesnotexist',
            'output' => 'hls',
        ]);
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_profile_not_found', $response['body']['type']);
    }

    /**
     * Maintenance parks in-flight renditions whose `$updatedAt` is older than
     * `_APP_MAINTENANCE_RETENTION_RENDITION`. Fresh in-flight and ready rows
     * stay put even when their `$updatedAt` is old.
     */
    public function testMaintenanceAbortsStaleRenditions(): void
    {
        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];
        $projectId = $this->getProject()['$id'];

        $stale = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('360p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $stale['headers']['status-code']);
        $staleId = $stale['body']['$id'];
        $staleBody = $this->waitForRenditionTerminalState($videoId, $staleId);
        $this->assertEquals('ready', $staleBody['status']);

        $fresh = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $fresh['headers']['status-code']);
        $freshId = $fresh['body']['$id'];
        $freshBody = $this->waitForRenditionTerminalState($videoId, $freshId);
        $this->assertEquals('ready', $freshBody['status']);

        $readyRendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('720p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $readyRendition['headers']['status-code']);
        $readyId = $readyRendition['body']['$id'];
        $readyBody = $this->waitForRenditionTerminalState($videoId, $readyId);
        $this->assertEquals('ready', $readyBody['status']);

        // Plant leftovers the worker would leave if killed mid-run before the
        // rows become abortable. Compose shares videos-tmp with the deletes
        // worker; maintenance must remove only the aborted rendition folder.
        // Planting first closes the race where a scheduled sweep parks the row
        // between timeTravel and mkdir and then skips cleanup (updated === 0).
        // On Kubernetes the deletes worker does not mount scratch, so planting
        // here would only assert against this process's empty image directory.
        $sharesScratch = $this->sharesVideoScratch();
        $staleJob = '';
        $freshJob = '';
        if ($sharesScratch) {
            $jobsRoot = $this->tmpJobsRoot();
            if (!\is_dir($jobsRoot)) {
                $this->assertTrue(\mkdir($jobsRoot, 0755, true), 'Failed creating videos-tmp/jobs');
            }
            $staleJob = $jobsRoot . '/202001010000~' . $projectId . '~' . $videoId . '~rendition-' . $staleId;
            $freshJob = $jobsRoot . '/202001010000~' . $projectId . '~' . $videoId . '~rendition-' . $freshId;
            $this->assertTrue(\mkdir($staleJob . '/out', 0755, true), 'Failed creating stale scratch folder');
            $this->assertTrue(\mkdir($freshJob . '/out', 0755, true), 'Failed creating fresh scratch folder');
        }

        // Seed after encode finishes so a racing worker cannot clobber the park.
        $this->timeTravelRendition($projectId, $staleId, status: 'started', updatedAt: '2020-01-01T00:00:00Z');
        $this->timeTravelRendition($projectId, $freshId, status: 'started');
        $this->timeTravelRendition($projectId, $readyId, updatedAt: '2020-01-01T00:00:00Z');

        $stdout = '';
        $stderr = '';
        $code = Console::execute(
            (new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'),
            '',
            $stdout,
            $stderr
        );
        $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

        $this->assertEventually(function () use ($videoId, $staleId, $freshId, $readyId, $sharesScratch, $staleJob, $freshJob) {
            $stale = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $staleId, $this->headers());
            $this->assertEquals(200, $stale['headers']['status-code']);
            $this->assertEquals('aborted', $stale['body']['status']);
            $this->assertNotEmpty($stale['body']['endedAt'] ?? '');
            $this->assertSame('Aborted: no progress for 12 hours', $stale['body']['error']);

            $fresh = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $freshId, $this->headers());
            $this->assertEquals(200, $fresh['headers']['status-code']);
            $this->assertEquals('started', $fresh['body']['status']);

            $ready = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $readyId, $this->headers());
            $this->assertEquals(200, $ready['headers']['status-code']);
            $this->assertEquals('ready', $ready['body']['status']);

            if ($sharesScratch) {
                $this->assertDirectoryDoesNotExist($staleJob);
                $this->assertDirectoryExists($freshJob);
            }
        }, 30000);

        if (\is_dir($freshJob)) {
            (new Local(\dirname($freshJob)))->deletePath(\basename($freshJob));
        }
    }

    /**
     * Maintenance parks in-flight captions whose `$updatedAt` is older than
     * `_APP_MAINTENANCE_RETENTION_RENDITION`. Fresh in-flight and ready rows
     * stay put even when their `$updatedAt` is old.
     */
    public function testMaintenanceAbortsStaleCaptions(): void
    {
        $videoId = $this->createVideo();
        $projectId = $this->getProject()['$id'];
        $bucketId = $this->getVideoBucket()['$id'];
        $fileId = $this->getCaptionFile()['$id'];

        $stale = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => 'Stale',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $stale['headers']['status-code']);
        $staleId = $stale['body']['$id'];
        $staleBody = $this->waitForCaptionTerminalState($videoId, $staleId);
        $this->assertEquals('ready', $staleBody['status']);

        $fresh = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => 'Fresh',
            'language' => 'fra',
        ]);
        $this->assertEquals(201, $fresh['headers']['status-code']);
        $freshId = $fresh['body']['$id'];
        $freshBody = $this->waitForCaptionTerminalState($videoId, $freshId);
        $this->assertEquals('ready', $freshBody['status']);

        $ready = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => 'Ready',
            'language' => 'heb',
            'default' => true,
        ]);
        $this->assertEquals(201, $ready['headers']['status-code']);
        $readyId = $ready['body']['$id'];
        $readyBody = $this->waitForCaptionTerminalState($videoId, $readyId);
        $this->assertEquals('ready', $readyBody['status']);

        // Seed after caption jobs finish so a racing worker cannot clobber the park.
        $this->timeTravelCaption($projectId, $staleId, status: 'started', updatedAt: '2020-01-01T00:00:00Z');
        $this->timeTravelCaption($projectId, $freshId, status: 'started');
        $this->timeTravelCaption($projectId, $readyId, updatedAt: '2020-01-01T00:00:00Z');

        $stdout = '';
        $stderr = '';
        $code = Console::execute(
            (new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'),
            '',
            $stdout,
            $stderr
        );
        $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

        $this->assertEventually(function () use ($videoId, $staleId, $freshId, $readyId) {
            $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
            $this->assertEquals(200, $list['headers']['status-code']);
            $byId = \array_column($list['body']['captions'], null, '$id');

            $this->assertArrayHasKey($staleId, $byId);
            $this->assertEquals('aborted', $byId[$staleId]['status']);
            $this->assertSame('Aborted: no progress for 12 hours', $byId[$staleId]['error']);

            $this->assertArrayHasKey($freshId, $byId);
            $this->assertEquals('started', $byId[$freshId]['status']);

            $this->assertArrayHasKey($readyId, $byId);
            $this->assertEquals('ready', $byId[$readyId]['status']);
        }, 30000);
    }

    /**
     * A project accepts VIDEO_LIMIT video creates per ENCODE_PERIOD. The next
     * create is rate-limited. Uses a fresh project so exhausting the project-scoped
     * counter does not break later createVideo() calls in this suite.
     */
    #[Group('abuseEnabled')]
    public function testCreateVideoEncodeLimit(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE') === 'disabled') {
            $this->markTestSkipped('Abuse is not enabled.');
        }

        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => 'unique()',
            'name' => 'Video create rate limit bucket',
            'fileSecurity' => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        // Short fixture avoids re-chunking large-file.mp4 into a throwaway project.
        $source = \realpath(__DIR__ . '/../../../resources/disk-a/short-silence.mov');
        $this->assertNotFalse($source);
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/quicktime', 'short-silence.mov'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];
        $fileId = $file['body']['$id'];

        for ($i = 0; $i < self::VIDEO_LIMIT; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/videos', $headers, [
                'videoId' => Id::unique(),
                'bucketId' => $bucketId,
                'fileId' => $fileId,
                'name' => 'Rate limit video ' . $i,
            ]);
            $this->assertEquals(201, $response['headers']['status-code'], 'Video create ' . ($i + 1) . ' should be accepted');
            $this->assertSame(self::VIDEO_LIMIT, (int) $response['headers']['x-ratelimit-limit']);
        }

        $limited = $this->client->call(Client::METHOD_POST, '/videos', $headers, [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => 'Rate limit video over',
        ]);
        $this->assertEquals(429, $limited['headers']['status-code']);
        $this->assertEquals('general_rate_limit_exceeded', $limited['body']['type']);
    }

    /**
     * A video accepts CAPTION_LIMIT caption creates per ENCODE_PERIOD. Language
     * codes are not unique per video, so distinct names alone are enough.
     */
    #[Group('abuseEnabled')]
    public function testCreateCaptionEncodeLimit(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE') === 'disabled') {
            $this->markTestSkipped('Abuse is not enabled.');
        }

        $videoId = $this->createVideo();
        $bucketId = $this->getVideoBucket()['$id'];
        $fileId = $this->getCaptionFile()['$id'];

        for ($i = 0; $i < self::CAPTION_LIMIT; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
                'bucketId' => $bucketId,
                'fileId' => $fileId,
                'name' => 'Caption ' . $i,
                'language' => 'eng',
            ]);
            $this->assertEquals(201, $response['headers']['status-code'], 'Caption create ' . ($i + 1) . ' should be accepted');
            $this->assertSame(self::CAPTION_LIMIT, (int) $response['headers']['x-ratelimit-limit']);
        }

        $limited = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $bucketId,
            'fileId' => $fileId,
            'name' => 'Caption over',
            'language' => 'eng',
        ]);
        $this->assertEquals(429, $limited['headers']['status-code']);
        $this->assertEquals('general_rate_limit_exceeded', $limited['body']['type']);
    }

    /**
     * A video accepts RENDITION_LIMIT rendition creates per ENCODE_PERIOD. The next
     * distinct profile+output pair is rate-limited; a duplicate of an earlier
     * pair is still reported as already existing.
     */
    #[Group('abuseEnabled')]
    public function testCreateRenditionEncodeLimit(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE') === 'disabled') {
            $this->markTestSkipped('Abuse is not enabled.');
        }

        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $this->assertNotEmpty($profiles['body']['profiles']);

        $pairs = [];
        foreach ($profiles['body']['profiles'] as $profile) {
            foreach (Base::OUTPUTS as $output) {
                $pairs[] = ['profileId' => $profile['$id'], 'output' => $output];
            }
        }
        $this->assertGreaterThan(self::RENDITION_LIMIT, \count($pairs), 'Need more profile/output pairs than RENDITION_LIMIT');

        $firstPair = $pairs[0];
        for ($i = 0; $i < self::RENDITION_LIMIT; $i++) {
            $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), $pairs[$i]);
            $this->assertEquals(202, $response['headers']['status-code'], 'Encode create ' . ($i + 1) . ' should be accepted');
            $this->assertSame(self::RENDITION_LIMIT, (int) $response['headers']['x-ratelimit-limit']);
        }

        $limited = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), $pairs[self::RENDITION_LIMIT]);
        $this->assertEquals(429, $limited['headers']['status-code']);
        $this->assertEquals('general_rate_limit_exceeded', $limited['body']['type']);

        $duplicate = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), $firstPair);
        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals('video_rendition_already_exists', $duplicate['body']['type']);
    }

    /**
     * One rendition per video + profile + output. A duplicate is rejected; a
     * different output with the same profile is allowed; after delete the same
     * combination can be created again.
     */
    public function testCreateRenditionUniqueProfileOutput(): void
    {
        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];
        $profile = $this->profile('360p');

        $first = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $first['headers']['status-code']);
        $firstId = $first['body']['$id'];

        $duplicate = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(409, $duplicate['headers']['status-code']);
        $this->assertEquals('video_rendition_already_exists', $duplicate['body']['type']);

        $otherOutput = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'dash',
        ]);
        $this->assertEquals(202, $otherOutput['headers']['status-code']);

        // A live encode refuses delete with 409, so let the first one settle.
        $firstReady = $this->waitForRenditionTerminalState($videoId, $firstId);
        $this->assertEquals('ready', $firstReady['status']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $firstId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $retry = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $retry['headers']['status-code']);
        $this->assertEquals('pending', $retry['body']['status']);
        $this->assertNotSame($firstId, $retry['body']['$id']);
    }

    /**
     * The worker picks the job up off the `videos` queue and drives the document
     * to `ready` once packaging and upload finish.
     */
    public function testRenditionReachesTerminalState(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $renditionId = $this->createRendition($videoId, 'hls');

        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);

        $this->assertEquals('ready', $body['status'], 'Rendition did not become ready; is appwrite-worker-videos running with ffmpeg?');
        $this->assertNotEmpty($body['startedAt']);
        $this->assertMatchesRegularExpression('/^\d{4}-\d{2}-\d{2}T/', $body['startedAt']);
        $this->assertNotEmpty($body['endedAt']);
        $this->assertSame(100, $body['progress']);
        $this->assertIsInt($body['size']);
        $this->assertGreaterThan(0, $body['size']);
        $this->assertContains(\get_debug_type($body['targetDuration']), ['int', 'float']);
        $this->assertGreaterThan(0, $body['targetDuration']);

        $listed = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());
        $this->assertEquals(200, $listed['headers']['status-code']);
        $byId = \array_column($listed['body']['renditions'], null, '$id');
        $this->assertSame(100, $byId[$renditionId]['progress']);
        $this->assertContains(\get_debug_type($byId[$renditionId]['targetDuration']), ['int', 'float']);

        $rejected = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::greaterThan('progress', 50)->toString()],
        ]);
        $this->assertEquals(400, $rejected['headers']['status-code'], 'progress is stored as text, so numeric filters on it are not offered');
    }

    public function testListRenditions(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);
        $this->assertContains($renditionId, \array_column($response['body']['renditions'], '$id'));

        // Queries replace the pre-merge dedicated output/status params. Callers
        // filter with Query.equal the same way as every other Appwrite list.
        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [
                Query::equal('output', ['hls'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [
                Query::equal('output', ['dash'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(0, $response['body']['total']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [
                Query::equal('notAnAttribute', ['x'])->toString(),
            ],
        ]);
        $this->assertEquals(400, $response['headers']['status-code']);

        $secondId = $this->createReadyRendition($videoId, 'dash');

        $page = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
        ]);
        $this->assertEquals(200, $page['headers']['status-code']);
        $this->assertCount(1, $page['body']['renditions']);
        $this->assertEquals(2, $page['body']['total'], 'total counts every rendition for the video, not the page');

        $uncounted = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [Query::limit(1)->toString()],
            'total' => false,
        ]);
        $this->assertEquals(200, $uncounted['headers']['status-code']);
        $this->assertCount(1, $uncounted['body']['renditions']);
        $this->assertEquals(0, $uncounted['body']['total']);

        $listed = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());
        $this->assertEquals(200, $listed['headers']['status-code']);
        $listedIds = \array_column($listed['body']['renditions'], '$id');
        $this->assertContains($renditionId, $listedIds);
        $this->assertContains($secondId, $listedIds);
    }

    public function testGetRenditionNotFound(): void
    {
        $videoId = $this->createVideo();

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/doesnotexist', $this->headers());

        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $response['body']['type']);
    }

    /**
     * Deleting a rendition drops its row immediately and the deletes worker
     * removes its packaged files. A sibling rendition keeps playing.
     */
    public function testDeleteRendition(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $firstProfile = $this->profile('360p');
        $secondProfile = $this->profile('480p');

        $first = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $firstProfile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $first['headers']['status-code']);
        $firstId = $first['body']['$id'];

        $second = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $secondProfile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $second['headers']['status-code']);
        $secondId = $second['body']['$id'];

        $firstReady = $this->waitForRenditionTerminalState($videoId, $firstId);
        $secondReady = $this->waitForRenditionTerminalState($videoId, $secondId);
        $this->assertEquals('ready', $firstReady['status']);
        $this->assertEquals('ready', $secondReady['status']);

        $this->waitUntilRenditionStored($videoId, $firstReady['name'], $firstId);
        $this->waitUntilRenditionStored($videoId, $secondReady['name'], $secondId);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $firstId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $missing = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $firstId, $this->headers());
        $this->assertEquals(404, $missing['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $missing['body']['type']);

        $playlist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $firstId . '/streams/0/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(404, $playlist['headers']['status-code']);

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringNotContainsString($firstId, (string) $master['body']);
        $this->assertStringContainsString($secondId, (string) $master['body']);

        $this->waitUntilRenditionGone($videoId, $firstReady['name'], $firstId);
        $this->assertGreaterThan(0, $this->storedRendition($videoId, $secondReady['name'], $secondId)[0], 'deleting one rendition must leave the other stored');
    }

    // ---------------------------------------------------------------- playback

    /**
     * Playback surfaces exist and are routed, but resolve to 404 until a
     * rendition reaches `ready`. Uses a fresh video with no encode jobs so a
     * sibling test that encodes the shared video cannot race this assertion.
     * Also covers the two extension-bearing master manifest paths kept for
     * players that sniff the URI extension.
     */
    public function testPlaybackUnavailableWithoutReadyRendition(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        foreach ([
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            '/videos/' . $videoId . '/outputs/dash/master.mpd',
            '/videos/' . $videoId . '/outputs/cmaf/master.m3u8',
            '/videos/' . $videoId . '/outputs/cmaf/master.mpd',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $path);
        }

        // Nested playback routes resolve (a routing miss would be 404 with a
        // general_route_not_found type rather than a videos-specific error).
        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/renditions/nope/streams/0/playlist.m3u8', $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/renditions/nope/segments/nope', $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/dash/captions/nope/manifest', $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/captions/nope/segments/nope', $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $response['body']['type']);
    }

    /**
     * Create order does not decide STREAM-INF order: the master lists the
     * lowest resolution first so a player can open on the cheapest rung.
     */
    public function testMasterListsLowestRenditionFirst(): void
    {
        $videoId = $this->createVideo();

        // Create the taller rung first so a create-order cache would list it ahead of 360p.
        $taller = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $taller['headers']['status-code']);
        $tallerId = $taller['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $tallerId)['status']);

        $lower = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('360p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $lower['headers']['status-code']);
        $lowerId = $lower['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $lowerId)['status']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);

        $variantIds = [];
        $pendingStream = false;
        foreach (\explode("\n", (string) $response['body']) as $raw) {
            $line = \trim($raw);
            if (\str_starts_with($line, '#EXT-X-STREAM-INF:')) {
                $pendingStream = true;
                continue;
            }
            if (!$pendingStream || \str_starts_with($line, '#')) {
                continue;
            }
            $variantIds[] = $this->playlistToken($line, '/renditions/', '/', 'STREAM-INF URI carries no rendition id: ' . $line);
            $pendingStream = false;
        }

        $this->assertSame([$lowerId, $tallerId], $variantIds, 'Expected 360p before 480p in the HLS master');
    }

    /**
     * The master lists the renditions as they are when it is requested. Every
     * step fetches it before the change, so a copy kept from that moment would
     * show as a rendition that is missing or still listed.
     */
    public function testMasterFollowsRenditions(): void
    {
        $videoId = $this->createVideo();
        $master = '/videos/' . $videoId . '/outputs/hls/master.m3u8';

        $firstId = $this->createReadyRendition($videoId, 'hls');

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('/renditions/' . $firstId . '/', (string) $response['body']);

        // A second rendition reaches ready and joins the first.
        $second = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $second['headers']['status-code']);
        $secondId = $second['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $secondId)['status']);

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('/renditions/' . $firstId . '/', (string) $response['body']);
        $this->assertStringContainsString('/renditions/' . $secondId . '/', (string) $response['body']);

        // Deleting the first leaves only the second.
        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $firstId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringNotContainsString('/renditions/' . $firstId . '/', (string) $response['body']);
        $this->assertStringContainsString('/renditions/' . $secondId . '/', (string) $response['body']);

        // Deleting the last leaves nothing to play.
        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $secondId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $response['body']['type']);
    }

    /**
     * The master lists the captions as they are when it is requested: a caption
     * appears once it is ready, shows its new name and default flag after an
     * update, serves the new cue after its source is replaced, and is gone
     * after a delete. Every step fetches the master before the change.
     */
    public function testMasterFollowsCaptions(): void
    {
        $videoId = $this->createVideo();
        $this->createReadyRendition($videoId, 'hls');
        $master = '/videos/' . $videoId . '/outputs/hls/master.m3u8';

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringNotContainsString('TYPE=SUBTITLES', (string) $response['body']);

        // A ready caption is listed with its name and default flag.
        $captionId = $this->createReadyCaption($videoId);

        $line = $this->subtitleLine($videoId, $captionId);
        $this->assertStringContainsString('NAME="English"', $line);
        $this->assertStringContainsString('DEFAULT=YES', $line);
        $this->assertStringNotContainsString('OVERRIDE CUE', $this->captionCue($videoId, $captionId));
        // The HLS playlist is built from the caption's own segments, read before the replace.
        $this->assertStringNotContainsString('OVERRIDE CUE', $this->hlsCaptionCue($videoId, $captionId));

        // A rename and a cleared default flag show on the next request.
        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'name' => 'French',
            'default' => false,
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);

        $line = $this->subtitleLine($videoId, $captionId);
        $this->assertStringContainsString('NAME="French"', $line);
        $this->assertStringContainsString('DEFAULT=NO', $line);

        // A replaced source is unlisted while it is repackaged, then serves the new cue.
        $replace = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getOverrideCaptionFile()['$id'],
        ]);
        $this->assertEquals(200, $replace['headers']['status-code']);
        $this->assertEquals('ready', $this->waitForCaptionTerminalState($videoId, $captionId)['status']);
        $this->assertStringContainsString('OVERRIDE CUE', $this->captionCue($videoId, $captionId));
        $this->assertStringContainsString('OVERRIDE CUE', $this->hlsCaptionCue($videoId, $captionId));

        // A deleted caption is no longer listed.
        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/captions/' . $captionId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringNotContainsString('TYPE=SUBTITLES', (string) $response['body']);
    }

    /**
     * A stream playlist and the DASH manifest list the segments of the rendition
     * as it is when they are requested. Both are fetched before the rendition is
     * deleted, so segments kept from that moment would still be served.
     */
    public function testStreamPlaylistFollowsRendition(): void
    {
        $videoId = $this->createVideo();
        $dash = '/videos/' . $videoId . '/outputs/dash/master.mpd';

        $firstId = $this->createReadyRendition($videoId, 'hls');
        $dashId = $this->createReadyRendition($videoId, 'dash');

        $playlists = $this->renditionPlaylists($videoId, $firstId);
        $firstSegments = [];
        foreach ($playlists as $playlist) {
            foreach (\explode("\n", $playlist) as $raw) {
                $line = \trim($raw);
                if ($line !== '' && !\str_starts_with($line, '#')) {
                    $firstSegments[] = $this->playlistToken($line, '/segments/', '?', 'Segment line carries no id: ' . $line);
                }
            }
        }
        $this->assertNotEmpty($firstSegments);

        $response = $this->client->call(Client::METHOD_GET, $dash, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('/renditions/' . $dashId . '/segments/', (string) $response['body']);

        // A second DASH rendition reaches ready and joins the first in the manifest.
        $added = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'dash',
        ]);
        $this->assertEquals(202, $added['headers']['status-code']);
        $addedId = $added['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $addedId)['status']);

        $response = $this->client->call(Client::METHOD_GET, $dash, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('/renditions/' . $dashId . '/segments/', (string) $response['body']);
        $this->assertStringContainsString('/renditions/' . $addedId . '/segments/', (string) $response['body']);

        // The deleted rendition's playlists stop answering.
        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $firstId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        foreach (\array_keys($playlists) as $uri) {
            $response = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($uri), $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $uri);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $uri);
        }

        // A new rendition's playlists list its own segments, none of the old ones.
        $second = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $second['headers']['status-code']);
        $secondId = $second['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $secondId)['status']);

        foreach ($this->renditionPlaylists($videoId, $secondId) as $playlist) {
            $this->assertStringContainsString('/renditions/' . $secondId . '/segments/', $playlist);
            foreach ($firstSegments as $segmentId) {
                $this->assertStringNotContainsString('/segments/' . $segmentId . '?', $playlist);
            }
        }

        // The DASH manifest follows its own rendition the same way.
        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $dashId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $dash, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringNotContainsString('/renditions/' . $dashId . '/segments/', (string) $response['body']);
        $this->assertStringContainsString('/renditions/' . $addedId . '/segments/', (string) $response['body']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $addedId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $dash, $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $response['body']['type']);
    }

    /**
     * Nothing of a deleted video plays, including what was fetched just before
     * the delete.
     */
    public function testPlaybackGoneAfterVideoDelete(): void
    {
        $videoId = $this->createVideo();
        // Let the create-time timeline job finish so it cannot write into the video after delete.
        $this->waitForTimeline($videoId);
        $renditionId = $this->createReadyRendition($videoId, 'hls');
        $master = '/videos/' . $videoId . '/outputs/hls/master.m3u8';

        $response = $this->client->call(Client::METHOD_GET, $master, $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);

        $playlists = $this->renditionPlaylists($videoId, $renditionId);
        $playlistUri = (string) \array_key_first($playlists);
        $segmentUri = $this->firstPlaylistSegmentUri($playlists[$playlistUri]);
        $this->assertNotSame('', $segmentUri, 'Playlist did not reference a segment');

        $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($segmentUri), $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $delete['headers']['status-code']);

        foreach ([$master, $this->manifestRequestPath($playlistUri), $this->manifestRequestPath($segmentUri)] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }
    }

    /**
     * Segment bytes exist on disk before a rendition is `ready`. Playback must
     * still answer as if the rendition does not exist.
     */
    public function testSegmentUnavailableUntilRenditionReady(): void
    {
        $videoId = $this->createVideo();
        // Wait for the worker to settle the rendition: it never writes the row
        // again, so the park below is the last word on its status.
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $playlists = $this->renditionPlaylists($videoId, $renditionId);
        $segmentUri = $this->firstPlaylistSegmentUri((string) \reset($playlists));
        $this->assertNotSame('', $segmentUri, 'Playlist did not reference a segment');
        $segmentPath = $this->manifestRequestPath($segmentUri);

        $segment = $this->client->call(Client::METHOD_GET, $segmentPath, $this->headers());
        $this->assertSame(200, $segment['headers']['status-code']);

        // `ended` is the state where segment rows and bytes exist but the rendition is not yet `ready`.
        $this->timeTravelRendition($this->getProject()['$id'], $renditionId, status: 'ended');

        $response = $this->client->call(Client::METHOD_GET, $segmentPath, $this->headers());
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('video_rendition_not_found', $response['body']['type']);
    }

    /**
     * Asserts real encoder output: HLS master/variant playlists, DASH MPD
     * structure, segment bytes, and the WebVTT thumbnail timeline.
     *
     * Multi-rung ladders are walked like a player: every HLS STREAM-INF (and
     * alternate AUDIO) playlist + first segment, and every DASH Representation
     * init + first media segment.
     */
    public function testEncodedPlaybackOutput(): void
    {
        // The one encode on the 4K fixture: several segments per variant and a real
        // audio track, so the manifests below are checked against production-like output.
        $videoId = $this->createReadyVideo($this->getLargeVideoFile())['$id'];
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $profile360 = $this->profile('360p');
        $profile720 = $this->profile('720p');

        // Second HLS rung so the master is a real ABR ladder (hls.js / Safari
        // enumerate every STREAM-INF).
        $hls720 = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile720['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $hls720['headers']['status-code']);
        $hls720Body = $this->waitForRenditionTerminalState($videoId, $hls720['body']['$id']);
        $this->assertEquals('ready', $hls720Body['status']);

        // A profile's bitrate is its rung's budget, and the fixture's detailed
        // leaves spend it: at 720p they stream at about the profile's rate and
        // not above it. An encoder that treats the rate only as a ceiling (CRF 22
        // under -maxrate) stopped near 55% of it.
        $rate = $this->videoBitRate($videoId, $hls720['body']['$id']);
        $this->assertGreaterThan(0.8 * $profile720['videoBitRate'], $rate, 'The 720p rendition left most of its profile bitrate unused');
        $this->assertLessThan(1.15 * $profile720['videoBitRate'], $rate, 'The 720p rendition streamed above its profile bitrate');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXTM3U', (string) $master['body']);
        $this->assertStringContainsString('#EXT-X-STREAM-INF', (string) $master['body']);
        $this->assertMatchesRegularExpression('#/videos/' . \preg_quote($videoId, '#') . '/outputs/hls/renditions/' . \preg_quote($renditionId, '#') . '/streams/\d+/playlist\.m3u8#', $master['body']);
        $this->assertStringContainsString($hls720['body']['$id'], (string) $master['body']);
        // Safari requires CODECS to list the audio codec of AUDIO="group_audio".
        // One undetermined-language audio track — not one per video rung.
        if (\str_contains((string) $master['body'], 'AUDIO="group_audio"')) {
            $this->assertSame(
                1,
                \substr_count((string) $master['body'], '#EXT-X-MEDIA:TYPE=AUDIO'),
                'Expected a single alternate-audio track for the ladder'
            );
            $this->assertMatchesRegularExpression(
                '/#EXT-X-STREAM-INF:[^\n]*CODECS="[^"]*mp4a[^"]*"/',
                (string) $master['body']
            );
        }

        // Fetch every variant (+ alternate audio) the way a player starts each rung.
        $hlsProbe = $this->assertHlsLadderPlayable((string) $master['body']);
        $this->assertGreaterThanOrEqual(2, $hlsProbe['variants'], 'Expected at least two HLS video rungs');

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $renditionId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(200, $variant['headers']['status-code']);
        $this->assertStringContainsString('#EXT-X-TARGETDURATION', (string) $variant['body']);
        $this->assertStringContainsString('#EXTINF', (string) $variant['body']);
        $this->assertStringContainsString('#EXT-X-ENDLIST', (string) $variant['body']);
        // RFC 8216: MEDIA-SEQUENCE at most once; ALLOW-CACHE was removed in protocol v7.
        $this->assertSame(1, \substr_count($variant['body'], '#EXT-X-MEDIA-SEQUENCE'));
        $this->assertStringNotContainsString('#EXT-X-ALLOW-CACHE', (string) $variant['body']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );

        $segment = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/segments/' . $segmentId,
            $this->headers()
        );
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertNotEmpty($segment['body']);
        $this->assertStringContainsString('video/mp2t', (string) ($segment['headers']['content-type'] ?? ''));
        // Permission-gated bytes stay in the private cache. A public year-long
        // response would keep playing from a CDN after access is revoked.
        $this->assertSame(
            'private, max-age=31536000, immutable',
            $segment['headers']['cache-control'] ?? null
        );

        // Ranged fetch of a TS segment: a mid-file slice returns exactly the
        // requested bytes with a matching Content-Range.
        $tsSize = \strlen($segment['body']);
        $this->assertGreaterThan(200, $tsSize);

        $ranged = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/segments/' . $segmentId,
            \array_merge($this->headers(), ['range' => 'bytes=100-199'])
        );
        $this->assertEquals(206, $ranged['headers']['status-code']);
        $this->assertEquals('bytes 100-199/' . $tsSize, $ranged['headers']['content-range'] ?? '');
        $this->assertSame(100, \strlen($ranged['body']));
        $this->assertSame(\substr($segment['body'], 100, 100), $ranged['body']);

        // DASH ladder for the same video: two qualities must share one video
        // AdaptationSet so players can switch bitrate.
        $dashCreate = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile360['$id'],
            'output' => 'dash',
        ]);
        $this->assertEquals(202, $dashCreate['headers']['status-code']);
        $dashRenditionId = $dashCreate['body']['$id'];
        $dashBody = $this->waitForRenditionTerminalState($videoId, $dashRenditionId);
        $this->assertEquals('ready', $dashBody['status']);

        $dashCreate720 = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile720['$id'],
            'output' => 'dash',
        ]);
        $this->assertEquals(202, $dashCreate720['headers']['status-code']);
        $dash720Body = $this->waitForRenditionTerminalState($videoId, $dashCreate720['body']['$id']);
        $this->assertEquals('ready', $dash720Body['status']);

        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/dash/master.mpd', $this->headers());
        $this->assertEquals(200, $mpd['headers']['status-code']);
        $this->assertStringContainsString('<MPD', (string) $mpd['body']);
        $this->assertStringContainsString('<AdaptationSet', (string) $mpd['body']);
        $this->assertStringContainsString('<SegmentList', (string) $mpd['body']);
        $this->assertStringContainsString('<SegmentTimeline', (string) $mpd['body']);
        $this->assertStringContainsString('<Initialization', (string) $mpd['body']);
        $this->assertStringContainsString('<SegmentURL', (string) $mpd['body']);
        $this->assertStringContainsString('segmentAlignment="true"', (string) $mpd['body']);
        $this->assertStringContainsString('startWithSAP="1"', (string) $mpd['body']);
        $this->assertStringNotContainsString('bitstreamSwitching=', (string) $mpd['body']);
        // A single audio track needs no title to be told apart.
        $this->assertStringNotContainsString('<Label', (string) $mpd['body']);

        $this->assertSame(
            1,
            \substr_count((string) $mpd['body'], 'contentType="video"'),
            'Expected one video AdaptationSet for ABR'
        );
        $this->assertStringContainsString('width="640"', (string) $mpd['body']);
        $this->assertStringContainsString('width="1280"', (string) $mpd['body']);

        // Fetch every Representation's init + first media segment (dash.js /
        // Shaka / ExoPlayer do the same when locking onto or switching a rung).
        $dashProbe = $this->assertDashLadderPlayable((string) $mpd['body']);
        $this->assertGreaterThanOrEqual(2, $dashProbe['video'], 'Expected at least two DASH video representations');

        // Every DASH URL carries the binding the request used. Environment forwarding is
        // covered in BaseTest: a deployment with environments refuses an unknown one.
        $projectId = $this->getProject()['$id'];
        $this->assertStringNotContainsString('environment=', (string) $mpd['body']);

        $boundMpd = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/master.mpd',
            $this->headers(),
            ['project' => $projectId]
        );
        $this->assertEquals(200, $boundMpd['headers']['status-code']);
        $this->assertGreaterThan(0, \substr_count((string) $boundMpd['body'], '?project='));
        $this->assertSame(
            \substr_count((string) $boundMpd['body'], '?project='),
            \substr_count((string) $boundMpd['body'], '?project=' . $projectId . '&amp;updatedAt=')
        );

        // CMAF: one encode, dual HLS + DASH masters over shared fMP4 segments.
        $cmafCreate = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile360['$id'],
            'output' => 'cmaf',
        ]);
        $this->assertEquals(202, $cmafCreate['headers']['status-code']);
        $cmafRenditionId = $cmafCreate['body']['$id'];
        $cmafBody = $this->waitForRenditionTerminalState($videoId, $cmafRenditionId);
        $this->assertEquals('ready', $cmafBody['status']);

        $cmafList = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'queries' => [
                Query::equal('output', ['cmaf'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $cmafList['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $cmafList['body']['total']);
        $this->assertContains($cmafRenditionId, \array_column($cmafList['body']['renditions'], '$id'));

        $cmafMaster = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers());
        $this->assertEquals(200, $cmafMaster['headers']['status-code']);
        $this->assertStringContainsString('#EXT-X-STREAM-INF', (string) $cmafMaster['body']);
        $this->assertMatchesRegularExpression(
            '#/videos/' . \preg_quote($videoId, '#') . '/outputs/cmaf/renditions/' . \preg_quote($cmafRenditionId, '#') . '/streams/\d+/playlist\.m3u8#',
            $cmafMaster['body']
        );

        $cmafStreamId = $this->playlistToken(
            (string) $cmafMaster['body'],
            'renditions/' . $cmafRenditionId . '/streams/',
            '/playlist.m3u8',
            'CMAF HLS master did not reference a stream playlist'
        );

        $cmafVariant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/cmaf/renditions/' . $cmafRenditionId . '/streams/' . $cmafStreamId . '/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(200, $cmafVariant['headers']['status-code']);
        $this->assertStringContainsString('#EXTINF', (string) $cmafVariant['body']);
        $this->assertStringContainsString('#EXT-X-MAP:URI=', (string) $cmafVariant['body']);
        $this->assertMatchesRegularExpression(
            '#/videos/' . \preg_quote($videoId, '#') . '/outputs/cmaf/renditions/' . \preg_quote($cmafRenditionId, '#') . '/segments/#',
            $cmafVariant['body']
        );

        $cmafSegmentId = $this->playlistToken(
            (string) $cmafVariant['body'],
            '/segments/',
            '?',
            'CMAF stream playlist did not reference a segment'
        );

        $cmafSegment = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/cmaf/renditions/' . $cmafRenditionId . '/segments/' . $cmafSegmentId,
            $this->headers()
        );
        $this->assertEquals(200, $cmafSegment['headers']['status-code']);
        $this->assertNotEmpty($cmafSegment['body']);
        $this->assertStringContainsString('video/iso.segment', (string) ($cmafSegment['headers']['content-type'] ?? ''));

        // Byte-range playback: iOS/Safari probe segments with single-byte
        // ranges, so bytes=0-0 and the file's final byte must both return 206.
        $segmentSize = \strlen($cmafSegment['body']);
        $this->assertGreaterThan(1, $segmentSize);
        $segmentPath = '/videos/' . $videoId . '/outputs/cmaf/renditions/' . $cmafRenditionId . '/segments/' . $cmafSegmentId;

        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=0-0',
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes 0-0/' . $segmentSize, $partial['headers']['content-range'] ?? '');
        $this->assertSame(1, \strlen($partial['body']));

        $last = $segmentSize - 1;
        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=' . $last . '-' . $last,
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes ' . $last . '-' . $last . '/' . $segmentSize, $partial['headers']['content-range'] ?? '');

        // An open-ended range is clamped to the end of the segment.
        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=0-',
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes 0-' . $last . '/' . $segmentSize, $partial['headers']['content-range'] ?? '');
        $this->assertSame($segmentSize, \strlen($partial['body']));

        // An explicit end past EOF is clamped to the last byte. Players send a
        // window such as bytes=0-2000000; that span is under the read buffer,
        // so it must return the segment rather than a range error.
        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=0-' . ($segmentSize + 500),
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes 0-' . $last . '/' . $segmentSize, $partial['headers']['content-range'] ?? '');
        $this->assertSame($cmafSegment['body'], $partial['body']);

        // A suffix range returns the last N bytes.
        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=-1',
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes ' . $last . '-' . $last . '/' . $segmentSize, $partial['headers']['content-range'] ?? '');
        $this->assertSame(\substr($cmafSegment['body'], -1), $partial['body']);

        // A suffix longer than the segment returns the whole segment.
        $partial = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=-' . ($segmentSize + 500),
        ]));
        $this->assertEquals(206, $partial['headers']['status-code']);
        $this->assertEquals('bytes 0-' . $last . '/' . $segmentSize, $partial['headers']['content-range'] ?? '');
        $this->assertSame($cmafSegment['body'], $partial['body']);

        // A range starting past the end is not satisfiable, and says how long
        // the segment is.
        $invalid = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=' . $segmentSize . '-' . $segmentSize,
        ]));
        $this->assertEquals(416, $invalid['headers']['status-code']);
        $this->assertEquals('bytes */' . $segmentSize, $invalid['headers']['content-range'] ?? '');
        $this->assertEquals('storage_invalid_range', $invalid['body']['type']);

        // An empty suffix selects no bytes.
        $invalid = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=-0',
        ]));
        $this->assertEquals(416, $invalid['headers']['status-code']);
        $this->assertEquals('bytes */' . $segmentSize, $invalid['headers']['content-range'] ?? '');
        $this->assertEquals('storage_invalid_range', $invalid['body']['type']);

        // Only the bytes unit is supported.
        $invalid = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'items=0-1',
        ]));
        $this->assertEquals(416, $invalid['headers']['status-code']);
        $this->assertEquals('storage_invalid_range', $invalid['body']['type']);

        $cmafMpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->headers());
        $this->assertEquals(200, $cmafMpd['headers']['status-code']);
        $this->assertStringContainsString('<SegmentList', (string) $cmafMpd['body']);
        $this->assertStringContainsString('<SegmentTimeline', (string) $cmafMpd['body']);
        $this->assertStringContainsString('<SegmentURL', (string) $cmafMpd['body']);
        $this->assertStringContainsString('<Initialization', (string) $cmafMpd['body']);
        $this->assertDashLadderPlayable((string) $cmafMpd['body']);
        $this->assertHlsLadderPlayable((string) $cmafMaster['body']);

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $timeline['body']);

        $this->assertStringNotContainsString('sprites/', (string) $timeline['body']);
        $this->assertMatchesRegularExpression(
            '/thumbnails\/[a-zA-Z0-9]+\?project=' . \preg_quote($projectId, '/') . '#xywh=/',
            (string) $timeline['body']
        );
        $thumbnailId = $this->playlistToken(
            (string) $timeline['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );
        $thumbnail = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/thumbnails/' . $thumbnailId . '?project=' . $projectId,
            $this->headers()
        );
        $this->assertEquals(200, $thumbnail['headers']['status-code']);
        $this->assertNotEmpty($thumbnail['body']);
    }

    /**
     * A ready caption is an HLS subtitle rung: the master lists it, and the
     * playlist's first segment is the WebVTT cue. A private cache may hold
     * those bytes and revalidate them; a year-long copy would keep playing
     * after read access is revoked. An unknown segment id is not a missing caption.
     */
    public function testGetCaptionSegment(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $this->createReadyRendition($videoId, 'hls');
        $captionId = $this->createReadyCaption($videoId);

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $hlsProbe = $this->assertHlsLadderPlayable((string) $master['body']);
        $this->assertGreaterThanOrEqual(1, $hlsProbe['subtitles']);

        // Players cannot send headers, so nested URLs carry the binding the request
        // used. Environment forwarding is covered in BaseTest: a deployment with
        // environments refuses an unknown one.
        $projectId = $this->getProject()['$id'];
        $this->assertStringNotContainsString('environment=', (string) $master['body']);

        $bound = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            $this->headers(),
            ['project' => $projectId]
        );
        $this->assertEquals(200, $bound['headers']['status-code']);
        $this->assertGreaterThan(0, \substr_count((string) $bound['body'], '?project='));
        $this->assertSame(
            \substr_count((string) $bound['body'], '?project='),
            \substr_count((string) $bound['body'], '?project=' . $projectId . '&updatedAt=')
        );

        $boundPlaylist = $this->client->call(
            Client::METHOD_GET,
            $this->manifestRequestPath($this->subtitleUri((string) $bound['body'], $captionId)),
            $this->headers()
        );
        $this->assertEquals(200, $boundPlaylist['headers']['status-code']);
        $this->assertStringContainsString(
            '?project=' . $projectId . '&updatedAt=',
            $this->firstPlaylistSegmentUri((string) $boundPlaylist['body'])
        );

        $playlist = $this->client->call(
            Client::METHOD_GET,
            $this->manifestRequestPath($this->subtitleUri((string) $master['body'], $captionId)),
            $this->headers()
        );
        $this->assertEquals(200, $playlist['headers']['status-code']);

        $segmentUri = $this->firstPlaylistSegmentUri((string) $playlist['body']);
        $this->assertNotSame('', $segmentUri, 'Captions playlist did not reference a segment');

        $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($segmentUri), $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertStringContainsString('text/vtt', (string) ($segment['headers']['content-type'] ?? ''));
        $this->assertStringContainsString('WEBVTT', (string) $segment['body']);
        $this->assertStringContainsString('Good evening, have a good week.', (string) $segment['body']);
        $this->assertSame('private, max-age=300', $segment['headers']['cache-control'] ?? null);
        $this->assertArrayNotHasKey('surrogate-key', $segment['headers']);
        $etag = $segment['headers']['etag'] ?? '';
        $this->assertNotSame('', $etag);

        $revalidated = $this->client->call(
            Client::METHOD_GET,
            $this->manifestRequestPath($segmentUri),
            $this->headers() + ['if-none-match' => $etag]
        );
        $this->assertEquals(304, $revalidated['headers']['status-code']);

        $unknown = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/segments/nope',
            $this->headers()
        );
        $this->assertEquals(404, $unknown['headers']['status-code']);
        $this->assertEquals('video_caption_segment_not_found', $unknown['body']['type']);
    }

    /**
     * Child ids belong to their video. The parent check runs before the
     * segment check, so A's ids on B are the parent's not-found error.
     * Deletes against B do not remove A's rows.
     */
    public function testChildIdsScopedToVideo(): void
    {
        $videoA = $this->createReadyVideo()['$id'];
        $renditionId = $this->createReadyRendition($videoA, 'hls');
        $captionId = $this->createReadyCaption($videoA);

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoA . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $renditionId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoA . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(200, $variant['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );

        $captions = $this->client->call(
            Client::METHOD_GET,
            $this->manifestRequestPath($this->subtitleUri((string) $master['body'], $captionId)),
            $this->headers()
        );
        $this->assertEquals(200, $captions['headers']['status-code']);

        $captionSegmentId = $this->playlistToken(
            (string) $captions['body'],
            '/segments/',
            '?',
            'Captions playlist did not reference a segment'
        );

        $timeline = $this->waitForTimeline($videoA);
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $thumbnailId = $this->playlistToken(
            (string) $timeline['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );

        $videoB = $this->createVideo();

        foreach ([
            [Client::METHOD_GET, '/videos/' . $videoB . '/renditions/' . $renditionId],
            [Client::METHOD_DELETE, '/videos/' . $videoB . '/renditions/' . $renditionId],
        ] as [$method, $path]) {
            $response = $this->client->call($method, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $method . ' ' . $path);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $path);
        }

        $caption = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoB . '/captions/' . $captionId, $this->headers(), [
            'name' => 'Other',
            'language' => 'eng',
        ]);
        $this->assertEquals(404, $caption['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $caption['body']['type']);

        $caption = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoB . '/captions/' . $captionId, $this->headers());
        $this->assertEquals(404, $caption['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $caption['body']['type']);

        $thumbnail = $this->client->call(Client::METHOD_GET, '/videos/' . $videoB . '/thumbnails/' . $thumbnailId, $this->headers());
        $this->assertEquals(404, $thumbnail['headers']['status-code']);
        $this->assertEquals('video_thumbnail_not_found', $thumbnail['body']['type']);

        foreach ([
            '/videos/' . $videoB . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            '/videos/' . $videoB . '/outputs/cmaf/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $path);
        }

        foreach (['hls', 'dash', 'cmaf'] as $output) {
            $path = '/videos/' . $videoB . '/outputs/' . $output . '/renditions/' . $renditionId . '/segments/' . $segmentId;
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $path);
        }

        foreach (['hls', 'dash', 'cmaf'] as $output) {
            $path = '/videos/' . $videoB . '/outputs/' . $output . '/captions/' . $captionId . '/manifest';
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_caption_not_found', $response['body']['type'], $path);
        }

        $captionSegment = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoB . '/outputs/hls/captions/' . $captionId . '/segments/' . $captionSegmentId,
            $this->headers()
        );
        $this->assertEquals(404, $captionSegment['headers']['status-code']);
        $this->assertEquals('video_caption_not_found', $captionSegment['body']['type']);

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoA . '/renditions/' . $renditionId, $this->headers());
        $this->assertEquals(200, $rendition['headers']['status-code']);
        $this->assertEquals($renditionId, $rendition['body']['$id']);

        $listed = $this->client->call(Client::METHOD_GET, '/videos/' . $videoA . '/captions', $this->headers());
        $this->assertEquals(200, $listed['headers']['status-code']);
        $this->assertContains($captionId, \array_column($listed['body']['captions'], '$id'));
    }

    /**
     * An aborted rendition's stream playlist stays unpublished. Segment and
     * stream routes reject ids and outputs outside their whitelist, serve a
     * byte range, and refuse a rendition requested under a different output.
     */
    public function testStreamPlaylistAndSegmentNotFound(): void
    {
        $videoId = $this->createReadyVideo()['$id'];

        // 480p, so this parked row does not occupy the 360p HLS slot the
        // ready rendition below needs. Park before the worker can settle it.
        $aborted = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('480p')['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $aborted['headers']['status-code']);
        $this->timeTravelRendition($this->getProject()['$id'], $aborted['body']['$id'], status: 'aborted');

        $abortedPlaylist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $aborted['body']['$id'] . '/streams/0/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(404, $abortedPlaylist['headers']['status-code']);
        $this->assertEquals('video_rendition_not_found', $abortedPlaylist['body']['type']);

        $hlsId = $this->createReadyRendition($videoId, 'hls');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $hlsId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $hlsId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(200, $variant['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );
        $segmentPath = '/videos/' . $videoId . '/outputs/hls/renditions/' . $hlsId . '/segments/' . $segmentId;

        $unknown = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $hlsId . '/segments/nope',
            $this->headers()
        );
        $this->assertEquals(404, $unknown['headers']['status-code']);
        $this->assertEquals('video_rendition_segment_not_found', $unknown['body']['type']);

        $invalidStream = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $hlsId . '/streams/11/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(400, $invalidStream['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $invalidStream['body']['type']);

        $invalidOutput = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/mkv/renditions/' . $hlsId . '/segments/' . $segmentId,
            $this->headers()
        );
        $this->assertEquals(400, $invalidOutput['headers']['status-code']);
        $this->assertEquals('general_argument_invalid', $invalidOutput['body']['type']);

        $segment = $this->client->call(Client::METHOD_GET, $segmentPath, $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code']);
        $tsSize = \strlen($segment['body']);
        $this->assertGreaterThan(200, $tsSize);

        $ranged = $this->client->call(Client::METHOD_GET, $segmentPath, \array_merge($this->headers(), [
            'range' => 'bytes=100-199',
        ]));
        $this->assertEquals(206, $ranged['headers']['status-code']);
        $this->assertSame('bytes', $ranged['headers']['accept-ranges'] ?? null);
        $this->assertSame(100, \strlen($ranged['body']));
        $this->assertEquals((string) \strlen($ranged['body']), $ranged['headers']['content-length'] ?? '');
        $this->assertEquals('bytes 100-199/' . $tsSize, $ranged['headers']['content-range'] ?? '');

        $dashId = $this->createReadyRendition($videoId, 'dash');
        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/dash/master.mpd', $this->headers());
        $this->assertEquals(200, $mpd['headers']['status-code']);

        $dashSegmentId = $this->playlistToken(
            (string) $mpd['body'],
            'media="',
            '?',
            'DASH manifest did not reference a segment'
        );

        foreach ([
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $dashId . '/segments/' . $dashSegmentId,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $dashId . '/streams/0/playlist.m3u8',
            '/videos/' . $videoId . '/outputs/dash/renditions/' . $hlsId . '/segments/' . $segmentId,
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_rendition_not_found', $response['body']['type'], $path);
        }

        $hlsMatch = $this->client->call(Client::METHOD_GET, $segmentPath, $this->headers());
        $this->assertEquals(200, $hlsMatch['headers']['status-code']);
        $this->assertStringContainsString('video/mp2t', (string) ($hlsMatch['headers']['content-type'] ?? ''));

        $dashMatch = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/renditions/' . $dashId . '/segments/' . $dashSegmentId,
            $this->headers()
        );
        $this->assertEquals(200, $dashMatch['headers']['status-code']);
        $this->assertStringContainsString('video/iso.segment', (string) ($dashMatch['headers']['content-type'] ?? ''));
    }

    /**
     * Every audio track of a source is a choice in each manifest, under the
     * same title. HLS titles every track. DASH titles the ones a player cannot
     * tell apart by language: it keeps a single track of those, and the others
     * could not be chosen.
     */
    public function testManifestsNameAudioTracks(): void
    {
        // Audio tracks tagged eng, eng, spa and nothing, in that order.
        $videoId = $this->createReadyVideo($this->getFourAudiosVideoFile())['$id'];
        $this->createReadyRendition($videoId, 'hls');
        $this->createReadyRendition($videoId, 'dash');
        $this->createReadyRendition($videoId, 'cmaf');

        /**
         * Test for SUCCESS
         */
        foreach (['hls', 'cmaf'] as $output) {
            $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/' . $output . '/master.m3u8', $this->headers());
            $this->assertEquals(200, $master['headers']['status-code']);

            $names = [];
            foreach (\explode("\n", (string) $master['body']) as $line) {
                if (\str_starts_with($line, '#EXT-X-MEDIA:TYPE=AUDIO')) {
                    $names[] = $this->attributeValue($line, 'NAME');
                }
            }

            // A number is the track's place among the audio tracks, whatever
            // stream the packager made of it.
            $this->assertSame(['eng 0', 'eng 1', 'spa', 'Audio 3'], $names, 'Audio track names of the ' . $output . ' master');
        }

        foreach (['dash', 'cmaf'] as $output) {
            $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/' . $output . '/master.mpd', $this->headers());
            $this->assertEquals(200, $mpd['headers']['status-code']);

            $document = new \DOMDocument();
            $this->assertNotFalse(@$document->loadXML((string) $mpd['body']), 'MPD is not valid XML');

            $languages = [];
            $labels = [];
            foreach ($document->getElementsByTagName('AdaptationSet') as $set) {
                if ($set->getAttribute('contentType') !== 'audio') {
                    continue;
                }

                $languages[] = $set->getAttribute('lang');
                $label = $set->getElementsByTagName('Label')->item(0);
                $labels[] = $label?->textContent;

                // The schema puts Label ahead of every Representation.
                if ($label !== null) {
                    $this->assertSame('Label', $set->firstElementChild?->nodeName);
                }
            }

            $this->assertSame(['eng', 'eng', 'spa', ''], $languages, 'Audio languages of the ' . $output . ' MPD');
            // The Spanish track is the only one of its language and needs no title.
            $this->assertSame(['eng 0', 'eng 1', null, 'Audio 3'], $labels, 'Audio track titles of the ' . $output . ' MPD');
        }
    }

    /**
     * Masters, a media playlist, and the timeline are rewritten in place and sent with no-store.
     */
    public function testManifestHeaders(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $hlsId = $this->createReadyRendition($videoId, 'hls');
        $this->createReadyRendition($videoId, 'dash');
        $this->createReadyRendition($videoId, 'cmaf');

        $masters = [
            '/videos/' . $videoId . '/outputs/hls/master.m3u8' => 'application/x-mpegurl',
            '/videos/' . $videoId . '/outputs/dash/master.mpd' => 'application/dash+xml',
            '/videos/' . $videoId . '/outputs/cmaf/master.m3u8' => 'application/x-mpegurl',
            '/videos/' . $videoId . '/outputs/cmaf/master.mpd' => 'application/dash+xml',
        ];

        $hlsMaster = '';

        foreach ($masters as $path => $type) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->headers());
            $this->assertEquals(200, $response['headers']['status-code'], $path);
            $this->assertStringContainsString($type, (string) ($response['headers']['content-type'] ?? ''), $path);
            $this->assertSame('no-store, no-cache, must-revalidate', $response['headers']['cache-control'] ?? null, $path);

            if ($path === '/videos/' . $videoId . '/outputs/hls/master.m3u8') {
                $hlsMaster = (string) $response['body'];
            }
        }

        $streamId = $this->playlistToken(
            $hlsMaster,
            'renditions/' . $hlsId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $playlist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $hlsId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->headers()
        );
        $this->assertEquals(200, $playlist['headers']['status-code']);
        $this->assertStringContainsString('application/x-mpegurl', (string) ($playlist['headers']['content-type'] ?? ''));
        $this->assertSame('no-store, no-cache, must-revalidate', $playlist['headers']['cache-control'] ?? null);

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $this->assertStringContainsString('text/vtt', (string) ($timeline['headers']['content-type'] ?? ''));
        $this->assertSame('no-store, no-cache, must-revalidate', $timeline['headers']['cache-control'] ?? null);

        // Without a project the request resolves to the console, which holds no
        // videos: a player that drops the project gets a 404, not a server error.
        foreach ([
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            '/videos/' . $videoId . '/outputs/dash/master.mpd',
            '/videos/' . $videoId . '/timeline',
            '/videos/' . $videoId . '/thumbnails/' . $this->playlistToken((string) $timeline['body'], 'thumbnails/', '?project=', 'Timeline did not reference a thumbnail'),
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path);
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'] ?? null, $path);
        }
    }

    /**
     * Caption manifests publish only a ready track. The segment route has no
     * status gate, so a URL captured while ready keeps returning the WebVTT
     * after the row is parked. A pending caption with an unknown segment id
     * is a missing segment, not a missing caption.
     */
    public function testCaptionManifestRequiresReady(): void
    {
        $videoId = $this->createVideo();
        $captionId = $this->createReadyCaption($videoId);

        $playlist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $playlist['headers']['status-code']);

        $segmentUri = $this->firstPlaylistSegmentUri((string) $playlist['body']);
        $this->assertNotSame('', $segmentUri, 'Captions playlist did not reference a segment');
        $segmentPath = $this->manifestRequestPath($segmentUri);

        foreach (['pending', 'error'] as $status) {
            $this->timeTravelCaption($this->getProject()['$id'], $captionId, status: $status);

            foreach (['hls', 'dash', 'cmaf'] as $output) {
                $manifest = $this->client->call(
                    Client::METHOD_GET,
                    '/videos/' . $videoId . '/outputs/' . $output . '/captions/' . $captionId . '/manifest',
                    $this->headers()
                );
                $this->assertEquals(404, $manifest['headers']['status-code'], $output . ' ' . $status);
                $this->assertEquals('video_caption_not_found', $manifest['body']['type'], $output . ' ' . $status);
            }

            $segment = $this->client->call(Client::METHOD_GET, $segmentPath, $this->headers());
            $this->assertEquals(200, $segment['headers']['status-code'], $status);
            $this->assertStringContainsString('text/vtt', (string) ($segment['headers']['content-type'] ?? ''), $status);

            if ($status !== 'pending') {
                continue;
            }

            $unknown = $this->client->call(
                Client::METHOD_GET,
                '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/segments/nope',
                $this->headers()
            );
            $this->assertEquals(404, $unknown['headers']['status-code']);
            $this->assertEquals('video_caption_segment_not_found', $unknown['body']['type']);
        }
    }

    /**
     * Thumbnails are always re-encoded to the advertised content type.
     * Width and height crop the sheet; omitted, the original dimensions are kept.
     * The timeline cue file shares the timelines collection and is not an image.
     */
    public function testThumbnailTransforms(): void
    {
        $videoId = $this->createReadyVideo()['$id'];
        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $thumbnailId = $this->playlistToken(
            (string) $timeline['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );
        $path = '/videos/' . $videoId . '/thumbnails/' . $thumbnailId;

        // Distinct sizes between formats, plus the same URL three times with a
        // changing Accept header: the response cache keys on Accept as well, so
        // the webp request must not replay the cached jpeg bytes and vice versa.
        $cases = [
            [
                'params' => ['width' => 64, 'height' => 64],
                'headers' => [],
                'type' => 'image/jpeg',
                'width' => 64,
                'height' => 64,
            ],
            [
                'params' => ['width' => 80, 'height' => 40, 'output' => 'png'],
                'headers' => [],
                'type' => 'image/png',
                'width' => 80,
                'height' => 40,
            ],
            [
                'params' => ['width' => 96, 'height' => 48, 'output' => 'webp'],
                'headers' => [],
                'type' => 'image/webp',
                'width' => 96,
                'height' => 48,
            ],
            [
                'params' => ['width' => 72, 'height' => 36],
                'headers' => ['accept' => 'image/webp'],
                'type' => 'image/webp',
                'width' => 72,
                'height' => 36,
            ],
            [
                'params' => [],
                'headers' => [],
                'type' => 'image/jpeg',
            ],
            [
                'params' => [],
                'headers' => ['accept' => 'image/webp'],
                'type' => 'image/webp',
            ],
            [
                'params' => [],
                'headers' => [],
                'type' => 'image/jpeg',
            ],
        ];

        foreach ($cases as $case) {
            $response = $this->client->call(
                Client::METHOD_GET,
                $path,
                \array_merge($this->headers(), $case['headers']),
                $case['params']
            );
            $this->assertEquals(200, $response['headers']['status-code'], $case['type']);
            $this->assertEquals($case['type'], $response['headers']['content-type'] ?? '', $case['type']);

            $image = \getimagesizefromstring($response['body']);
            $this->assertIsArray($image, $case['type']);
            $this->assertSame($case['type'], $image['mime'], $case['type']);
            if (isset($case['width'], $case['height'])) {
                $this->assertSame($case['width'], $image[0], $case['type']);
                $this->assertSame($case['height'], $image[1], $case['type']);
            }
        }

        // The cache is keyed by the format the client gets, not by the Accept
        // string: two browsers that both list webp share one entry, and a client
        // without webp is served the jpeg one.
        $first = $this->client->call(Client::METHOD_GET, $path, \array_merge($this->headers(), [
            'accept' => 'image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8',
        ]));
        $this->assertEquals(200, $first['headers']['status-code']);
        $this->assertEquals('image/webp', $first['headers']['content-type'] ?? '');

        $this->assertEventually(function () use ($path) {
            $second = $this->client->call(Client::METHOD_GET, $path, \array_merge($this->headers(), [
                'accept' => 'text/html,image/webp;q=0.9,*/*;q=0.5',
            ]));
            $this->assertEquals(200, $second['headers']['status-code']);
            $this->assertEquals('image/webp', $second['headers']['content-type'] ?? '');
            $this->assertEquals('hit', $second['headers']['x-appwrite-cache'] ?? '', 'a different Accept string that also lists webp must reuse the webp entry');
        });

        $plain = $this->client->call(Client::METHOD_GET, $path, \array_merge($this->headers(), ['accept' => 'image/jpeg']));
        $this->assertEquals(200, $plain['headers']['status-code']);
        $this->assertEquals('image/jpeg', $plain['headers']['content-type'] ?? '');

        // A miss and the hit after it send one and the same Cache-Control. The e2e
        // client keeps only the last value of a repeated header, so read them raw.
        $requestHeaders = [];
        foreach ($this->headers() as $name => $value) {
            $requestHeaders[] = $name . ': ' . $value;
        }
        $url = $this->client->getEndpoint() . $path . '?' . \http_build_query(['width' => 66, 'height' => 34]);
        $fetch = function () use ($url, $requestHeaders): array {
            $received = [];
            $handle = \curl_init($url);
            \curl_setopt_array($handle, [
                CURLOPT_HTTPHEADER => $requestHeaders,
                CURLOPT_RETURNTRANSFER => true,
                CURLOPT_TIMEOUT => 30,
                CURLOPT_HEADERFUNCTION => function ($curl, string $line) use (&$received): int {
                    $parts = \explode(':', $line, 2);
                    if (\count($parts) === 2) {
                        $received[\strtolower(\trim($parts[0]))][] = \trim($parts[1]);
                    }
                    return \strlen($line);
                },
            ]);
            \curl_exec($handle);
            $status = \curl_getinfo($handle, CURLINFO_RESPONSE_CODE);
            \curl_close($handle);

            return [$status, $received];
        };
        $assertHeaders = function (int $status, array $received, string $expected): void {
            $this->assertSame(200, $status, $expected);
            $this->assertSame([$expected], $received['x-appwrite-cache'] ?? null, $expected);
            $this->assertSame(['private, max-age=15552000'], $received['cache-control'] ?? null, $expected);
            $this->assertArrayNotHasKey('pragma', $received, $expected);
        };

        [$status, $received] = $fetch();
        $assertHeaders($status, $received, 'miss');

        // The entry is written after the miss is sent; a remote cache device can take a moment.
        $this->assertEventually(function () use ($fetch, $assertHeaders) {
            [$status, $received] = $fetch();
            $assertHeaders($status, $received, 'hit');
        });

        $missing = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/thumbnails/nope', $this->headers());
        $this->assertEquals(404, $missing['headers']['status-code']);
        $this->assertEquals('video_thumbnail_not_found', $missing['body']['type']);

        $cue = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/thumbnails/' . $this->timelineVttId($videoId),
            $this->headers()
        );
        $this->assertEquals(404, $cue['headers']['status-code']);
        $this->assertEquals('video_thumbnail_not_found', $cue['body']['type']);
    }

    // ---------------------------------------------------- embedded captions

    /**
     * Timeline extract registers soft text tracks from the source as ready
     * `videosCaptions` rows (empty fileId) and advertises them on the HLS master.
     * A CMAF rendition must expose that track from both masters: WebVTT from the
     * DASH MPD, and a VOD subtitle playlist from the HLS master.
     */
    public function testExtractEmbeddedCaptions(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFileWithCaptions()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $this->waitForTimeline($videoId);
        $embedded = $this->waitForEmbeddedCaption($videoId);
        $this->assertNotNull($embedded, 'Expected an auto-extracted caption after timeline');
        $this->assertEquals('ready', $embedded['status']);
        $this->assertEquals('eng', $embedded['language']);
        $this->assertSame('', $embedded['fileId'] ?? '');

        // GET list: confirm the extracted track is registered on the video.
        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $ids = \array_column($list['body']['captions'], '$id');
        $this->assertContains($embedded['$id'], $ids);

        $registered = null;
        foreach ($list['body']['captions'] as $caption) {
            if ($caption['$id'] === $embedded['$id']) {
                $registered = $caption;
                break;
            }
        }
        $this->assertNotNull($registered);
        $this->assertEquals('ready', $registered['status']);
        $this->assertEquals('eng', $registered['language']);
        $this->assertTrue(($registered['fileId'] ?? '') === '' || ($registered['fileId'] ?? null) === null);

        $vtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $embedded['$id'] . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $vtt['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $vtt['body']);
        $this->assertStringContainsString('EMBEDDED CUE', (string) $vtt['body']);

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        $profile = null;
        foreach ($profiles['body']['profiles'] as $candidate) {
            if (($candidate['name'] ?? '') === '360p') {
                $profile = $candidate;
                break;
            }
        }
        $this->assertNotNull($profile, '360p profile missing');

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $body = $this->waitForRenditionTerminalState($videoId, $rendition['body']['$id']);
        $this->assertEquals('ready', $body['status'], 'Short fixture encode should succeed');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXT-X-MEDIA:TYPE=SUBTITLES', (string) $master['body']);
        $this->assertStringContainsString('/captions/' . $embedded['$id'] . '/manifest', (string) $master['body']);

        $cmaf = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'cmaf',
        ]);
        $this->assertEquals(202, $cmaf['headers']['status-code']);
        $cmafBody = $this->waitForRenditionTerminalState($videoId, $cmaf['body']['$id']);
        $this->assertEquals('ready', $cmafBody['status'], 'Short fixture CMAF encode should succeed');

        $this->assertCmafCaptionPlayback($videoId, $embedded['$id'], 'EMBEDDED CUE');
    }

    /**
     * An extracted track tagged `und` can be retagged (name + ISO 639-2 code)
     * without replacing the file.
     */
    public function testExtractUndeterminedCaptionThenUpdateLanguage(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFileWithUndeterminedCaptions()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $this->waitForVideoProbed($videoId, 180);

        $embedded = null;
        $lastList = [];
        $deadline = \time() + 60;
        while (\time() < $deadline) {
            $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
            $lastList = $list['body'] ?? [];
            foreach ($lastList['captions'] ?? [] as $caption) {
                $fileId = $caption['fileId'] ?? '';
                if ($fileId === '') {
                    $embedded = $caption;
                    if (($caption['status'] ?? '') === 'ready') {
                        break 2;
                    }
                }
            }
            \usleep(500000);
        }
        $this->assertNotNull($embedded, 'Expected an auto-extracted caption, last list: ' . \json_encode($lastList));
        $this->assertEquals('ready', $embedded['status']);
        $this->assertEquals('und', $embedded['language']);
        $this->assertTrue($embedded['embedded'] ?? false);
        $this->assertTrue(($embedded['fileId'] ?? '') === '' || ($embedded['fileId'] ?? null) === null);

        $response = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $embedded['$id'], $this->headers(), [
            'name' => 'Hebrew',
            'language' => 'heb',
        ]);
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals('Hebrew', $response['body']['name']);
        $this->assertEquals('heb', $response['body']['language']);
        $this->assertEquals($embedded['$id'], $response['body']['$id']);
        $this->assertEquals('ready', $response['body']['status']);

        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $byId = \array_column($list['body']['captions'], null, '$id');
        $this->assertArrayHasKey($embedded['$id'], $byId);
        $this->assertEquals('heb', $byId[$embedded['$id']]['language']);
        $this->assertEquals('Hebrew', $byId[$embedded['$id']]['name']);
        $this->assertTrue(($byId[$embedded['$id']]['fileId'] ?? '') === '' || ($byId[$embedded['$id']]['fileId'] ?? null) === null);

        $vtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $embedded['$id'] . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $vtt['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $vtt['body']);
        $this->assertStringContainsString('EMBEDDED CUE', (string) $vtt['body']);
    }

    /**
     * A source with two soft text tracks registers both languages after timeline.
     */
    public function testExtractTwoEmbeddedCaptions(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFileWithTwoCaptions()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $this->waitForTimeline($videoId);
        $embedded = $this->waitForEmbeddedCaptions($videoId, 2);
        $this->assertCount(2, $embedded, 'Expected eng and fra auto-extracted captions');

        $byCode = [];
        foreach ($embedded as $caption) {
            $byCode[$caption['language']] = $caption;
            $this->assertEquals('ready', $caption['status']);
            $this->assertSame('', $caption['fileId'] ?? '');
        }

        $this->assertArrayHasKey('eng', $byCode);
        $this->assertArrayHasKey('fra', $byCode);
        $this->assertTrue($byCode['eng']['default'] || $byCode['fra']['default']);
        $this->assertFalse($byCode['eng']['default'] && $byCode['fra']['default'], 'Only one default track');

        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);
        $this->assertEqualsCanonicalizing(
            ['eng', 'fra'],
            \array_values(\array_unique(\array_column($list['body']['captions'], 'language')))
        );

        $engVtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $byCode['eng']['$id'] . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $engVtt['headers']['status-code']);
        $this->assertStringContainsString('EMBEDDED CUE EN', (string) $engVtt['body']);

        $fraVtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $byCode['fra']['$id'] . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $fraVtt['headers']['status-code']);
        $this->assertStringContainsString('EMBEDDED CUE FR', (string) $fraVtt['body']);
    }

    /**
     * Two untitled English tracks (full and forced) share a language and name.
     * Both must be registered; the second must not attach to the first row.
     */
    public function testExtractSameNameEmbeddedCaptions(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFileWithSameNameCaptions()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $this->waitForTimeline($videoId);
        $embedded = $this->waitForEmbeddedCaptions($videoId, 2);
        $this->assertCount(2, $embedded, 'Expected both untitled English tracks');

        $this->assertEquals('eng', $embedded[0]['language']);
        $this->assertEquals($embedded[0]['language'], $embedded[1]['language']);
        $this->assertEquals($embedded[0]['name'], $embedded[1]['name']);
        $this->assertTrue($embedded[0]['default'] xor $embedded[1]['default'], 'Only one default track');

        $full = null;
        $forced = null;
        foreach ($embedded as $caption) {
            $vtt = $this->client->call(
                Client::METHOD_GET,
                '/videos/' . $videoId . '/outputs/dash/captions/' . $caption['$id'] . '/manifest',
                $this->headers()
            );
            $this->assertEquals(200, $vtt['headers']['status-code']);
            $body = (string) $vtt['body'];
            if (\str_contains($body, 'EMBEDDED CUE FULL')) {
                $full = $body;
            }
            if (\str_contains($body, 'EMBEDDED CUE FORCED')) {
                $forced = $body;
            }
        }

        $this->assertNotNull($full, 'Full English cue was not stored on its own caption');
        $this->assertNotNull($forced, 'Forced English cue was not stored on its own caption');
        $this->assertStringNotContainsString('EMBEDDED CUE FORCED', $full);
        $this->assertStringNotContainsString('EMBEDDED CUE FULL', $forced);
    }

    /**
     * An eng upload created before the timeline finishes does not block
     * extraction: both tracks stay listed and the upload keeps default.
     */
    public function testExtractAlongsidePriorUpload(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFileWithCaptions()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        // Race the timeline job: an eng upload with default before waitForTimeline
        // so extraction often sees the upload already registered.
        $upload = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getOverrideCaptionFile()['$id'],
            'name' => 'English upload',
            'language' => 'eng',
            'default' => true,
        ]);
        $this->assertEquals(201, $upload['headers']['status-code']);
        $uploadId = $upload['body']['$id'];
        $this->assertTrue($upload['body']['default']);

        $this->waitForTimeline($videoId);
        $readyUpload = $this->waitForCaptionTerminalState($videoId, $uploadId);
        $this->assertEquals('ready', $readyUpload['status']);

        $embedded = $this->waitForEmbeddedCaption($videoId);
        $this->assertNotNull($embedded, 'Expected an auto-extracted eng track beside the upload');
        $this->assertEquals('eng', $embedded['language']);
        $this->assertEquals('ready', $embedded['status']);
        $this->assertNotEquals($uploadId, $embedded['$id']);

        // Re-assert default after extraction: an in-flight extract can still
        // race the create, so pin the authored track as the sole default here.
        $retag = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $uploadId, $this->headers(), [
            'default' => true,
        ]);
        $this->assertEquals(200, $retag['headers']['status-code']);
        $this->assertTrue($retag['body']['default']);

        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $byId = \array_column($list['body']['captions'], null, '$id');
        $this->assertArrayHasKey($uploadId, $byId);
        $this->assertArrayHasKey($embedded['$id'], $byId);
        $this->assertTrue($byId[$uploadId]['default']);
        $this->assertFalse($byId[$embedded['$id']]['default']);

        $vtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $embedded['$id'] . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $vtt['headers']['status-code']);
        $this->assertStringContainsString('EMBEDDED CUE', (string) $vtt['body']);
    }

    /**
     * An uploaded track for the same language outranks the auto-extracted row:
     * both stay listed, the upload takes the default flag, and the extracted
     * track only disappears when the user deletes it explicitly.
     */
    public function testUploadOutranksExtractedCaption(): void
    {
        $videoId = $this->createVideo($this->getVideoFileWithCaptions());
        $this->waitForTimeline($videoId);
        $embedded = $this->waitForEmbeddedCaption($videoId);
        $this->assertNotNull($embedded, 'Expected an auto-extracted caption after timeline');
        $embeddedId = $embedded['$id'];
        $this->createReadyRendition($videoId, 'hls');
        $this->createReadyRendition($videoId, 'cmaf');

        // Make the embedded eng track the current default so the transfer below
        // is deterministic regardless of which track extraction promoted.
        $retag = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId . '/captions/' . $embeddedId, $this->headers(), [
            'default' => true,
        ]);
        $this->assertEquals(200, $retag['headers']['status-code']);
        $this->assertTrue($retag['body']['default']);
        $this->assertTrue($retag['body']['embedded']);

        // Upload the same language WITHOUT asking for default: the upload
        // outranks the embedded default and takes the flag.
        $create = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getOverrideCaptionFile()['$id'],
            'name' => 'English upload',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $uploadId = $create['body']['$id'];
        $this->assertTrue($create['body']['default'], 'Upload should take the default from the embedded eng track');
        $this->assertFalse($create['body']['embedded']);

        $ready = $this->waitForCaptionTerminalState($videoId, $uploadId);
        $this->assertEquals('ready', $ready['status']);
        $this->assertEquals($this->getOverrideCaptionFile()['$id'], $ready['fileId']);

        // Both tracks stay listed — nothing is deleted implicitly.
        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $byId = \array_column($list['body']['captions'], null, '$id');
        $this->assertArrayHasKey($uploadId, $byId);
        $this->assertArrayHasKey($embeddedId, $byId);
        $this->assertTrue($byId[$uploadId]['default']);
        $this->assertFalse($byId[$embeddedId]['default']);
        $this->assertFalse($byId[$uploadId]['embedded']);
        $this->assertTrue($byId[$embeddedId]['embedded']);
        $this->assertEquals('English upload', $byId[$uploadId]['name']);

        $vtt = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $uploadId . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $vtt['headers']['status-code']);
        $this->assertStringContainsString('OVERRIDE CUE', (string) $vtt['body']);
        $this->assertStringNotContainsString('EMBEDDED CUE', (string) $vtt['body']);
        // Caption bytes are permission-gated and share a stable URL across
        // source replacements, so only a private cache may store them, briefly.
        $this->assertSame(
            'private, max-age=300',
            $vtt['headers']['cache-control'] ?? null
        );
        $etag = $vtt['headers']['etag'] ?? '';
        $this->assertNotSame('', $etag);
        $revalidated = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $uploadId . '/manifest',
            $this->headers() + ['if-none-match' => $etag]
        );
        $this->assertEquals(304, $revalidated['headers']['status-code']);

        // The HLS captions playlist must be valid VOD HLS: one MEDIA-SEQUENCE tag,
        // a comma-terminated EXTINF, and a closing ENDLIST.
        $playlist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/captions/' . $uploadId . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $playlist['headers']['status-code']);
        $this->assertSame(1, \substr_count($playlist['body'], '#EXT-X-MEDIA-SEQUENCE'));
        $this->assertStringContainsString('#EXT-X-MEDIA-SEQUENCE:0', (string) $playlist['body']);
        $this->assertCommaTerminatedExtinf((string) $playlist['body']);
        $this->assertStringContainsString('#EXT-X-ENDLIST', (string) $playlist['body']);

        // The CMAF rendition from the extracted track must publish this upload
        // from both masters as well.
        $this->assertCmafCaptionPlayback($videoId, $uploadId, 'OVERRIDE CUE');

        // The master advertises both tracks until the user curates.
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('/captions/' . $uploadId . '/manifest', (string) $master['body']);
        $this->assertStringContainsString('/captions/' . $embeddedId . '/manifest', (string) $master['body']);

        // Deletion is explicit: removing the extracted row takes it out of the
        // listing and the master; extraction never runs again to re-create it.
        $delete = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $embeddedId,
            $this->headers()
        );
        $this->assertEquals(204, $delete['headers']['status-code']);

        $list = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertNotContains($embeddedId, \array_column($list['body']['captions'], '$id'));
        $this->assertContains($uploadId, \array_column($list['body']['captions'], '$id'));

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('/captions/' . $uploadId . '/manifest', (string) $master['body']);
        $this->assertStringNotContainsString('/captions/' . $embeddedId . '/manifest', (string) $master['body']);
    }

    /**
     * PUT only renames the video; derived artifacts stay in place.
     */
    public function testUpdateNameLeavesDerivedArtifacts(): void
    {
        $ready = $this->createReadyVideo($this->getVideoFileWithCaptions(), 'Original name');
        $videoId = $ready['$id'];

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);

        $embedded = $this->waitForEmbeddedCaption($videoId);
        $this->assertNotNull($embedded);
        $captionId = $embedded['$id'];

        $profile = $this->profile('360p');
        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];
        $encoded = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $encoded['status']);

        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'name' => 'Still the same source',
        ]);
        $this->assertEquals(200, $update['headers']['status-code']);
        $this->assertEquals('Still the same source', $update['body']['name']);
        $this->assertEquals($this->getVideoFileWithCaptions()['$id'], $update['body']['fileId']);

        $renditions = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());
        $this->assertEquals(200, $renditions['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $renditions['body']['total']);
        $this->assertContains($renditionId, \array_column($renditions['body']['renditions'], '$id'));

        $captions = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $captions['headers']['status-code']);
        $this->assertContains($captionId, \array_column($captions['body']['captions'], '$id'));
    }

    /**
     * Audio-only sources are accepted; the create job probes duration with
     * zero dimensions and produces no WebVTT.
     */
    public function testAudioOnlyVideoProducesNoVtt(): void
    {
        $create = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getAudioOnlyFile()['$id'],
        ]);
        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];

        $probed = $this->waitForVideoProbed($videoId);
        $this->assertGreaterThan(0, (int) $probed['duration']);
        $this->assertSame(0, (int) $probed['width']);
        $this->assertSame(0, (int) $probed['height']);

        // No video track: the job reports skipped rather than error, and the
        // timeline endpoint keeps its 404.
        $settled = $this->waitForTimelineTerminalState($videoId);
        $this->assertSame('skipped', $settled['timelineStatus']);
        $this->assertSame('', $settled['timelineError']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_timelines_not_found', $response['body']['type']);
    }

    /**
     * An audio-only source still encodes. The packager omits the video rung
     * when the probe finds no picture, so the HLS master lists audio only.
     */
    public function testAudioOnlyRenditionReachesReady(): void
    {
        $video = $this->createReadyVideo($this->getAudioOnlyFile());
        $this->assertSame(0, (int) $video['width']);
        $this->assertSame(0, (int) $video['height']);
        $this->assertGreaterThan(0, (int) $video['duration']);
        $this->assertNotSame('', \trim((string) ($video['audioCodec'] ?? '')));

        $profile = $this->profile('360p');
        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $video['$id'] . '/renditions', $this->headers(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $this->assertEquals('pending', $rendition['body']['status']);
        $this->assertEquals('hls', $rendition['body']['output']);

        $body = $this->waitForRenditionTerminalState($video['$id'], $rendition['body']['$id']);
        $this->assertEquals('ready', $body['status'], 'Audio-only rendition did not finish');
        $this->assertSame(100, $body['progress']);
        $this->assertEquals('hls', $body['output']);

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $video['$id'] . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);
        $masterBody = (string) $master['body'];
        $this->assertStringContainsString('#EXTM3U', $masterBody);
        $this->assertStringContainsString('#EXT-X-MEDIA:TYPE=AUDIO', $masterBody);
        // The muxer still emits one variant. It carries only AAC, and RESOLUTION
        // is omitted because an audio-only source has no frame size.
        $this->assertStringContainsString('CODECS="mp4a.40.2"', $masterBody);
        $this->assertStringNotContainsString('RESOLUTION=', $masterBody);
        $this->assertStringNotContainsString('avc1', $masterBody);

        $playlist = $this->client->call(Client::METHOD_GET, $this->manifestUri($masterBody), $this->headers());
        $this->assertEquals(200, $playlist['headers']['status-code']);
        $this->assertStringContainsString('#EXTINF', (string) $playlist['body']);
        $this->assertStringContainsString('#EXT-X-ENDLIST', (string) $playlist['body']);
    }

    /**
     * Not-found and invalid create inputs.
     */
    public function testVideoCreateAndLookupErrors(): void
    {
        $unknown = 'doesnotexist';
        $response = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $unknown . '/renditions',
            $this->headers(),
            ['profileId' => 'x', 'output' => 'hls']
        );
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_not_found', $response['body']['type']);

        $timeline = $this->client->call(Client::METHOD_GET, '/videos/' . $unknown . '/timeline', $this->headers());
        $this->assertEquals(404, $timeline['headers']['status-code']);
        $this->assertEquals('video_not_found', $timeline['body']['type']);

        $missingBucket = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => 'doesnotexist',
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(404, $missingBucket['headers']['status-code']);
        $this->assertEquals('storage_bucket_not_found', $missingBucket['body']['type']);

        $missingFile = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => 'doesnotexist',
        ]);
        $this->assertEquals(404, $missingFile['headers']['status-code']);
        $this->assertEquals('storage_file_not_found', $missingFile['body']['type']);
    }

    // ------------------------------------------------------------------ delete

    /**
     * A live encode (started/ended) within the retention window
     * blocks video delete. Pending, aged live, and aborted rows do not.
     */
    public function testDeleteVideoBlockedWhileRenditionInProgress(): void
    {
        $projectId = $this->getProject()['$id'];
        $profileId = $this->profile('360p')['$id'];

        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];

        $pending = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $pending['headers']['status-code']);
        $pendingId = $pending['body']['$id'];
        // Wait for encode to finish, then seed pending so a racing worker cannot
        // claim the row between the park and the delete.
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $pendingId)['status']);
        $this->timeTravelRendition($projectId, $pendingId, status: 'pending');
        // A running timeline is its own gate; keep this test on renditions.
        $this->waitForTimelineTerminalState($videoId);

        $allowedPending = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $allowedPending['headers']['status-code']);

        foreach (['started', 'ended'] as $status) {
            $ready = $this->createReadyVideo();
            $videoId = $ready['$id'];

            $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
                'profileId' => $profileId,
                'output' => 'hls',
            ]);
            $this->assertEquals(202, $rendition['headers']['status-code']);
            $renditionId = $rendition['body']['$id'];

            // Wait for encode to finish, then seed the live status so a racing
            // worker cannot settle the row after the 409 assertion.
            $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $renditionId)['status'], $status);
            $this->timeTravelRendition($projectId, $renditionId, status: $status);
            $this->waitForTimelineTerminalState($videoId);

            $blocked = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
            $this->assertEquals(409, $blocked['headers']['status-code'], $status);
            $this->assertEquals('video_rendition_in_progress', $blocked['body']['type'], $status);

            $stillThere = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
            $this->assertEquals(200, $stillThere['headers']['status-code'], $status);

            $this->timeTravelRendition($projectId, $renditionId, status: $status, updatedAt: '2020-01-01T00:00:00Z');

            $allowed = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
            $this->assertEquals(204, $allowed['headers']['status-code'], $status);

            $gone = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
            $this->assertEquals(404, $gone['headers']['status-code'], $status);
        }

        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $abortedId = $rendition['body']['$id'];
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $abortedId)['status']);
        $this->timeTravelRendition($projectId, $abortedId, status: 'aborted');
        $this->waitForTimelineTerminalState($videoId);

        $allowed = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $allowed['headers']['status-code']);
    }

    /**
     * A running timeline within the retention window blocks video delete:
     * the cascade would remove the scratch folder ffmpeg is tiling into.
     * Pending, finished and aged timelines do not block.
     */
    public function testDeleteVideoBlockedWhileTimelineInProgress(): void
    {
        $projectId = $this->getProject()['$id'];

        // Test for SUCCESS: a finished timeline does not block.
        $videoId = $this->createVideo();
        $this->assertEquals('ready', $this->waitForTimelineTerminalState($videoId)['timelineStatus']);

        $allowed = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $allowed['headers']['status-code']);

        // Test for SUCCESS: a pending timeline exits on its claim, so it does not block.
        $videoId = $this->createVideo();
        $this->waitForTimelineTerminalState($videoId);
        $this->timeTravelVideo($projectId, $videoId, status: 'pending');

        $allowed = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $allowed['headers']['status-code']);

        // Test for FAILURE: a running timeline blocks until it ages past retention.
        $videoId = $this->createVideo();
        // Seed after the real job settles, so no worker moves the status after the 409.
        $this->waitForTimelineTerminalState($videoId);
        $this->timeTravelVideo($projectId, $videoId, status: 'started');

        $blocked = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(409, $blocked['headers']['status-code']);
        $this->assertEquals('video_timeline_in_progress', $blocked['body']['type']);

        $stillThere = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(200, $stillThere['headers']['status-code']);

        $this->timeTravelVideo($projectId, $videoId, status: 'started', updatedAt: '2020-01-01T00:00:00Z');

        $allowed = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $allowed['headers']['status-code']);

        $gone = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(404, $gone['headers']['status-code']);
    }

    /**
     * A live encode (started/ended) within the retention window
     * blocks rendition delete. Pending and aged live rows do not.
     */
    public function testDeleteRenditionBlockedWhileInProgress(): void
    {
        $projectId = $this->getProject()['$id'];
        $profileId = $this->profile('360p')['$id'];

        $ready = $this->createReadyVideo();
        $videoId = $ready['$id'];

        $pending = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $pending['headers']['status-code']);
        $pendingId = $pending['body']['$id'];
        // Wait for encode to finish, then seed pending so a racing worker cannot
        // claim the row between the park and the delete.
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $pendingId)['status']);
        $this->timeTravelRendition($projectId, $pendingId, status: 'pending');

        $allowedPending = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/renditions/' . $pendingId,
            $this->headers()
        );
        $this->assertEquals(204, $allowedPending['headers']['status-code']);

        foreach (['started', 'ended'] as $status) {
            $live = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
                'profileId' => $profileId,
                'output' => 'hls',
            ]);
            $this->assertEquals(202, $live['headers']['status-code'], $status);
            $liveId = $live['body']['$id'];
            // Wait for encode to finish, then seed the live status so a racing
            // worker cannot settle the row after the 409 assertion.
            $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $liveId)['status'], $status);
            $this->timeTravelRendition($projectId, $liveId, status: $status);

            $blocked = $this->client->call(
                Client::METHOD_DELETE,
                '/videos/' . $videoId . '/renditions/' . $liveId,
                $this->headers()
            );
            $this->assertEquals(409, $blocked['headers']['status-code'], $status);
            $this->assertEquals('video_rendition_in_progress', $blocked['body']['type'], $status);

            $stillThere = $this->client->call(
                Client::METHOD_GET,
                '/videos/' . $videoId . '/renditions/' . $liveId,
                $this->headers()
            );
            $this->assertEquals(200, $stillThere['headers']['status-code'], $status);
            $this->assertEquals($status, $stillThere['body']['status'], $status);

            $this->timeTravelRendition($projectId, $liveId, status: $status, updatedAt: '2020-01-01T00:00:00Z');

            $allowed = $this->client->call(
                Client::METHOD_DELETE,
                '/videos/' . $videoId . '/renditions/' . $liveId,
                $this->headers()
            );
            $this->assertEquals(204, $allowed['headers']['status-code'], $status);

            $gone = $this->client->call(
                Client::METHOD_GET,
                '/videos/' . $videoId . '/renditions/' . $liveId,
                $this->headers()
            );
            $this->assertEquals(404, $gone['headers']['status-code'], $status);
        }
    }

    /**
     * A live caption job (started) within the retention window blocks caption
     * delete. Pending and aged started rows do not.
     */
    public function testDeleteCaptionBlockedWhileInProgress(): void
    {
        $projectId = $this->getProject()['$id'];
        $videoId = $this->createReadyVideo()['$id'];

        $pending = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'Pending English',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $pending['headers']['status-code']);
        $pendingId = $pending['body']['$id'];
        // Wait for the caption job to finish, then seed pending so a racing
        // worker cannot claim the row between the park and the delete.
        $this->assertEquals('ready', $this->waitForCaptionTerminalState($videoId, $pendingId)['status']);
        $this->timeTravelCaption($projectId, $pendingId, status: 'pending');

        $allowedPending = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $pendingId,
            $this->headers()
        );
        $this->assertEquals(204, $allowedPending['headers']['status-code']);

        $live = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'Started French',
            'language' => 'fra',
        ]);
        $this->assertEquals(201, $live['headers']['status-code']);
        $liveId = $live['body']['$id'];
        // Wait for the caption job to finish, then seed started so a racing
        // worker cannot settle the row after the 409 assertion.
        $readyBody = $this->waitForCaptionTerminalState($videoId, $liveId);
        $this->assertEquals('ready', $readyBody['status']);
        $this->timeTravelCaption($projectId, $liveId, status: 'started');

        $blocked = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $liveId,
            $this->headers()
        );
        $this->assertEquals(409, $blocked['headers']['status-code']);
        $this->assertEquals('video_caption_in_progress', $blocked['body']['type']);

        // Captions have no Get route; list is the read surface for a single row.
        $stillThere = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $stillThere['headers']['status-code']);
        $byId = \array_column($stillThere['body']['captions'] ?? [], null, '$id');
        $this->assertArrayHasKey($liveId, $byId);
        $this->assertEquals('started', $byId[$liveId]['status']);

        $this->timeTravelCaption($projectId, $liveId, status: 'started', updatedAt: '2020-01-01T00:00:00Z');

        $allowed = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $liveId,
            $this->headers()
        );
        $this->assertEquals(204, $allowed['headers']['status-code']);

        $gone = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', $this->headers());
        $this->assertEquals(200, $gone['headers']['status-code']);
        $this->assertArrayNotHasKey($liveId, \array_column($gone['body']['captions'] ?? [], null, '$id'));
    }

    public function testDeleteVideo(): void
    {
        $videoId = $this->createVideo();
        // Let the create-time timeline job finish so it cannot write into the video after delete.
        $this->waitForTimeline($videoId);

        $renditionId = $this->createRendition($videoId, 'hls');
        $ready = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $ready['status']);

        $response = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(204, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertEquals(404, $response['headers']['status-code']);
        $this->assertEquals('video_not_found', $response['body']['type']);

        // The deletes worker cascades renditions, captions and their segments.
        $deadline = \time() + 30;
        $renditions = null;

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());

            // Once the video row is gone the endpoint 404s, which is itself proof
            // the cascade completed.
            if ($response['headers']['status-code'] === 404) {
                $renditions = 0;
                break;
            }

            $renditions = $response['body']['total'] ?? null;

            if ($renditions === 0) {
                break;
            }

            \usleep(500000);
        }

        $this->assertSame(0, $renditions, 'Deletes worker did not cascade the video renditions');
    }

    /**
     * A VOD captions playlist carries a duration-only EXTINF: `#EXTINF:<seconds>,`
     * with the comma at the end of the line.
     */
    private function assertCommaTerminatedExtinf(string $playlist): void
    {
        $playlist = \str_replace(["\r\n", "\r"], "\n", $playlist);

        foreach (\explode("\n", $playlist) as $line) {
            if (!\str_starts_with($line, '#EXTINF:')) {
                continue;
            }

            $value = \substr($line, \strlen('#EXTINF:'));
            if ($value === '' || !\str_ends_with($value, ',')) {
                continue;
            }

            $duration = \substr($value, 0, -1);
            if ($duration !== '' && \strspn($duration, '0123456789.') === \strlen($duration)) {
                return;
            }
        }

        $this->fail('Playlist is missing a comma-terminated EXTINF duration');
    }

    /**
     * Follow the subtitle URLs published by both CMAF masters.
     *
     * CMAF-DASH addresses WebVTT at `/outputs/cmaf/captions/{id}/manifest`.
     * CMAF-HLS points its subtitle playlist at the HLS output, because that
     * same CMAF path is what the MPD fetches as `text/vtt`. Building either
     * URL here would let a master that advertises the wrong one keep passing.
     */
    private function assertCmafCaptionPlayback(string $videoId, string $captionId, string $cue): void
    {
        $hls = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers());
        $this->assertEquals(200, $hls['headers']['status-code']);

        $playlistUri = $this->subtitleUri((string) $hls['body'], $captionId);
        $playlist = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($playlistUri), $this->headers());
        $this->assertEquals(200, $playlist['headers']['status-code']);
        $this->assertStringContainsString('application/x-mpegurl', (string) ($playlist['headers']['content-type'] ?? ''));
        $this->assertSame(1, \substr_count((string) $playlist['body'], '#EXT-X-MEDIA-SEQUENCE'));
        $this->assertStringContainsString('#EXT-X-MEDIA-SEQUENCE:0', (string) $playlist['body']);
        $this->assertCommaTerminatedExtinf((string) $playlist['body']);
        $this->assertStringContainsString('#EXT-X-ENDLIST', (string) $playlist['body']);

        $dash = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->headers());
        $this->assertEquals(200, $dash['headers']['status-code']);

        // AdaptationSet@id is an unsignedInt unique within the Period, and every
        // Representation needs @id and @bandwidth, caption sets included.
        $document = new \DOMDocument();
        $this->assertNotFalse(@$document->loadXML((string) $dash['body']), 'MPD is not valid XML');
        $adaptationIds = [];
        $captionSets = 0;
        foreach ($document->getElementsByTagName('AdaptationSet') as $set) {
            $adaptationId = $set->getAttribute('id');
            $this->assertTrue(\ctype_digit($adaptationId), 'AdaptationSet@id is not numeric');
            $adaptationIds[] = $adaptationId;

            if ($set->getAttribute('mimeType') !== 'text/vtt') {
                continue;
            }
            $captionSets++;
            foreach ($set->getElementsByTagName('Representation') as $representation) {
                $this->assertNotSame('', $representation->getAttribute('id'), 'Caption Representation is missing @id');
                $this->assertTrue(\ctype_digit($representation->getAttribute('bandwidth')), 'Caption Representation is missing @bandwidth');
            }
        }
        $this->assertGreaterThanOrEqual(1, $captionSets, 'MPD has no caption AdaptationSet');
        $this->assertSame(\array_unique($adaptationIds), $adaptationIds, 'AdaptationSet ids repeat within the Period');

        $vttUri = $this->subtitleBaseUrl((string) $dash['body'], $captionId);
        $vtt = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($vttUri), $this->headers());
        $this->assertEquals(200, $vtt['headers']['status-code']);
        $this->assertStringContainsString('text/vtt', (string) ($vtt['headers']['content-type'] ?? ''));
        $this->assertStringContainsString('WEBVTT', (string) $vtt['body']);
        $this->assertStringContainsString($cue, (string) $vtt['body']);
    }

    /**
     * `URI` of the EXT-X-MEDIA subtitle entry for this caption.
     */
    private function subtitleUri(string $master, string $captionId): string
    {
        $needle = '/captions/' . $captionId . '/manifest';

        foreach (\explode("\n", $master) as $line) {
            if (!\str_contains($line, 'TYPE=SUBTITLES') || !\str_contains($line, $needle)) {
                continue;
            }

            $marker = 'URI="';
            $start = \strpos($line, $marker);
            if ($start === false) {
                continue;
            }

            $start += \strlen($marker);
            $end = \strpos($line, '"', $start);
            if ($end === false) {
                continue;
            }

            return \substr($line, $start, $end - $start);
        }

        $this->fail('CMAF HLS master did not reference a subtitle playlist for ' . $captionId);
    }

    /**
     * The HLS subtitles line for one caption in the current master.
     */
    private function subtitleLine(string $videoId, string $captionId): string
    {
        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $response['headers']['status-code']);

        foreach (\explode("\n", (string) $response['body']) as $raw) {
            $line = \trim($raw);
            if (\str_starts_with($line, '#EXT-X-MEDIA:') && \str_contains($line, '/captions/' . $captionId . '/manifest')) {
                return $line;
            }
        }

        $this->fail('HLS master did not list subtitle ' . $captionId);
    }

    /**
     * WebVTT body of the first segment the HLS captions playlist lists.
     */
    private function hlsCaptionCue(string $videoId, string $captionId): string
    {
        $playlist = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $playlist['headers']['status-code']);

        $segmentUri = $this->firstPlaylistSegmentUri((string) $playlist['body']);
        $this->assertNotSame('', $segmentUri, 'HLS captions playlist did not reference a segment');

        $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($segmentUri), $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code']);

        return (string) $segment['body'];
    }

    /**
     * Current WebVTT body served for a caption.
     */
    private function captionCue(string $videoId, string $captionId): string
    {
        $response = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/dash/captions/' . $captionId . '/manifest',
            $this->headers()
        );
        $this->assertEquals(200, $response['headers']['status-code']);

        return (string) $response['body'];
    }

    /**
     * BaseURL of the WebVTT adaptation set for this caption.
     */
    private function subtitleBaseUrl(string $mpd, string $captionId): string
    {
        $needle = '/captions/' . $captionId . '/manifest';
        $open = '<BaseURL>';
        $offset = 0;

        while (($start = \strpos($mpd, $open, $offset)) !== false) {
            $start += \strlen($open);
            $end = \strpos($mpd, '</BaseURL>', $start);
            if ($end === false) {
                break;
            }

            $uri = \html_entity_decode(\substr($mpd, $start, $end - $start), ENT_QUOTES | ENT_HTML5, 'UTF-8');
            if (\str_contains($uri, $needle)) {
                return $uri;
            }

            $offset = $end;
        }

        $this->fail('CMAF DASH master did not reference a WebVTT subtitle for ' . $captionId);
    }

    /**
     * Walk every STREAM-INF, AUDIO, and SUBTITLES media URI on an HLS master
     * and fetch the playlist plus first media segment — the same requests
     * hls.js / Safari make when enumerating or locking onto a rung.
     *
     * @return array{variants: int, audios: int, subtitles: int}
     */
    private function assertHlsLadderPlayable(string $master): array
    {
        $variants = 0;
        $audios = 0;
        $subtitles = 0;
        $pendingStream = false;

        foreach (\explode("\n", $master) as $raw) {
            $line = \trim($raw);
            if ($line === '') {
                continue;
            }

            if (\str_starts_with($line, '#EXT-X-MEDIA:') && \str_contains($line, 'TYPE=AUDIO')) {
                $uri = $this->attributeValue($line, 'URI');
                $this->assertNotSame('', $uri, 'AUDIO media entry is missing URI');
                $this->assertMediaPlaylistPlayable($uri);
                $audios++;
                continue;
            }

            if (\str_starts_with($line, '#EXT-X-MEDIA:') && \str_contains($line, 'TYPE=SUBTITLES')) {
                $uri = $this->attributeValue($line, 'URI');
                $this->assertNotSame('', $uri, 'SUBTITLES media entry is missing URI');
                $this->assertMediaPlaylistPlayable($uri);
                $subtitles++;
                continue;
            }

            if (\str_starts_with($line, '#EXT-X-STREAM-INF:')) {
                $pendingStream = true;
                continue;
            }

            if (!$pendingStream || \str_starts_with($line, '#')) {
                continue;
            }

            $this->assertMediaPlaylistPlayable($line);
            $variants++;
            $pendingStream = false;
        }

        $this->assertGreaterThan(0, $variants, 'HLS master advertised no video variants');

        return ['variants' => $variants, 'audios' => $audios, 'subtitles' => $subtitles];
    }

    /**
     * Fetch a media playlist and its first non-init segment.
     */
    private function assertMediaPlaylistPlayable(string $uri): void
    {
        $playlist = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($uri), $this->headers());
        $this->assertEquals(200, $playlist['headers']['status-code'], 'Playlist unreachable: ' . $uri);
        $this->assertStringContainsString('#EXTINF', (string) $playlist['body'], 'Playlist has no media: ' . $uri);

        $segmentUri = $this->firstPlaylistSegmentUri((string) $playlist['body']);
        $this->assertNotSame('', $segmentUri, 'Playlist has no segment URI: ' . $uri);

        $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($segmentUri), $this->headers());
        $this->assertEquals(200, $segment['headers']['status-code'], 'Segment unreachable: ' . $segmentUri);
        $this->assertNotEmpty($segment['body'], 'Empty segment: ' . $segmentUri);
    }

    /**
     * First media URL after an EXTINF (skips EXT-X-MAP init segments).
     */
    private function firstPlaylistSegmentUri(string $playlist): string
    {
        $sawInf = false;

        foreach (\explode("\n", $playlist) as $raw) {
            $line = \trim($raw);
            if ($line === '') {
                continue;
            }

            if (\str_starts_with($line, '#EXTINF:')) {
                $sawInf = true;
                continue;
            }

            if (!$sawInf || \str_starts_with($line, '#')) {
                continue;
            }

            return $line;
        }

        return '';
    }

    /**
     * Walk every Representation in an MPD and fetch its Initialization plus
     * first SegmentURL — what dash.js / Shaka / ExoPlayer request per rung.
     *
     * @return array{video: int, audio: int, other: int}
     */
    private function assertDashLadderPlayable(string $mpd): array
    {
        $document = new \DOMDocument();
        $loaded = @$document->loadXML($mpd);
        $this->assertNotFalse($loaded, 'MPD is not valid XML');

        $counts = ['video' => 0, 'audio' => 0, 'other' => 0];

        foreach ($document->getElementsByTagName('AdaptationSet') as $set) {
            // Captions (text/vtt) only carry a BaseURL on the Representation.
            if ($set->getAttribute('mimeType') === 'text/vtt') {
                continue;
            }

            $contentType = $set->getAttribute('contentType');
            $bucket = match ($contentType) {
                'video' => 'video',
                'audio' => 'audio',
                default => 'other',
            };

            foreach ($set->getElementsByTagName('Representation') as $representation) {
                $baseUrl = '';
                foreach ($representation->childNodes as $child) {
                    if ($child instanceof \DOMElement && $child->tagName === 'BaseURL') {
                        $baseUrl = \html_entity_decode(\trim($child->textContent), ENT_QUOTES | ENT_HTML5, 'UTF-8');
                        break;
                    }
                }
                $this->assertNotSame('', $baseUrl, 'Representation is missing BaseURL');

                $init = '';
                $media = '';
                foreach ($representation->getElementsByTagName('Initialization') as $initialization) {
                    $init = $initialization->getAttribute('sourceURL');
                    break;
                }
                foreach ($representation->getElementsByTagName('SegmentURL') as $segmentUrl) {
                    $media = $segmentUrl->getAttribute('media');
                    break;
                }

                $this->assertNotSame('', $init, 'Representation is missing Initialization');
                $this->assertNotSame('', $media, 'Representation is missing SegmentURL');

                foreach ([$init, $media] as $relative) {
                    $absolute = $this->joinManifestUrl($baseUrl, $relative);
                    $response = $this->client->call(
                        Client::METHOD_GET,
                        $this->manifestRequestPath($absolute),
                        $this->headers()
                    );
                    $this->assertEquals(
                        200,
                        $response['headers']['status-code'],
                        'DASH asset unreachable: ' . $absolute
                    );
                    $this->assertNotEmpty($response['body'], 'Empty DASH asset: ' . $absolute);
                }

                $counts[$bucket]++;
            }
        }

        $this->assertGreaterThan(0, $counts['video'], 'MPD has no video representations');

        return $counts;
    }

    /**
     * Resolve a SegmentList relative URL against a Representation BaseURL.
     */
    private function joinManifestUrl(string $base, string $relative): string
    {
        if (\str_starts_with($relative, '/')) {
            return $relative;
        }

        return \rtrim($base, '/') . '/' . \ltrim($relative, '/');
    }

    /**
     * The token sitting between two fixed markers in a playlist or manifest.
     */
    private function playlistToken(string $body, string $before, string $after, string $failure): string
    {
        $at = \strpos($body, $before);
        $this->assertNotFalse($at, $failure);

        $start = $at + \strlen($before);
        $end = \strpos($body, $after, $start);
        $this->assertNotFalse($end, $failure);

        $token = \substr($body, $start, $end - $start);
        $this->assertNotSame('', $token, $failure);

        return $token;
    }

    /**
     * Quoted attribute value from an #EXT-X-* attribute list.
     */
    private function attributeValue(string $line, string $name): string
    {
        $marker = $name . '="';
        $start = \strpos($line, $marker);
        if ($start === false) {
            return '';
        }

        $start += \strlen($marker);
        $end = \strpos($line, '"', $start);
        if ($end === false) {
            return '';
        }

        return \substr($line, $start, $end - $start);
    }

    /**
     * H.264 with 10 bits per sample is High 10 profile, which browsers and
     * most devices cannot decode. The master playlist names the profile the
     * encoder really wrote, so it shows whether a 10-bit source was brought
     * down to 8 bits.
     */
    public function testATenBitSourceIsEncodedAsEightBitH264(): void
    {
        $videoId = $this->createReadyVideo($this->getTenBitVideoFile())['$id'];
        $this->createReadyRendition($videoId, 'hls');

        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $variant = '';
        foreach (\explode("\n", (string) $master['body']) as $line) {
            if (\str_starts_with($line, '#EXT-X-STREAM-INF')) {
                $variant = $line;
                break;
            }
        }

        // avc1.PPCCLL: PP is the profile, 64 for High and 6e for High 10.
        $codecs = \strtolower($this->attributeValue($variant, 'CODECS'));
        $this->assertStringContainsString('avc1.64', $codecs, 'Expected High profile, got: ' . $codecs);
        $this->assertStringNotContainsString('avc1.6e', $codecs);
    }

    /**
     * Bits per second a rendition's HLS video variant streams at: the bytes of
     * every segment its playlist names over their summed EXTINF seconds,
     * MPEG-TS overhead included.
     */
    private function videoBitRate(string $videoId, string $renditionId): float
    {
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/hls/master.m3u8', $this->headers());
        $this->assertEquals(200, $master['headers']['status-code']);

        $uri = '';
        $variant = false;
        foreach (\explode("\n", (string) $master['body']) as $raw) {
            $line = \trim($raw);
            if (\str_starts_with($line, '#EXT-X-STREAM-INF:')) {
                $variant = true;
                continue;
            }
            if (!$variant || $line === '' || \str_starts_with($line, '#')) {
                continue;
            }
            if (\str_contains($line, '/renditions/' . $renditionId . '/')) {
                $uri = $line;
                break;
            }
            $variant = false;
        }
        $this->assertNotSame('', $uri, 'The master names no video variant of this rendition');

        $playlist = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($uri), $this->headers());
        $this->assertEquals(200, $playlist['headers']['status-code'], 'Playlist unreachable: ' . $uri);

        $seconds = 0.0;
        $bytes = 0;
        foreach (\explode("\n", (string) $playlist['body']) as $raw) {
            $line = \trim($raw);
            if (\str_starts_with($line, '#EXTINF:')) {
                $seconds += (float) \explode(',', \substr($line, \strlen('#EXTINF:')))[0];
                continue;
            }
            if ($line === '' || \str_starts_with($line, '#')) {
                continue;
            }
            $segment = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath($line), $this->headers());
            $this->assertEquals(200, $segment['headers']['status-code'], 'Segment unreachable: ' . $line);
            $bytes += \strlen((string) $segment['body']);
        }
        $this->assertGreaterThan(0, $seconds, 'The variant playlist lists no media time: ' . $uri);

        return $bytes * 8 / $seconds;
    }

    /**
     * Manifest URLs are absolute paths (`/v1/videos/...`). The test client
     * already prefixes `/v1`.
     */
    private function manifestRequestPath(string $uri): string
    {
        if (\str_starts_with($uri, '/v1/')) {
            return \substr($uri, 3);
        }

        return $uri;
    }

    /**
     * 854x480 h264 profile. Bitrates must differ per caller: tests in one
     * process share a project, and geometry + bitrates + codec are unique.
     */
    private function createProfile(string $name, int $videoBitRate): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->headers(), [
            'profileId' => Id::unique(),
            'name' => $name,
            'videoBitRate' => $videoBitRate,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    private function createReadyCaption(string $videoId): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->headers(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
            'default' => true,
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);
        $captionId = $response['body']['$id'];

        $body = $this->waitForCaptionTerminalState($videoId, $captionId);
        $this->assertEquals('ready', $body['status'], 'Caption did not become ready');

        return $captionId;
    }

    /**
     * Path of the first quoted URI in a manifest, without the project query.
     */
    private function manifestUri(string $manifest): string
    {
        $marker = 'URI="';
        $start = \strpos($manifest, $marker);
        $this->assertNotFalse($start, 'Manifest did not reference a URI');
        $start += \strlen($marker);
        $end = \strpos($manifest, '"', $start);
        $this->assertNotFalse($end, 'Manifest URI was not closed');

        $uri = \substr($manifest, $start, $end - $start);
        $query = \strpos($uri, '?');
        if ($query !== false) {
            $uri = \substr($uri, 0, $query);
        }
        if (\str_starts_with($uri, '/v1')) {
            $uri = \substr($uri, 3);
        }

        return $uri;
    }

    /**
     * @return array<string, mixed>
     */
    private function profile(string $name): array
    {
        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->headers());
        foreach ($profiles['body']['profiles'] ?? [] as $candidate) {
            if (($candidate['name'] ?? '') === $name) {
                return $candidate;
            }
        }

        $this->fail('Profile ' . $name . ' missing');
    }

    /**
     * Id of the `timeline.vtt` row. It sits in `videosTimelines` beside the
     * thumbnail sheets and is not returned by any API.
     */
    private function timelineVttId(string $videoId): string
    {
        $stored = '';
        $access = function () use ($videoId, &$stored): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(function () use ($factory, $videoId, &$stored): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $rows = $dbForProject->find('videosTimelines', [
                    Query::equal('videoId', [$videoId]),
                    Query::equal('name', ['timeline.vtt']),
                    Query::limit(1),
                ]);

                if (isset($rows[0])) {
                    $stored = $rows[0]->getId();
                }
            });
        };

        if (Coroutine::getCid() >= 0) {
            $access();
        } else {
            run($access);
        }

        $this->assertNotSame('', $stored, 'timeline.vtt row missing for ' . $videoId);

        return $stored;
    }

    private function timeTravelRendition(
        string $projectId,
        string $renditionId,
        ?string $status = null,
        ?string $updatedAt = null
    ): void {
        $command = (new Command('docker'))
            ->argument('exec')
            ->argument('appwrite')
            ->argument('task-time-travel')
            ->argument('--projectId=' . $projectId)
            ->argument('--resourceType=videos_rendition')
            ->argument('--resourceId=' . $renditionId);

        if ($status !== null) {
            $command->argument('--status=' . $status);
        }
        if ($updatedAt !== null) {
            $command->argument('--updatedAt=' . $updatedAt);
        }

        $stdout = '';
        $stderr = '';
        $code = Console::execute($command, '', $stdout, $stderr);
        $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");
    }

    private function timeTravelVideo(
        string $projectId,
        string $videoId,
        ?string $status = null,
        ?string $updatedAt = null
    ): void {
        $command = (new Command('docker'))
            ->argument('exec')
            ->argument('appwrite')
            ->argument('task-time-travel')
            ->argument('--projectId=' . $projectId)
            ->argument('--resourceType=video')
            ->argument('--resourceId=' . $videoId);

        // Seeds timelineStatus: a video has no status of its own.
        if ($status !== null) {
            $command->argument('--status=' . $status);
        }
        if ($updatedAt !== null) {
            $command->argument('--updatedAt=' . $updatedAt);
        }

        $stdout = '';
        $stderr = '';
        $code = Console::execute($command, '', $stdout, $stderr);
        $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");
    }

    private function timeTravelCaption(
        string $projectId,
        string $captionId,
        ?string $status = null,
        ?string $updatedAt = null
    ): void {
        $command = (new Command('docker'))
            ->argument('exec')
            ->argument('appwrite')
            ->argument('task-time-travel')
            ->argument('--projectId=' . $projectId)
            ->argument('--resourceType=videos_caption')
            ->argument('--resourceId=' . $captionId);

        if ($status !== null) {
            $command->argument('--status=' . $status);
        }
        if ($updatedAt !== null) {
            $command->argument('--updatedAt=' . $updatedAt);
        }

        $stdout = '';
        $stderr = '';
        $code = Console::execute($command, '', $stdout, $stderr);
        $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");
    }

    // -------------------------------------------------------------- protection

    // The whole loop for a protected video: it is encrypted when encoded, its
    // manifests name the systems the project can license, a device gets a licence
    // only from the routes and only for the key of that video, and the media
    // really is locked to that key.
    //
    // Licence services are mocks on the instance itself. Clear Key needs none.
    // Axinom is pointed at the Mock module through the address the PHP API has
    // in the stack's network, which the checked client may reach.

    /** Where the Mock module answers inside the stack's network (docker-compose.override.yml). */
    private const string AXINOM_MOCK = 'http://172.16.238.250/v1/mock/tests/videos/axinom';

    private const string WIDEVINE = 'urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed';
    private const string PLAYREADY = 'urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95';
    private const string CLEARKEY = 'urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e';

    private function clearProviders(): void
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->headers());
        $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']) ?: '');

        foreach ($list['body']['providers'] as $provider) {
            $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $provider['$id'], $this->headers());
        }
    }

    /**
     * Clear Key hands the key over in the clear, so the tests learn from it
     * which key a video was encrypted with.
     */
    private function connectClearKey(): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $this->headers(), [
            'providerId' => Id::unique(),
            'name' => 'Clear Key',
        ]);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']) ?: '');

        return $response['body']['$id'];
    }

    /**
     * The mock tenant's licence service for one DRM system.
     */
    private function axinomEndpoint(string $system): string
    {
        return self::AXINOM_MOCK . '/' . $system . '/AcquireLicense';
    }

    /**
     * Connects the mock Axinom tenant for the systems named: Axinom licenses
     * those it is given a licence service for.
     *
     * @param list<string> $systems
     */
    private function connectAxinom(array $systems): string
    {
        $params = [
            'providerId' => Id::unique(),
            'name' => 'Axinom',
            'communicationKeyId' => AxinomLicenseMock::COMMUNICATION_KEY_ID,
            'communicationKey' => AxinomLicenseMock::COMMUNICATION_KEY,
            'duration' => 3600,
        ];

        foreach ($systems as $system) {
            $params[$system . 'Endpoint'] = $this->axinomEndpoint($system);
        }

        if (\in_array('fairplay', $systems, true)) {
            $params['fairplayCertificate'] = self::fairPlayCertificate();
        }

        $response = $this->client->call(Client::METHOD_POST, '/project/videos/providers/axinom', $this->headers(), $params);
        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']) ?: '');

        return $response['body']['$id'];
    }

    /** A FairPlay application certificate, DER in base64: self-signed for tests, its private key never used. */
    private static function fairPlayCertificate(): string
    {
        return \trim((string) \file_get_contents(__DIR__ . '/../../../resources/drm/certificate.txt'));
    }

    private function protectedVideo(): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
        ]);

        $this->assertSame(201, $response['headers']['status-code'], \json_encode($response['body']) ?: '');
        $this->assertSame('drm', $response['body']['protection']);

        $videoId = $response['body']['$id'];
        $this->assertGreaterThan(0, (int) $this->waitForVideoProbed($videoId)['duration']);

        return $videoId;
    }

    /**
     * @return array<string, mixed>
     */
    private function rendition(string $videoId, string $output): array
    {
        return $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->headers(), [
            'profileId' => $this->profile('360p')['$id'],
            'output' => $output,
        ]);
    }

    private function readyRendition(string $videoId, string $output): string
    {
        $created = $this->rendition($videoId, $output);
        $this->assertSame(202, $created['headers']['status-code'], \json_encode($created['body']) ?: '');

        $body = $this->waitForRenditionTerminalState($videoId, $created['body']['$id']);
        $this->assertSame('ready', $body['status'], 'The rendition did not become ready: ' . ($body['error'] ?? ''));

        return $created['body']['$id'];
    }

    private function mpd(string $videoId, string $output): \DOMDocument
    {
        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/' . $output . '/master.mpd', $this->headers(), decode: false);
        $this->assertSame(200, $response['headers']['status-code'], (string) $response['body']);

        $document = new \DOMDocument();
        $this->assertTrue($document->loadXML((string) $response['body']));

        return $document;
    }

    /**
     * Every ContentProtection element of the first adaptation set, keyed by scheme ID.
     *
     * @return array<string, \DOMElement>
     */
    private function protection(\DOMDocument $mpd): array
    {
        $set = $mpd->getElementsByTagName('AdaptationSet')->item(0);
        $this->assertInstanceOf(\DOMElement::class, $set);

        $elements = [];

        foreach ($set->getElementsByTagName('ContentProtection') as $element) {
            $elements[$element->getAttribute('schemeIdUri')] = $element;
        }

        return $elements;
    }

    private function kid(\DOMDocument $mpd): string
    {
        $generic = $this->protection($mpd)['urn:mpeg:dash:mp4protection:2011'] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $generic);

        return \str_replace('-', '', $generic->getAttributeNS('urn:mpeg:cenc:2013', 'default_KID'));
    }

    /** A key ID as the UUID DASH and FairPlay write it. */
    private function uuid(string $kid): string
    {
        return \substr($kid, 0, 8) . '-' . \substr($kid, 8, 4) . '-' . \substr($kid, 12, 4) . '-' . \substr($kid, 16, 4) . '-' . \substr($kid, 20);
    }

    /**
     * The video's init segment and first media segment, as the manifest addresses them.
     *
     * @return array{0: string, 1: string}
     */
    private function firstSegments(\DOMDocument $mpd): array
    {
        foreach ($mpd->getElementsByTagName('AdaptationSet') as $set) {
            if ($set->getAttribute('contentType') !== 'video') {
                continue;
            }

            $representation = $set->getElementsByTagName('Representation')->item(0);
            $this->assertInstanceOf(\DOMElement::class, $representation);

            $base = \trim((string) $representation->getElementsByTagName('BaseURL')->item(0)?->textContent);
            $init = (string) $representation->getElementsByTagName('Initialization')->item(0)?->getAttribute('sourceURL');
            $media = (string) $representation->getElementsByTagName('SegmentURL')->item(0)?->getAttribute('media');

            return [$this->download($base . $init), $this->download($base . $media)];
        }

        $this->fail('The manifest has no video');
    }

    /**
     * The IV a cbcs init segment decrypts every sample with: the constant IV of
     * its `tenc` box, as 32 hex characters. FairPlay delivers it with the key.
     */
    private function constantIv(string $init): string
    {
        $tenc = \strpos($init, 'tenc');
        $this->assertNotFalse($tenc, 'The init segment has no tenc box');

        // After the box type: version and flags (4 bytes), reserved (1), pattern
        // (1), protected (1), per-sample IV size (1), key ID (16), then the
        // constant IV's size and the IV.
        $box = \substr($init, $tenc + 4);
        $this->assertSame(0, \ord($box[7]), 'cbcs uses one constant IV, not one per sample');

        return \str_pad(\bin2hex(\substr($box, 25, \ord($box[24]))), 32, '0');
    }

    /**
     * @param array<string, string>|null $headers Who asks. The project's key, when not said.
     */
    private function download(string $url, ?array $headers = null): string
    {
        $path = \str_starts_with($url, '/v1/') ? \substr($url, 3) : $url;
        $response = $this->client->call(Client::METHOD_GET, $path, $headers ?? $this->headers(), decode: false);
        $this->assertSame(200, $response['headers']['status-code'], $url);

        return (string) $response['body'];
    }

    /**
     * Every track of a manifest, whole: the init segment and all the media
     * segments of its first representation, joined as a device buffers them
     * and fetched by whoever $headers say is asking.
     *
     * @param array<string, string> $headers
     * @return array<string, string> The bytes of each track, by content type.
     */
    private function tracks(\DOMDocument $mpd, array $headers): array
    {
        $tracks = [];

        foreach ($mpd->getElementsByTagName('AdaptationSet') as $set) {
            $type = $set->getAttribute('contentType');

            if ($type !== 'video' && $type !== 'audio') {
                continue;
            }

            $representation = $set->getElementsByTagName('Representation')->item(0);
            $this->assertInstanceOf(\DOMElement::class, $representation);

            $base = \trim((string) $representation->getElementsByTagName('BaseURL')->item(0)?->textContent);
            $track = $this->download($base . $representation->getElementsByTagName('Initialization')->item(0)?->getAttribute('sourceURL'), $headers);

            foreach ($representation->getElementsByTagName('SegmentURL') as $segment) {
                $track .= $this->download($base . $segment->getAttribute('media'), $headers);
            }

            $tracks[$type] = $track;
        }

        return $tracks;
    }

    /**
     * Plays a track as a device does once it holds $key: every segment,
     * decoded. `seconds` is how much of it came out, and `errors` what ffmpeg
     * said on the way, which is nothing when the key opens the track.
     *
     * @return array{seconds: float, errors: string}
     */
    private function play(string $track, ?string $key): array
    {
        $command = ['docker', 'exec', '-i', 'appwrite-worker-videos', 'ffmpeg', '-v', 'error', '-nostats', '-progress', 'pipe:1'];

        if ($key !== null) {
            \array_push($command, '-decryption_key', $key);
        }

        \array_push($command, '-i', 'pipe:0', '-f', 'null', '-');

        // As decode() does: the track is written whole, and nothing reads what
        // ffmpeg says until it has ended.
        $progress = (string) \tempnam(\sys_get_temp_dir(), 'play');
        $errors = (string) \tempnam(\sys_get_temp_dir(), 'play');
        $process = \proc_open($command, [0 => ['pipe', 'r'], 1 => ['file', $progress, 'w'], 2 => ['file', $errors, 'w']], $pipes);
        $this->assertIsResource($process);

        try {
            @\fwrite($pipes[0], $track);
            \fclose($pipes[0]);
            \proc_close($process);

            // ffmpeg reports how far it got as `out_time_us`, in microseconds.
            $seconds = 0.0;

            foreach (\explode("\n", (string) \file_get_contents($progress)) as $line) {
                if (\str_starts_with($line, 'out_time_us=')) {
                    $seconds = \max($seconds, (int) \substr($line, 12) / 1_000_000);
                }
            }

            return ['seconds' => $seconds, 'errors' => (string) \file_get_contents($errors)];
        } finally {
            @\unlink($progress);
            @\unlink($errors);
        }
    }

    /**
     * The key a Clear Key licence hands out, as hex.
     */
    private function clearKey(string $videoId, string $output, string $kid): string
    {
        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/' . $output . '/licenses/clearkey', $this->headers(), [
            'kids' => [\rtrim(\strtr(\base64_encode((string) \hex2bin($kid)), '+/', '-_'), '=')],
            'type' => 'temporary',
        ]);

        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertCount(1, $licence['body']['keys']);

        $key = $licence['body']['keys'][0];
        $this->assertSame('oct', $key['kty']);

        return \bin2hex((string) \base64_decode(\strtr($key['k'], '-_', '+/'), true));
    }

    /**
     * A licence request as a device's DRM module writes it for $system, sent
     * as it is.
     *
     * @return array<string, mixed>
     */
    private function license(string $videoId, string $output, string $system, string $request, bool $decode = false): array
    {
        $headers = match ($system) {
            'playready' => [
                'content-type' => 'text/xml; charset=utf-8',
                'soapaction' => '"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense"',
            ],
            default => ['content-type' => 'application/octet-stream'],
        };

        return $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/' . $output . '/licenses/' . $system, \array_merge($this->headers(), $headers), $request, decode: $decode);
    }

    /**
     * What ffmpeg says decoding the joined segments: nothing at all when the
     * key opens them, and errors about the picture when it does not. The
     * worker's container has ffmpeg; the one the tests run in does not.
     */
    private function decode(string $init, string $media, ?string $key): string
    {
        $command = ['docker', 'exec', '-i', 'appwrite-worker-videos', 'ffmpeg', '-v', 'error'];

        if ($key !== null) {
            \array_push($command, '-decryption_key', $key);
        }

        \array_push($command, '-i', 'pipe:0', '-map', '0:v', '-f', 'null', '-');

        // Console::execute() writes its input once to a pipe that does not block, so a
        // segment larger than the pipe would arrive cut short. What ffmpeg says goes to a
        // file: nothing reads it while the segments are still being written.
        $errors = (string) \tempnam(\sys_get_temp_dir(), 'decode');
        $process = \proc_open($command, [0 => ['pipe', 'r'], 1 => ['file', '/dev/null', 'w'], 2 => ['file', $errors, 'w']], $pipes);
        $this->assertIsResource($process);

        try {
            // ffmpeg may stop reading at the first sample it cannot use.
            @\fwrite($pipes[0], $init . $media);
            \fclose($pipes[0]);
            \proc_close($process);

            return (string) \file_get_contents($errors);
        } finally {
            @\unlink($errors);
        }
    }

    /**
     * How many keys the project holds under a video ID. No API returns keys,
     * so this reads the project database.
     */
    private function countKeys(string $videoId): int
    {
        $count = 0;
        $read = function () use ($videoId, &$count): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(function () use ($factory, $videoId, &$count): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $count = $dbForProject->count('videosDrmKeys', [Query::equal('videoId', [$videoId])]);
            });
        };

        if (Coroutine::getCid() >= 0) {
            $read();
        } else {
            run($read);
        }

        return $count;
    }

    /**
     * The s3 lane runs it against an S3 device: the source is read from it and
     * the encrypted segments are written to it.
     */
    #[Group('s3')]
    public function testAProtectedVideoIsEncryptedSoOnlyItsKeyOpensIt(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $videoId = $this->protectedVideo();
        $renditionId = $this->readyRendition($videoId, 'cmaf');

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame('cbcs', $rendition['body']['encryption']);

        $mpd = $this->mpd($videoId, 'cmaf');
        $protection = $this->protection($mpd);
        $this->assertSame('cbcs', $protection['urn:mpeg:dash:mp4protection:2011']->getAttribute('value'));

        $clearKey = $protection[self::CLEARKEY] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $clearKey, 'the Clear Key provider is enabled, so its system is signalled');
        $laurl = \trim((string) $clearKey->getElementsByTagNameNS('https://dashif.org/CPS', 'Laurl')->item(0)?->textContent);
        $this->assertStringStartsWith('http', $laurl, 'a licence URL is absolute: players use it as written');
        $this->assertStringContainsString('/v1/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey?project=' . $this->getProject()['$id'], $laurl);

        // Nothing else is signalled: no other provider is connected.
        $this->assertArrayNotHasKey(self::WIDEVINE, $protection);
        $this->assertArrayNotHasKey(self::PLAYREADY, $protection);

        $kid = $this->kid($mpd);
        $this->assertSame(32, \strlen($kid));

        $key = $this->clearKey($videoId, 'cmaf', $kid);
        [$init, $media] = $this->firstSegments($mpd);

        $this->assertSame('', $this->decode($init, $media, $key), 'the key from the licence decodes every frame');
        $this->assertNotSame('', $this->decode($init, $media, \str_repeat('0', 32)), 'any other key decodes garbage');
        $this->assertNotSame('', $this->decode($init, $media, null), 'without a key nothing decodes');
    }

    /**
     * DASH plays with cenc, so it has a key of its own; every rendition of one
     * output shares one.
     */
    public function testEachOutputHasItsOwnKey(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');
        $dash = $this->readyRendition($videoId, 'dash');

        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $dash, $this->headers());
        $this->assertSame('cenc', $rendition['body']['encryption']);

        $dashMpd = $this->mpd($videoId, 'dash');
        $this->assertSame('cenc', $this->protection($dashMpd)['urn:mpeg:dash:mp4protection:2011']->getAttribute('value'));

        $cmafKid = $this->kid($this->mpd($videoId, 'cmaf'));
        $dashKid = $this->kid($dashMpd);
        $this->assertNotSame($cmafKid, $dashKid);

        $dashKey = $this->clearKey($videoId, 'dash', $dashKid);
        [$init, $media] = $this->firstSegments($dashMpd);
        $this->assertSame('', $this->decode($init, $media, $dashKey));
        $this->assertNotSame($dashKey, $this->clearKey($videoId, 'cmaf', $cmafKid));
        $this->assertSame(2, $this->countKeys($videoId));
    }

    /**
     * Axinom builds the licence. Its tenant is handed the device's request as
     * the device wrote it, and the video's key in a message signed with the
     * communication key the project stored: the mock tenant answers with what
     * it read from both, so a licence shows what it was sent.
     */
    public function testAxinomLicensesWidevineAndPlayReadyWithTheVideosKey(): void
    {
        $this->clearProviders();
        $this->connectClearKey();
        $this->connectAxinom(['widevine', 'playready']);

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $mpd = $this->mpd($videoId, 'cmaf');
        $protection = $this->protection($mpd);
        $kid = $this->kid($mpd);
        $key = $this->clearKey($videoId, 'cmaf', $kid);

        $widevine = $protection[self::WIDEVINE] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $widevine);
        $this->assertNotSame('', \trim((string) $widevine->getElementsByTagNameNS('urn:mpeg:cenc:2013', 'pssh')->item(0)?->textContent));
        $this->assertStringContainsString(
            '/v1/videos/' . $videoId . '/outputs/cmaf/licenses/widevine?project=' . $this->getProject()['$id'],
            (string) $widevine->getElementsByTagNameNS('https://dashif.org/CPS', 'Laurl')->item(0)?->textContent
        );

        $playready = $protection[self::PLAYREADY] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $playready);
        $this->assertNotSame('', \trim((string) $playready->getElementsByTagNameNS('urn:microsoft:playready', 'pro')->item(0)?->textContent));

        // Widevine: the tenant reads the video's key from the signed message, and the request it was sent.
        $licence = $this->license($videoId, 'cmaf', 'widevine', "\x08\x01challenge");
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertSame('application/octet-stream', $licence['headers']['content-type']);
        $this->assertSame('widevine ' . $kid . ' ' . $key . ' ' . \bin2hex("\x08\x01challenge") . ' 3600', $licence['body']);

        // A browser first asks whether it may send SOAPAction from another origin.
        $preflight = $this->client->call(Client::METHOD_OPTIONS, '/videos/' . $videoId . '/outputs/cmaf/licenses/playready', [
            'origin' => 'http://localhost',
            'access-control-request-method' => 'POST',
            'access-control-request-headers' => 'content-type,soapaction',
        ]);
        $this->assertSame(204, $preflight['headers']['status-code']);
        $this->assertContains('SOAPAction', \array_map('trim', \explode(',', $preflight['headers']['access-control-allow-headers'])));

        // PlayReady: the SOAP request goes up as it is, and the answer comes back as XML.
        $soap = $this->license($videoId, 'cmaf', 'playready', '<challenge/>');
        $this->assertSame(200, $soap['headers']['status-code'], (string) $soap['body']);
        $this->assertStringStartsWith('text/xml', $soap['headers']['content-type']);
        $this->assertSame('no-store', $soap['headers']['cache-control']);
        $this->assertSame('playready ' . $kid . ' ' . $key . ' ' . \bin2hex('<challenge/>') . ' 3600', $soap['body']);

        // The tenant was given no FairPlay service, so nothing names FairPlay and nobody licenses it.
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers(), decode: false);
        $this->assertSame(200, $master['headers']['status-code']);
        $this->assertStringContainsString('KEYFORMAT="com.microsoft.playready"', (string) $master['body']);
        $this->assertStringNotContainsString('com.apple.streamingkeydelivery', (string) $master['body']);

        $fairplay = $this->license($videoId, 'cmaf', 'fairplay', "spc\x01request", decode: true);
        $this->assertSame(409, $fairplay['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $fairplay['body']['type']);
    }

    /**
     * The whole way a protected video goes, each step taken by whoever takes
     * it in production. The project's key connects Axinom and marks a video
     * protected, the worker encrypts it, and a viewer's player is given the
     * manifest and nothing else: it asks the licence URL the manifest names,
     * as the manifest writes it, and plays every segment with the key the
     * licence carries. Whoever may not read the video is shown neither, and
     * the segments play nothing by themselves.
     */
    public function testAVideoMarkedProtectedPlaysForTheViewerWhoIsLicensed(): void
    {
        $this->clearProviders();
        $this->connectAxinom(['widevine']);

        $projectId = $this->getProject()['$id'];
        $viewer = $this->getUser();

        // The project's part: a video one user may watch, marked protected before it is encoded.
        $video = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [Permission::read(Role::user($viewer['$id']))],
        ]);
        $this->assertSame(201, $video['headers']['status-code'], \json_encode($video['body']) ?: '');
        $this->assertSame('none', $video['body']['protection']);

        $videoId = $video['body']['$id'];
        // A video's duration is in milliseconds.
        $duration = $this->waitForVideoProbed($videoId)['duration'] / 1000;
        $this->assertGreaterThan(0.0, $duration);

        $marked = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'drm']);
        $this->assertSame(200, $marked['headers']['status-code'], \json_encode($marked['body']) ?: '');
        $this->assertSame('drm', $marked['body']['protection']);

        $renditionId = $this->readyRendition($videoId, 'cmaf');
        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame('cbcs', $rendition['body']['encryption']);

        // The viewer's part. A player in a browser sends the page's origin and
        // the session cookie; the project is named in each URL it is given.
        $browser = [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $projectId . '=' . $viewer['session'],
        ];
        $manifest = '/videos/' . $videoId . '/outputs/cmaf/master.mpd?project=' . $projectId;

        $response = $this->client->call(Client::METHOD_GET, $manifest, $browser, decode: false);
        $this->assertSame(200, $response['headers']['status-code'], (string) $response['body']);

        $mpd = new \DOMDocument();
        $this->assertTrue($mpd->loadXML((string) $response['body']));

        $widevine = $this->protection($mpd)[self::WIDEVINE] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $widevine, 'Axinom licenses Widevine, so the manifest signals it');
        $this->assertArrayNotHasKey(self::PLAYREADY, $this->protection($mpd), 'nobody licenses PlayReady here');

        // The licence URL is used as the manifest writes it, on the endpoint the viewer reached.
        $laurl = \trim((string) $widevine->getElementsByTagNameNS('https://dashif.org/CPS', 'Laurl')->item(0)?->textContent);
        $endpoint = $this->client->getEndpoint();
        $this->assertStringStartsWith($endpoint . '/videos/' . $videoId . '/outputs/cmaf/licenses/widevine?', $laurl);
        $licenses = \substr($laurl, \strlen($endpoint));

        // What the device's DRM module wrote is opaque to everyone but the licence service.
        $challenge = "\x08\x01" . \random_bytes(64);
        $licence = $this->client->call(Client::METHOD_POST, $licenses, \array_merge($browser, ['content-type' => 'application/octet-stream']), $challenge, decode: false);
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('no-store', $licence['headers']['cache-control']);

        // The mock tenant answers with what it was handed: the device's request,
        // and the key it read from the message signed for it.
        $answer = \explode(' ', (string) $licence['body']);
        $this->assertCount(5, $answer, (string) $licence['body']);
        [$system, $kid, $key, $asked, $seconds] = $answer;
        $this->assertSame(['widevine', $this->kid($mpd), \bin2hex($challenge), '3600'], [$system, $kid, $asked, $seconds]);

        // Playing it: every segment of every track, fetched as the viewer.
        $tracks = $this->tracks($mpd, $browser);
        $this->assertArrayHasKey('video', $tracks);

        foreach ($tracks as $type => $track) {
            $played = $this->play($track, $key);
            $this->assertSame('', $played['errors'], 'the licensed key decodes the whole ' . $type . ' track');
            $this->assertEqualsWithDelta($duration, $played['seconds'], 1.0, 'the ' . $type . ' track plays to its end');

            $this->assertNotSame('', $this->play($track, null)['errors'], 'without the licence the ' . $type . ' track decodes to nothing');
            $this->assertNotSame('', $this->play($track, \str_repeat('0', 32))['errors'], 'another key does not open the ' . $type . ' track');
        }

        // Anyone else on the same site: no manifest, and no licence from the URL the viewer used.
        $guest = ['origin' => 'http://localhost'];

        $hidden = $this->client->call(Client::METHOD_GET, $manifest, $guest);
        $this->assertSame(404, $hidden['headers']['status-code']);

        $refused = $this->client->call(Client::METHOD_POST, $licenses, \array_merge($guest, ['content-type' => 'application/octet-stream']), $challenge);
        $this->assertSame(404, $refused['headers']['status-code']);
        $this->assertSame('video_not_found', $refused['body']['type']);
    }

    public function testATenantThatRefusesIsAFailure(): void
    {
        $this->clearProviders();
        $this->connectClearKey();
        $axinom = $this->connectAxinom(['widevine']);

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        // Licensed while the message is signed with the key the tenant knows.
        $licence = $this->license($videoId, 'cmaf', 'widevine', "\x08\x01challenge");
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);

        // Test for FAILURE

        // A request with nothing in it never reaches the tenant.
        $empty = $this->license($videoId, 'cmaf', 'widevine', '', decode: true);
        $this->assertSame(400, $empty['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $empty['body']['type']);

        // A request for a key the video does not have.
        $wrongKey = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(400, $wrongKey['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $wrongKey['body']['type']);

        // The project stores another communication key: the tenant cannot verify
        // the message, refuses, and so does Appwrite.
        $other = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/axinom/' . $axinom, $this->headers(), [
            'communicationKey' => \base64_encode(\str_repeat('x', 32)),
        ]);
        $this->assertSame(200, $other['headers']['status-code'], \json_encode($other['body']) ?: '');

        $refused = $this->license($videoId, 'cmaf', 'widevine', "\x08\x01challenge", decode: true);
        $this->assertSame(424, $refused['headers']['status-code']);
        $this->assertSame('video_license_failed', $refused['body']['type']);
        // What the tenant said is for the project's logs, not for a viewer.
        $this->assertStringNotContainsString('communication key', (string) $refused['body']['message']);
    }

    /**
     * Apple runs no licence service, so the tenant builds the licence from the
     * device's request, the video's key and the IV the media was packaged with.
     */
    public function testFairPlayIsLicensedWithTheKeyAndTheIvOfTheMedia(): void
    {
        $this->clearProviders();
        $this->connectClearKey();
        $this->connectAxinom(['fairplay']);

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $mpd = $this->mpd($videoId, 'cmaf');
        $kid = $this->kid($mpd);
        $key = $this->clearKey($videoId, 'cmaf', $kid);
        [$init] = $this->firstSegments($mpd);

        // An Apple device fetches the certificate first, and encrypts its request to it.
        $certificate = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/licenses/fairplay/certificate', $this->headers(), decode: false);
        $this->assertSame(200, $certificate['headers']['status-code'], (string) $certificate['body']);
        $this->assertSame(\base64_decode(self::fairPlayCertificate(), true), $certificate['body']);

        $licence = $this->license($videoId, 'cmaf', 'fairplay', "spc\x01request");
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('application/octet-stream', $licence['headers']['content-type']);
        $this->assertSame('no-store', $licence['headers']['cache-control']);
        $this->assertSame('fairplay ' . $kid . ' ' . $key . ' ' . $this->constantIv($init) . ' ' . \bin2hex("spc\x01request") . ' 3600', $licence['body']);

        // The HLS playlists name the FairPlay key by an skd:// URI holding its key ID as a UUID.
        $master = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers(), decode: false);
        $this->assertSame(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXT-X-VERSION:7', (string) $master['body']);
        $this->assertStringContainsString('#EXT-X-SESSION-KEY:METHOD=SAMPLE-AES,URI="skd://' . $this->uuid($kid) . '",', (string) $master['body']);
        $this->assertStringContainsString('KEYFORMAT="com.apple.streamingkeydelivery"', (string) $master['body']);

        // And each stream names it where its segments begin.
        $streams = \array_values(\array_filter(\explode("\n", (string) $master['body']), fn (string $line) => $line !== '' && !\str_starts_with($line, '#')));
        $this->assertNotEmpty($streams, 'The master playlist names no stream');
        $stream = $this->client->call(Client::METHOD_GET, $this->manifestRequestPath(\trim($streams[0])), $this->headers(), decode: false);
        $this->assertSame(200, $stream['headers']['status-code'], (string) $stream['body']);
        $this->assertStringContainsString('#EXT-X-KEY:METHOD=SAMPLE-AES,URI="skd://' . $this->uuid($kid) . '",', (string) $stream['body']);

        // Test for FAILURE

        // FairPlay plays cbcs only, so it never licenses the DASH output.
        $dash = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/dash/licenses/fairplay/certificate', $this->headers());
        $this->assertSame(409, $dash['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $dash['body']['type']);

        // And a DASH rendition would be encrypted for systems nobody licenses here but Clear Key:
        // without it the encode is refused before any media is made.
        $this->clearProviders();
        $this->connectAxinom(['fairplay']);

        $unlicensable = $this->rendition($videoId, 'dash');
        $this->assertSame(409, $unlicensable['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $unlicensable['body']['type']);

        $renditions = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());
        $this->assertSame(['cmaf'], \array_column($renditions['body']['renditions'], 'output'));
    }

    public function testRenditionsOfAProtectedVideoNeedALicensableOutput(): void
    {
        $this->clearProviders();
        $this->connectClearKey();
        $videoId = $this->protectedVideo();

        $hls = $this->rendition($videoId, 'hls');
        $this->assertSame(400, $hls['headers']['status-code']);
        $this->assertSame('video_protection_output_unsupported', $hls['body']['type']);

        $this->clearProviders();

        $unlicensable = $this->rendition($videoId, 'cmaf');
        $this->assertSame(409, $unlicensable['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $unlicensable['body']['type']);

        // Neither refusal left a rendition waiting for the worker.
        $renditions = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->headers());
        $this->assertSame(200, $renditions['headers']['status-code']);
        $this->assertSame(0, $renditions['body']['total']);
    }

    public function testAManifestNoProviderCanLicenseIsRefused(): void
    {
        $this->clearProviders();
        $clearKey = $this->connectClearKey();
        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $served = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->headers(), decode: false);
        $this->assertSame(200, $served['headers']['status-code']);

        $disabled = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/clearkey/' . $clearKey, $this->headers(), ['enabled' => false]);
        $this->assertSame(200, $disabled['headers']['status-code']);

        foreach (['master.mpd', 'master.m3u8'] as $manifest) {
            $refused = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/' . $manifest, $this->headers());
            $this->assertSame(409, $refused['headers']['status-code'], $manifest);
            $this->assertSame('video_protection_unavailable', $refused['body']['type'], $manifest);
        }
    }

    public function testProtectionChangesOnlyWithoutRenditions(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $videoId = $this->protectedVideo();
        $renditionId = $this->readyRendition($videoId, 'cmaf');
        $this->assertSame(1, $this->countKeys($videoId));

        $locked = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'none']);
        $this->assertSame(409, $locked['headers']['status-code']);
        $this->assertSame('video_protection_in_use', $locked['body']['type']);

        $video = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertSame('drm', $video['body']['protection']);

        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($videoId) {
            $clear = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'none']);
            $this->assertSame(200, $clear['headers']['status-code'], \json_encode($clear['body']) ?: '');
            $this->assertSame('none', $clear['body']['protection']);
        }, 60000, 1000);

        // A video in the clear holds no key.
        $this->assertSame(0, $this->countKeys($videoId));

        // And its renditions are clear again.
        $renditionId = $this->readyRendition($videoId, 'cmaf');
        $rendition = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, $this->headers());
        $this->assertSame('', $rendition['body']['encryption']);
        $this->assertCount(0, $this->protection($this->mpd($videoId, 'cmaf')));
    }

    /**
     * A clear rendition is packaged in the clear, so a video that has one, even
     * one still waiting for the worker, cannot become protected.
     */
    public function testAVideoWithAClearRenditionCannotBeProtected(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']) ?: '');
        $this->assertSame('none', $created['body']['protection']);

        $videoId = $created['body']['$id'];
        $this->assertGreaterThan(0, (int) $this->waitForVideoProbed($videoId)['duration']);

        $protect = fn () => $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), ['protection' => 'drm']);

        // Test for FAILURE

        // Refused while the rendition is still pending, before any segment exists.
        $rendition = $this->rendition($videoId, 'cmaf');
        $this->assertSame(202, $rendition['headers']['status-code'], \json_encode($rendition['body']) ?: '');
        $this->assertSame('', $rendition['body']['encryption']);

        $refused = $protect();
        $this->assertSame(409, $refused['headers']['status-code']);
        $this->assertSame('video_protection_in_use', $refused['body']['type']);

        // And once it is ready.
        $ready = $this->waitForRenditionTerminalState($videoId, $rendition['body']['$id']);
        $this->assertSame('ready', $ready['status'], 'The clear rendition did not become ready: ' . ($ready['error'] ?? ''));

        $refused = $protect();
        $this->assertSame(409, $refused['headers']['status-code']);
        $this->assertSame('video_protection_in_use', $refused['body']['type']);

        $video = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->headers());
        $this->assertSame('none', $video['body']['protection']);

        // Test for SUCCESS

        // With its clear rendition gone, the video can be protected.
        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId . '/renditions/' . $rendition['body']['$id'], $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($protect) {
            $protected = $protect();
            $this->assertSame(200, $protected['headers']['status-code'], \json_encode($protected['body']) ?: '');
            $this->assertSame('drm', $protected['body']['protection']);
        }, 60000, 1000);

        // From here on it is encoded encrypted.
        $encrypted = $this->readyRendition($videoId, 'cmaf');
        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $encrypted, $this->headers());
        $this->assertSame('cbcs', $stored['body']['encryption']);
    }

    /**
     * Every provider licenses the key Appwrite made, and the packager signals
     * every system, so a system the project starts licensing after a video was
     * encoded licenses it at once: same files, same key, nothing encoded again.
     */
    public function testASystemLicensedAfterTheEncodeLicensesTheVideo(): void
    {
        $this->clearProviders();
        $axinom = $this->connectAxinom(['widevine']);

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $master = fn () => $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.m3u8', $this->headers(), decode: false);

        // Widevine, licensed before the encode, is handed the key the video was encrypted with.
        $widevine = $this->license($videoId, 'cmaf', 'widevine', "\x08\x01challenge");
        $this->assertSame(200, $widevine['headers']['status-code'], (string) $widevine['body']);
        [, $kid, $key] = \explode(' ', (string) $widevine['body']);

        // Test for FAILURE

        // Before the tenant has a PlayReady service, no manifest names it and no licence is given for it.
        $this->assertArrayNotHasKey(self::PLAYREADY, $this->protection($this->mpd($videoId, 'cmaf')));
        $this->assertStringNotContainsString('com.microsoft.playready', (string) $master()['body']);

        $refused = $this->license($videoId, 'cmaf', 'playready', '<challenge/>', decode: true);
        $this->assertSame(409, $refused['headers']['status-code']);
        $this->assertSame('video_protection_unavailable', $refused['body']['type']);

        // Test for SUCCESS

        // Naming a new licence service takes the secret again.
        $updated = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/axinom/' . $axinom, $this->headers(), [
            'playreadyEndpoint' => $this->axinomEndpoint('playready'),
            'communicationKey' => AxinomLicenseMock::COMMUNICATION_KEY,
        ]);
        $this->assertSame(200, $updated['headers']['status-code'], \json_encode($updated['body']) ?: '');

        // Named from the next manifest on, with the signalling the packager already wrote.
        $mpd = $this->mpd($videoId, 'cmaf');
        $element = $this->protection($mpd)[self::PLAYREADY] ?? null;
        $this->assertInstanceOf(\DOMElement::class, $element);
        $this->assertNotSame('', \trim((string) $element->getElementsByTagNameNS('urn:microsoft:playready', 'pro')->item(0)?->textContent));
        $this->assertSame($kid, $this->kid($mpd));
        $this->assertStringContainsString('KEYFORMAT="com.microsoft.playready"', (string) $master()['body']);

        // Its licence service is handed the same key Widevine's was, and the video still has only that one.
        $licence = $this->license($videoId, 'cmaf', 'playready', '<challenge/>');
        $this->assertSame(200, $licence['headers']['status-code'], (string) $licence['body']);
        $this->assertSame('playready ' . $kid . ' ' . $key . ' ' . \bin2hex('<challenge/>') . ' 3600', $licence['body']);
        $this->assertSame(1, $this->countKeys($videoId));
    }

    /**
     * Deleting a video destroys its keys: a video made again under the same
     * ID is encrypted under a key of its own.
     */
    public function testAVideoMadeAgainUnderTheSameIdGetsANewKey(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');
        $first = $this->kid($this->mpd($videoId, 'cmaf'));
        $this->assertSame(1, $this->countKeys($videoId));

        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        // The old video's keys and files go asynchronously, its files from a folder named by its ID.
        $this->waitUntilPathGone($this->videoStoragePath($videoId), 120);
        $this->assertEventually(function () use ($videoId) {
            $this->assertSame(0, $this->countKeys($videoId), 'the deleted video still has keys');
        }, 60000, 500);

        $this->assertEventually(function () use ($videoId) {
            $again = $this->client->call(Client::METHOD_POST, '/videos', $this->headers(), [
                'videoId' => $videoId,
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getVideoFile()['$id'],
                'protection' => 'drm',
            ]);
            $this->assertSame(201, $again['headers']['status-code'], \json_encode($again['body']) ?: '');
        }, 60000, 1000);

        $this->waitForVideoProbed($videoId);
        $this->readyRendition($videoId, 'cmaf');

        $this->assertNotSame($first, $this->kid($this->mpd($videoId, 'cmaf')));
    }

    public function testALicenceForAClearVideoIsNotFound(): void
    {
        $this->clearProviders();
        $this->connectClearKey();

        $videoId = $this->createReadyVideo()['$id'];

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(404, $licence['headers']['status-code']);
        $this->assertSame('video_key_not_found', $licence['body']['type']);

        $hls = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/hls/licenses/clearkey', $this->headers(), [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
        $this->assertSame(400, $hls['headers']['status-code']);
        $this->assertSame('video_protection_output_unsupported', $hls['body']['type']);
    }

    /**
     * Licences are rate limited per caller and video.
     */
    #[Group('abuseEnabled')]
    public function testLicencesAreRateLimited(): void
    {
        $this->clearProviders();
        $this->connectClearKey();
        $videoId = $this->protectedVideo();
        $this->readyRendition($videoId, 'cmaf');

        $headers = [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        $permission = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->headers(), [
            'permissions' => ['read("any")'],
        ]);
        $this->assertSame(200, $permission['headers']['status-code']);

        $ask = fn (array $headers) => $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $headers, [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ])['headers']['status-code'];

        // Sixty a minute are answered, each for what it asked, and the next is not. A minute
        // that turns over while counting starts the count again, so this asks for two
        // minutes' worth at most.
        $statuses = [];

        do {
            $statuses[] = $ask($headers);
        } while (\end($statuses) !== 429 && \count($statuses) < 122);

        $this->assertSame(400, $statuses[0]);
        $this->assertSame(429, \end($statuses));

        // The project's own key is not counted with its viewers.
        $this->assertSame(400, $ask($this->headers()));
    }
}
