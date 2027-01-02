<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Videos;

use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Tests\E2E\Scopes\VideoCustom;
use Tests\E2E\Services\Realtime\RealtimeBase;
use Tests\E2E\Support\Videos\VideosPermissionsScope;
use Tests\E2E\Traits\Impersonation;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;
use WebSocket\ConnectionException;
use WebSocket\TimeoutException;

/**
 * Client-side access control for the Videos API.
 *
 * Server-side behaviour lives in VideosCustomServerTest; this suite only covers
 * what changes when the caller is a session (or nobody at all).
 */
final class VideosCustomClientTest extends Scope
{
    // Only the websocket helpers are wanted here; the trait's generic
    // connection tests belong to the Realtime suite, so demote them below
    // public and PHPUnit will not run them in this class.
    use RealtimeBase {
        testConnection as protected;
        testConnectionSuccessMissingChannels as protected;
        testConnectionFailureUnknownProject as protected;
        testConnectionRegionCheck as protected;
    }
    use Impersonation;
    use SideClient;
    use VideoCustom;
    use VideosPermissionsScope;

    /** Videos one caller may create in an hour. */
    private const int VIDEO_LIMIT = 10;

    private function websocketHeaders(): array
    {
        $user = $this->getUser();

        return [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . ($user['session'] ?? ''),
        ];
    }

    private function sessionHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    private function serverHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
    }

    private function anonymousHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    /**
     * A video with no permissions, sourced from a bucket that grants nothing.
     */
    private function createRestrictedVideo(): string
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $this->serverHeaders(), [
            'bucketId' => 'unique()',
            'name' => 'Private videos bucket',
            'fileSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        // An API key bypasses the bucket ACL, so the video is created fine.
        // The session used by this suite cannot write there, hence the override.
        $file = $this->uploadVideoTo($bucket['body']['$id'], [], [
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucket['body']['$id'],
            'fileId' => $file['$id'],
            'permissions' => [],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);

        return $created['body']['$id'];
    }

    /**
     * A video granting read("any"), with its thumbnail timeline generated.
     */
    private function createPublicVideo(): string
    {
        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertContains((string) Permission::read(Role::any()), $created['body']['$permissions']);
        $videoId = $created['body']['$id'];

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);

        return $videoId;
    }

    /**
     * Uploaded caption, polled until the worker marks it ready.
     *
     * Created with the API key: a video that only grants read("any") cannot
     * be updated by the suite session.
     */
    private function createReadyCaption(string $videoId): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->serverHeaders(), [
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

    private function timeTravelRendition(string $projectId, string $renditionId, string $status): void
    {
        $command = (new Command('docker'))
            ->argument('exec')
            ->argument('appwrite')
            ->argument('task-time-travel')
            ->argument('--projectId=' . $projectId)
            ->argument('--resourceType=videos_rendition')
            ->argument('--resourceId=' . $renditionId)
            ->argument('--status=' . $status);

        $stdout = '';
        $stderr = '';
        $code = Console::execute($command, '', $stdout, $stderr);
        $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");
    }

    /**
     * The token sitting between two fixed markers in a playlist or timeline.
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
     * DASH master, both CMAF masters, caption manifests, and the first HLS
     * caption segment. Guests with videos.read can fetch these when the video
     * ACL grants them read.
     *
     * @return list<string>
     */
    private function dashCmafCaptionPlayPaths(string $videoId, string $captionId): array
    {
        $paths = [
            '/videos/' . $videoId . '/outputs/dash/master.mpd',
            '/videos/' . $videoId . '/outputs/cmaf/master.m3u8',
            '/videos/' . $videoId . '/outputs/cmaf/master.mpd',
        ];

        foreach (['hls', 'dash', 'cmaf'] as $output) {
            $paths[] = '/videos/' . $videoId . '/outputs/' . $output . '/captions/' . $captionId . '/manifest';
        }

        $paths[] = $this->hlsCaptionSegmentPath($videoId, $captionId);

        return $paths;
    }

    /**
     * First segment path published by the HLS caption playlist.
     */
    private function hlsCaptionSegmentPath(string $videoId, string $captionId): string
    {
        $manifest = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/manifest',
            $this->serverHeaders()
        );
        $this->assertEquals(200, $manifest['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $manifest['body'],
            '/segments/',
            '?',
            'HLS caption playlist did not reference a segment'
        );

        return '/videos/' . $videoId . '/outputs/hls/captions/' . $captionId . '/segments/' . $segmentId;
    }

    /**
     * Marker that distinguishes a real playlist, MPD, or WebVTT body.
     */
    private function playbackNeedle(string $path): string
    {
        if (\str_ends_with($path, '.mpd')) {
            return '<MPD';
        }

        if (\str_ends_with($path, '.m3u8')) {
            return '#EXTM3U';
        }

        if (\str_contains($path, '/outputs/hls/captions/') && \str_ends_with($path, '/manifest')) {
            return '#EXTM3U';
        }

        return 'WEBVTT';
    }

    /**
     * Guests hold `videos.read`. Catalog routes succeed; unknown ids 404 on
     * the video ACL check rather than failing at the scope guard.
     */
    public function testGuestReadUnknownVideoNotFound(): void
    {
        foreach (['/videos', '/videos/codecs'] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(200, $response['headers']['status-code'], $path);
        }

        foreach ([
            '/videos/someVideoId',
            '/videos/someVideoId/captions',
            '/videos/someVideoId/renditions',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }
    }

    public function testGuestPlayUnknownVideoNotFound(): void
    {
        foreach ([
            '/videos/doesnotexist/timeline',
            '/videos/doesnotexist/outputs/hls/master.m3u8',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());

            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }
    }

    public function testGuestsCannotWriteVideos(): void
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->anonymousHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->anonymousHeaders(), [
            'profileId' => Id::unique(),
            'name' => 'guest',
            'videoBitRate' => 1000000,
            'audioBitRate' => 64000,
            'width' => 640,
            'height' => 360,
        ]);
        $this->assertEquals(401, $response['headers']['status-code']);
    }

    /**
     * Manage get authorizes on the video document's `$permissions`.
     */
    public function testSessionCanReadVideo(): string
    {
        $userId = $this->getUser()['$id'];
        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [
                Permission::read(Role::user($userId)),
                Permission::update(Role::user($userId)),
                Permission::delete(Role::user($userId)),
            ],
        ]);

        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::user($userId)), $created['body']['$permissions']);

        $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($videoId, $response['body']['$id']);
        $this->assertContains((string) Permission::read(Role::user($userId)), $response['body']['$permissions']);

        return $videoId;
    }

    /**
     * Session list is filtered by video-document read ACL; API keys see the full catalog.
     */
    public function testSessionListsOnlyReadableVideos(): void
    {
        $userId = $this->getUser()['$id'];

        $readable = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'session-readable-' . Id::unique(),
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(201, $readable['headers']['status-code']);
        $readableId = $readable['body']['$id'];

        $private = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'session-private-' . Id::unique(),
            'permissions' => [],
        ]);
        $this->assertEquals(201, $private['headers']['status-code']);
        $privateId = $private['body']['$id'];

        $sessionList = $this->client->call(Client::METHOD_GET, '/videos', $this->sessionHeaders());
        $this->assertEquals(200, $sessionList['headers']['status-code']);
        $sessionIds = \array_column($sessionList['body']['videos'], '$id');
        $this->assertContains($readableId, $sessionIds);
        $this->assertNotContains($privateId, $sessionIds);

        $serverList = $this->client->call(Client::METHOD_GET, '/videos', $this->serverHeaders());
        $this->assertEquals(200, $serverList['headers']['status-code']);
        $serverIds = \array_column($serverList['body']['videos'], '$id');
        $this->assertContains($readableId, $serverIds);
        $this->assertContains($privateId, $serverIds);
    }

    /**
     * Empty video permissions hide manage and play routes from the session.
     * The source bucket ACL no longer gates playback.
     */
    public function testSessionCannotReadVideoInRestrictedBucket(): void
    {
        $videoId = $this->createRestrictedVideo();

        foreach ([
            '/videos/' . $videoId,
            '/videos/' . $videoId . '/captions',
            '/videos/' . $videoId . '/renditions',
            '/videos/' . $videoId . '/timeline',
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->sessionHeaders());
            $this->assertEquals(404, $response['headers']['status-code'], $path . ' leaked access');
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }
    }

    public function testGuestCannotPlayPrivateVideo(): void
    {
        $videoId = $this->createRestrictedVideo();

        foreach ([
            '/videos/' . $videoId . '/timeline',
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }
    }

    /**
     * Session read on the video unlocks play even when the source bucket
     * grants the caller nothing. Timeline is used because the HLS master
     * requires a ready rendition.
     */
    public function testSessionCanPlayVideoFromPrivateBucket(): void
    {
        $userId = $this->getUser()['$id'];

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $this->serverHeaders(), [
            'bucketId' => 'unique()',
            'name' => 'Private source for playable video',
            'fileSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        $file = $this->uploadVideoTo($bucket['body']['$id'], [], [
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucket['body']['$id'],
            'fileId' => $file['$id'],
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::user($userId)), $created['body']['$permissions']);

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $timeline['body']);
    }

    /**
     * Profiles are project configuration, managed under the project API.
     * A session holding `videos.write` does not receive `project.videos.profiles.*`.
     */
    public function testSessionCannotManageProfiles(): void
    {
        $payload = [
            'profileId' => Id::unique(),
            'name' => 'from-session',
            'videoBitRate' => 1000000,
            'audioBitRate' => 64000,
            'width' => 640,
            'height' => 360,
        ];

        $create = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->sessionHeaders(), $payload);
        $this->assertEquals(401, $create['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $create['body']['type']);

        $created = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', $this->serverHeaders(), $payload);
        $this->assertEquals(201, $created['headers']['status-code']);
        $profileId = $created['body']['$id'];

        $update = $this->client->call(Client::METHOD_PATCH, '/project/videos/profiles/' . $profileId, $this->sessionHeaders(), $payload);
        $this->assertEquals(401, $update['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $update['body']['type']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->sessionHeaders());
        $this->assertEquals(401, $delete['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $delete['body']['type']);

        $cleanup = $this->client->call(Client::METHOD_DELETE, '/project/videos/profiles/' . $profileId, $this->serverHeaders());
        $this->assertEquals(204, $cleanup['headers']['status-code']);
    }

    public function testSessionCannotReadProfiles(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->sessionHeaders());

        $this->assertEquals(401, $response['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $response['body']['type']);
    }

    public function testSessionCanReadCodecs(): void
    {
        // Guests hold videos.read, so codecs is open to them as well.
        foreach ([$this->anonymousHeaders(), $this->sessionHeaders()] as $headers) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/codecs', $headers);

            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals(1, $response['body']['total']);
            $this->assertCount(1, $response['body']['codecs']);
            $this->assertEquals('h264', $response['body']['codecs'][0]['$id']);
            $this->assertEqualsCanonicalizing(['hls', 'dash', 'cmaf'], $response['body']['codecs'][0]['outputs']);
        }
    }

    /**
     * Realtime events inherit the video document's read roles. A video that
     * grants read("any") must deliver timeline, rendition and caption events
     * to a session subscribed to the `videos` channel.
     */
    public function testRealtimeEventsDeliveredForReadableVideo(): void
    {
        $client = $this->getWebsocket(['videos'], $this->websocketHeaders());
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? '');

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];

        $timeline = $this->receiveUntilEvent(
            $client,
            fn (array $message) => ($message['type'] ?? '') === 'event'
                && \in_array(
                    'videos.' . $videoId . '.timelines.update',
                    $message['data']['events'] ?? [],
                    true
                )
        );
        $this->assertSame($videoId, $timeline['data']['payload']['$id'] ?? '');

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->serverHeaders(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $event = $this->receiveUntilEvent(
            $client,
            fn (array $message) => ($message['type'] ?? '') === 'event'
                && ($message['data']['payload']['$id'] ?? '') === $renditionId
        );
        $this->assertContains(
            'videos.' . $videoId . '.renditions.' . $renditionId . '.update',
            $event['data']['events'] ?? []
        );

        $caption = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->serverHeaders(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $caption['headers']['status-code']);
        $captionId = $caption['body']['$id'];

        $captionEvent = $this->receiveUntilEvent(
            $client,
            fn (array $message) => ($message['type'] ?? '') === 'event'
                && ($message['data']['payload']['$id'] ?? '') === $captionId
                && \in_array(
                    $message['data']['payload']['status'] ?? '',
                    ['started', 'ready'],
                    true
                )
        );
        $this->assertContains(
            'videos.' . $videoId . '.captions.' . $captionId . '.update',
            $captionEvent['data']['events'] ?? []
        );

        $client->close();
    }

    /**
     * A video with an empty ACL on a public source bucket must not leak
     * processing events: realtime roles are stamped from the video document
     * only, so a plain session sees no frames for it.
     */
    public function testRealtimeEventsWithheldForPrivateVideo(): void
    {
        $client = $this->getWebsocket(['videos'], $this->websocketHeaders());
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? '');

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->serverHeaders(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $caption = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/captions', $this->serverHeaders(), [
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getCaptionFile()['$id'],
            'name' => 'English',
            'language' => 'eng',
        ]);
        $this->assertEquals(201, $caption['headers']['status-code']);
        $captionId = $caption['body']['$id'];

        // Once REST reports jobs finished, every worker event has been published;
        // drain the socket briefly and assert none reference this video.
        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $body['status']);

        $captionDeadline = \time() + 120;
        $captionBody = [];
        while (\time() < $captionDeadline) {
            $response = $this->client->call(
                Client::METHOD_GET,
                '/videos/' . $videoId . '/captions',
                $this->serverHeaders()
            );
            foreach ($response['body']['captions'] ?? [] as $row) {
                if (($row['$id'] ?? '') === $captionId) {
                    $captionBody = $row;
                    break;
                }
            }
            if (!\in_array($captionBody['status'] ?? '', ['pending', 'started', ''], true)) {
                break;
            }
            \usleep(500000);
        }
        $this->assertContains($captionBody['status'] ?? '', ['ready', 'error']);

        $deadline = \time() + 6;
        try {
            while (\time() < $deadline) {
                $frame = \json_decode($client->receive(), true);
                if (!\is_array($frame)) {
                    continue;
                }

                $this->assertNotEquals(
                    $videoId,
                    $frame['data']['payload']['$id'] ?? '',
                    'Private video leaked a realtime event to a session without read access'
                );
                $this->assertNotEquals(
                    $renditionId,
                    $frame['data']['payload']['$id'] ?? '',
                    'Private rendition leaked a realtime event to a session without read access'
                );
                $this->assertNotEquals(
                    $captionId,
                    $frame['data']['payload']['$id'] ?? '',
                    'Private caption leaked a realtime event to a session without read access'
                );
                $this->assertNotContains('videos.' . $videoId, $frame['data']['channels'] ?? []);
                foreach ($frame['data']['events'] ?? [] as $eventName) {
                    $this->assertStringNotContainsString(
                        'videos.' . $videoId . '.timelines.update',
                        (string) $eventName
                    );
                    $this->assertStringNotContainsString(
                        'videos.' . $videoId . '.captions.' . $captionId,
                        (string) $eventName
                    );
                }
            }
        } catch (TimeoutException | ConnectionException) {
            // Silence: nothing further queued for this subscriber.
        }

        $client->close();
    }

    /**
     * The encode job is queued with the video as it was when the rendition
     * was created. Once the video is made private, its rendition events must
     * stop reaching sessions that could only read it before.
     */
    public function testRealtimeEventsWithheldAfterVideoMadePrivate(): void
    {
        $client = $this->getWebsocket(['videos'], $this->websocketHeaders());
        $connected = \json_decode($client->receive(), true);
        $this->assertEquals('connected', $connected['type'] ?? '');

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->serverHeaders(), [
            'profileId' => $profileId,
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $private = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->serverHeaders(), [
            'permissions' => [],
        ]);
        $this->assertEquals(200, $private['headers']['status-code']);

        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $body['status']);

        // Events published before the change may have arrived; the ones
        // published after it, such as the final `ready`, must not.
        $deadline = \time() + 6;
        try {
            while (\time() < $deadline) {
                $frame = \json_decode($client->receive(), true);
                if (!\is_array($frame) || ($frame['data']['payload']['$id'] ?? '') !== $renditionId) {
                    continue;
                }

                $this->assertNotEquals(
                    'ready',
                    $frame['data']['payload']['status'] ?? '',
                    'Rendition event reached a session after the video was made private'
                );
            }
        } catch (TimeoutException | ConnectionException) {
            // Silence: nothing further queued for this subscriber.
        }

        $client->close();
    }

    /**
     * Guests hold videos.read; a video that grants read("any") is streamable.
     * Guests still lack videos.write, so manage mutations stay closed.
     */
    public function testGuestCanPlayPublicVideo(): void
    {
        $videoId = $this->createPublicVideo();
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $master = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXTM3U', (string) $master['body']);

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $renditionId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $variant['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );

        $segment = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/segments/' . $segmentId,
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertNotEmpty($segment['body']);
        // World-readable segments may sit at Fastly; private videos stay
        // browser-private so a shared cache cannot keep serving after revoke.
        $projectId = $this->getProject()['$id'];
        $this->assertSame(
            'public, max-age=31536000, immutable',
            $segment['headers']['cache-control'] ?? null
        );
        $this->assertSame('Origin', $segment['headers']['vary'] ?? null);
        $this->assertSame(
            'video-' . \strtolower($projectId) . '-' . \strtolower($videoId),
            $segment['headers']['surrogate-key'] ?? null
        );
        $this->assertStringContainsString('updatedAt=', (string) $variant['body']);

        $beforeUpdatedAt = null;
        if (\preg_match('/updatedAt=([^&\s]+)/', (string) $variant['body'], $match) === 1) {
            $beforeUpdatedAt = \urldecode($match[1]);
        }
        $this->assertNotNull($beforeUpdatedAt, 'Variant playlist did not carry updatedAt');

        $renamed = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->serverHeaders(), [
            'name' => 'guest-play-renamed-' . Id::unique(),
        ]);
        $this->assertEquals(200, $renamed['headers']['status-code']);
        $this->assertNotSame($beforeUpdatedAt, $renamed['body']['$updatedAt'] ?? null);

        $variantAfter = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $variantAfter['headers']['status-code']);
        $this->assertStringContainsString(
            'updatedAt=' . \rawurlencode((string) $renamed['body']['$updatedAt']),
            (string) $variantAfter['body']
        );
        $this->assertStringNotContainsString(
            'updatedAt=' . \rawurlencode($beforeUpdatedAt),
            (string) $variantAfter['body']
        );

        $guestTimeline = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->anonymousHeaders());
        $this->assertEquals(200, $guestTimeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $guestTimeline['body']);

        $this->assertStringNotContainsString('sprites/', (string) $guestTimeline['body']);
        $this->assertMatchesRegularExpression(
            '/thumbnails\/[a-zA-Z0-9]+\?project=' . \preg_quote($projectId, '/') . '#xywh=/',
            (string) $guestTimeline['body']
        );
        $thumbnailId = $this->playlistToken(
            (string) $guestTimeline['body'],
            'thumbnails/',
            '?project=',
            'Timeline did not reference a thumbnail'
        );
        // No X-Appwrite-Project: mirrors a player resolving the VTT cue URL.
        $thumbnail = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/thumbnails/' . $thumbnailId . '?project=' . $projectId,
            [
                'content-type' => 'application/json',
            ]
        );
        $this->assertEquals(200, $thumbnail['headers']['status-code']);
        $this->assertNotEmpty($thumbnail['body']);
    }

    /**
     * A session creates a member-owned video. Guests cannot play it until an
     * API key publishes read("any") — sessions cannot assign Role::any()
     * themselves. After that, a guest with videos.read can stream it.
     */
    public function testGuestCanPlayMemberCreatedVideo(): void
    {
        $userId = $this->getUser()['$id'];

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'member-public-' . Id::unique(),
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::user($userId)), $created['body']['$permissions']);
        $this->assertNotContains((string) Permission::read(Role::any()), $created['body']['$permissions']);

        $denied = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/timeline',
            $this->anonymousHeaders()
        );
        $this->assertEquals(404, $denied['headers']['status-code']);

        $published = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->serverHeaders(), [
            'name' => $created['body']['name'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::user($userId)),
                Permission::delete(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(200, $published['headers']['status-code']);
        $this->assertContains((string) Permission::read(Role::any()), $published['body']['$permissions']);

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profile = null;
        foreach ($profiles['body']['profiles'] as $candidate) {
            if (($candidate['name'] ?? '') === '360p') {
                $profile = $candidate;
                break;
            }
        }
        $this->assertNotNull($profile, '360p profile missing');

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->serverHeaders(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $body['status'], 'Member-created guest-play rendition did not finish');

        $master = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXTM3U', (string) $master['body']);

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $renditionId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variant = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $variant['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );

        $segment = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/segments/' . $segmentId,
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertNotEmpty($segment['body']);

        $guestTimeline = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/timeline',
            $this->anonymousHeaders()
        );
        $this->assertEquals(200, $guestTimeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $guestTimeline['body']);

        $owner = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(200, $owner['headers']['status-code']);
        $this->assertEquals($videoId, $owner['body']['$id']);
    }

    /**
     * Guests hold videos.read; a video that grants read("any") is readable,
     * including ready renditions nested on the video document.
     */
    public function testGuestCanReadPublicVideo(): void
    {
        $videoId = $this->createPublicVideo();
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $get = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->anonymousHeaders());
        $this->assertEquals(200, $get['headers']['status-code']);
        $this->assertEquals($videoId, $get['body']['$id']);
        $this->assertContains($renditionId, \array_column($get['body']['renditions'] ?? [], '$id'));
        $this->assertSame('ready', $get['body']['renditions'][0]['status'] ?? null);

        foreach ([
            '/videos/' . $videoId . '/captions',
            '/videos/' . $videoId . '/renditions',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(200, $response['headers']['status-code'], $path);
        }

        $list = $this->client->call(Client::METHOD_GET, '/videos', $this->anonymousHeaders(), [
            'queries' => [Query::equal('$id', [$videoId])->toString()],
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertContains($videoId, \array_column($list['body']['videos'], '$id'));
        $listed = $list['body']['videos'][0] ?? [];
        $this->assertContains($renditionId, \array_column($listed['renditions'] ?? [], '$id'));
    }

    /**
     * Guests hold videos.read but see only what the video ACL grants.
     */
    public function testGuestCannotReadRestrictedVideo(): void
    {
        $videoId = $this->createRestrictedVideo();

        foreach ([
            '/videos/' . $videoId,
            '/videos/' . $videoId . '/captions',
            '/videos/' . $videoId . '/renditions',
            '/videos/' . $videoId . '/timeline',
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(404, $response['headers']['status-code'], $path);
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }

        $list = $this->client->call(Client::METHOD_GET, '/videos', $this->anonymousHeaders(), [
            'queries' => [Query::equal('$id', [$videoId])->toString()],
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertNotContains($videoId, \array_column($list['body']['videos'], '$id'));
        $this->assertSame(0, $list['body']['total']);
    }

    /**
     * Guest list is filtered by video-document read ACL.
     */
    public function testGuestListShowsOnlyReadableVideos(): void
    {
        $publicId = $this->createPublicVideo();
        $restrictedId = $this->createRestrictedVideo();

        $list = $this->client->call(Client::METHOD_GET, '/videos', $this->anonymousHeaders(), [
            'queries' => [Query::equal('$id', [$publicId, $restrictedId])->toString()],
        ]);
        $this->assertEquals(200, $list['headers']['status-code']);
        $ids = \array_column($list['body']['videos'], '$id');
        $this->assertContains($publicId, $ids);
        $this->assertNotContains($restrictedId, $ids);
        $this->assertSame(1, $list['body']['total']);
    }

    /**
     * Guest can play but cannot create renditions or otherwise manage the video.
     */
    public function testGuestCannotManagePlayableVideo(): void
    {
        $videoId = $this->createPublicVideo();

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $rendition = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/renditions',
            $this->anonymousHeaders(),
            [
                'profileId' => $profileId,
                'output' => 'hls',
            ]
        );
        $this->assertEquals(401, $rendition['headers']['status-code']);
        $this->assertEquals('general_unauthorized_scope', $rendition['body']['type']);

        $caption = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/captions',
            $this->anonymousHeaders(),
            [
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getCaptionFile()['$id'],
                'name' => 'Guest',
                'language' => 'eng',
            ]
        );
        $this->assertEquals(401, $caption['headers']['status-code']);

        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->anonymousHeaders(), [
            'name' => 'hijacked',
        ]);
        $this->assertEquals(401, $update['headers']['status-code']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->anonymousHeaders());
        $this->assertEquals(401, $delete['headers']['status-code']);

        $timeline = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->anonymousHeaders());
        $this->assertEquals(200, $timeline['headers']['status-code']);
    }

    public function testSessionCanStillPlayPublicVideo(): void
    {
        $videoId = $this->createPublicVideo();
        $renditionId = $this->createReadyRendition($videoId, 'hls');

        $timeline = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->sessionHeaders());
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $timeline['body']);

        $master = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/outputs/hls/master.m3u8',
            $this->sessionHeaders()
        );
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXTM3U', (string) $master['body']);
        $this->assertStringContainsString($renditionId, (string) $master['body']);
    }

    /**
     * A guest-playable video grants read("any"). Sessions with videos.read can
     * get, list, and play, but cannot update or delete the video or mutate
     * renditions and captions without update permission on the document.
     */
    public function testSessionCannotManagePlayableVideoWithoutDocumentAcl(): void
    {
        $videoId = $this->createPublicVideo();
        $renditionId = $this->createRendition($videoId, 'hls');

        $get = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(200, $get['headers']['status-code']);

        $list = $this->client->call(Client::METHOD_GET, '/videos', $this->sessionHeaders());
        $this->assertEquals(200, $list['headers']['status-code']);
        $this->assertContains($videoId, \array_column($list['body']['videos'], '$id'));

        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->sessionHeaders(), [
            'name' => 'nope',
        ]);
        $this->assertEquals(401, $update['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $update['body']['type']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(401, $delete['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $delete['body']['type']);

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $createRendition = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/renditions',
            $this->sessionHeaders(),
            [
                'profileId' => $profileId,
                'output' => 'hls',
            ]
        );
        $this->assertEquals(401, $createRendition['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $createRendition['body']['type']);

        $deleteRendition = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/renditions/' . $renditionId,
            $this->sessionHeaders()
        );
        $this->assertEquals(401, $deleteRendition['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $deleteRendition['body']['type']);

        $createCaption = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/captions',
            $this->sessionHeaders(),
            [
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getCaptionFile()['$id'],
                'name' => 'Hijack',
                'language' => 'eng',
            ]
        );
        $this->assertEquals(401, $createCaption['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $createCaption['body']['type']);

        $updateCaption = $this->client->call(
            Client::METHOD_PATCH,
            '/videos/' . $videoId . '/captions/doesnotexist',
            $this->sessionHeaders(),
            [
                'name' => 'Hijack',
            ]
        );
        $this->assertEquals(401, $updateCaption['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $updateCaption['body']['type']);

        $deleteCaption = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/doesnotexist',
            $this->sessionHeaders()
        );
        $this->assertEquals(401, $deleteCaption['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $deleteCaption['body']['type']);

        $stillThere = $this->client->call(
            Client::METHOD_GET,
            '/videos/' . $videoId . '/renditions/' . $renditionId,
            $this->serverHeaders()
        );
        $this->assertEquals(200, $stillThere['headers']['status-code']);
        $this->assertEquals($renditionId, $stillThere['body']['$id']);

        $timeline = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->sessionHeaders());
        $this->assertEquals(200, $timeline['headers']['status-code']);
    }

    /**
     * Document ACL is checked before the in-progress gate. A session that can
     * read the video but not delete it must get 401 while a rendition is live.
     * The API-key delete on the same row must still be 409, so a revert of that
     * order cannot hide behind either check on its own.
     */
    public function testSessionDeleteRejectedWhileRenditionInProgress(): void
    {
        $videoId = $this->createPublicVideo();
        $renditionId = $this->createRendition($videoId, 'hls');

        // Wait for the encode to finish, so no worker step moves the row again,
        // then seed `ended`: inside the in-progress gate, and a status the
        // worker only leaves by its own `ready` write, which is already done.
        $this->assertEquals('ready', $this->waitForRenditionTerminalState($videoId, $renditionId)['status']);
        $this->timeTravelRendition($this->getProject()['$id'], $renditionId, 'ended');

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(401, $delete['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $delete['body']['type']);

        $conflict = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->serverHeaders());
        $this->assertEquals(409, $conflict['headers']['status-code']);
        $this->assertEquals('video_rendition_in_progress', $conflict['body']['type']);

        $stillThere = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->serverHeaders());
        $this->assertEquals(200, $stillThere['headers']['status-code']);
        $this->assertEquals($videoId, $stillThere['body']['$id']);
    }

    /**
     * An API key publishes a video with read("any"), encodes HLS, DASH and
     * CMAF plus a caption, and a guest can play the result. Restricting that
     * same video to one user then hides every play URL from the guest; the
     * API key can still read the HLS master.
     */
    public function testGuestLosesEncodedPlaybackWhenPermissionsRestricted(): void
    {
        $userId = $this->getUser()['$id'];

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'guest-then-private-' . Id::unique(),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertContains((string) Permission::read(Role::any()), $created['body']['$permissions']);
        $videoId = $created['body']['$id'];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profile = null;
        foreach ($profiles['body']['profiles'] as $candidate) {
            if (($candidate['name'] ?? '') === '360p') {
                $profile = $candidate;
                break;
            }
        }
        $this->assertNotNull($profile, '360p profile missing');

        $rendition = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $this->serverHeaders(), [
            'profileId' => $profile['$id'],
            'output' => 'hls',
        ]);
        $this->assertEquals(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $body['status'], 'Public rendition did not finish');

        $masterPath = '/videos/' . $videoId . '/outputs/hls/master.m3u8';
        $master = $this->client->call(Client::METHOD_GET, $masterPath, $this->anonymousHeaders());
        $this->assertEquals(200, $master['headers']['status-code']);
        $this->assertStringContainsString('#EXTM3U', (string) $master['body']);

        $streamId = $this->playlistToken(
            (string) $master['body'],
            'renditions/' . $renditionId . '/streams/',
            '/playlist.m3u8',
            'HLS master playlist did not reference a stream playlist'
        );

        $variantPath = '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/streams/' . $streamId . '/playlist.m3u8';
        $variant = $this->client->call(Client::METHOD_GET, $variantPath, $this->anonymousHeaders());
        $this->assertEquals(200, $variant['headers']['status-code']);

        $segmentId = $this->playlistToken(
            (string) $variant['body'],
            '/segments/',
            '?',
            'HLS variant playlist did not reference a segment'
        );

        $segmentPath = '/videos/' . $videoId . '/outputs/hls/renditions/' . $renditionId . '/segments/' . $segmentId;
        $segment = $this->client->call(Client::METHOD_GET, $segmentPath, $this->anonymousHeaders());
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertNotEmpty($segment['body']);

        $timelinePath = '/videos/' . $videoId . '/timeline';
        $timeline = $this->client->call(Client::METHOD_GET, $timelinePath, $this->anonymousHeaders());
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $timeline['body']);

        $this->createReadyRendition($videoId, 'dash');
        $this->createReadyRendition($videoId, 'cmaf');
        $captionId = $this->createReadyCaption($videoId);
        $encodedPaths = $this->dashCmafCaptionPlayPaths($videoId, $captionId);

        foreach ($encodedPaths as $path) {
            $playable = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(200, $playable['headers']['status-code'], $path);
            $this->assertStringContainsString($this->playbackNeedle($path), (string) $playable['body'], $path);
        }

        $restricted = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->serverHeaders(), [
            'name' => $created['body']['name'],
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(200, $restricted['headers']['status-code']);
        $this->assertNotContains((string) Permission::read(Role::any()), $restricted['body']['$permissions']);
        $this->assertContains((string) Permission::read(Role::user($userId)), $restricted['body']['$permissions']);

        foreach ([
            $masterPath,
            $variantPath,
            $segmentPath,
            $timelinePath,
            ...$encodedPaths,
        ] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $this->assertEquals(404, $response['headers']['status-code'], $path . ' stayed available to guests');
            $this->assertEquals('video_not_found', $response['body']['type'], $path);
        }

        $stillThere = $this->client->call(Client::METHOD_GET, $masterPath, $this->serverHeaders());
        $this->assertEquals(200, $stillThere['headers']['status-code']);
        $this->assertStringContainsString($renditionId, (string) $stillThere['body']);
    }

    public function testSessionCreateUpdateDeleteWithPermissions(): void
    {
        $userId = $this->getUser()['$id'];

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'owned-' . Id::unique(),
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::user($userId)), $created['body']['$permissions']);
        $this->assertContains((string) Permission::update(Role::user($userId)), $created['body']['$permissions']);
        $this->assertContains((string) Permission::delete(Role::user($userId)), $created['body']['$permissions']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->sessionHeaders(), [
            'name' => 'renamed-owned',
            'permissions' => [
                Permission::read(Role::user($userId)),
                Permission::update(Role::user($userId)),
                Permission::delete(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('renamed-owned', $updated['body']['name']);

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $this->serverHeaders());
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = $profiles['body']['profiles'][0]['$id'] ?? '';
        $this->assertNotEmpty($profileId);

        $sessionRendition = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/renditions',
            $this->sessionHeaders(),
            [
                'profileId' => $profileId,
                'output' => 'hls',
            ]
        );
        $this->assertSame(401, $sessionRendition['headers']['status-code']);
        $this->assertSame('user_unauthorized', $sessionRendition['body']['type']);

        $renditions = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions', $this->serverHeaders());
        $this->assertSame(200, $renditions['headers']['status-code']);
        $this->assertSame(0, $renditions['body']['total']);

        $rendition = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/renditions',
            $this->serverHeaders(),
            [
                'profileId' => $profileId,
                'output' => 'hls',
            ]
        );
        $this->assertSame(202, $rendition['headers']['status-code']);
        $renditionId = $rendition['body']['$id'];

        $deleteRendition = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/renditions/' . $renditionId,
            $this->sessionHeaders()
        );
        $this->assertEquals(204, $deleteRendition['headers']['status-code']);

        $caption = $this->client->call(
            Client::METHOD_POST,
            '/videos/' . $videoId . '/captions',
            $this->sessionHeaders(),
            [
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getCaptionFile()['$id'],
                'name' => 'Owned',
                'language' => 'eng',
            ]
        );
        $this->assertEquals(201, $caption['headers']['status-code']);
        $captionId = $caption['body']['$id'];

        $updateCaption = $this->client->call(
            Client::METHOD_PATCH,
            '/videos/' . $videoId . '/captions/' . $captionId,
            $this->sessionHeaders(),
            [
                'name' => 'Owned Renamed',
            ]
        );
        $this->assertEquals(200, $updateCaption['headers']['status-code']);
        $this->assertEquals('Owned Renamed', $updateCaption['body']['name']);

        // A caption the worker is packaging at this instant answers 409, so let it settle first.
        $this->waitForCaptionTerminalState($videoId, $captionId);

        $deleteCaption = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $captionId,
            $this->sessionHeaders()
        );
        $this->assertEquals(204, $deleteCaption['headers']['status-code']);

        $deniedRole = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->sessionHeaders(), [
            'name' => 'bad-role',
            'permissions' => [
                Permission::read(Role::user('someoneelse')),
            ],
        ]);
        $this->assertEquals(401, $deniedRole['headers']['status-code']);

        $readOnly = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'read-only-' . Id::unique(),
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(201, $readOnly['headers']['status-code']);
        $readOnlyId = $readOnly['body']['$id'];

        $cannotUpdate = $this->client->call(Client::METHOD_PATCH, '/videos/' . $readOnlyId, $this->sessionHeaders(), [
            'name' => 'should-fail',
        ]);
        $this->assertContains($cannotUpdate['headers']['status-code'], [401, 404]);

        $cannotDelete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $readOnlyId, $this->sessionHeaders());
        $this->assertContains($cannotDelete['headers']['status-code'], [401, 404]);

        // A running timeline blocks delete; let the create-time job settle.
        $this->waitForTimelineTerminalState($videoId);
        $deleted = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(204, $deleted['headers']['status-code']);
    }

    public function testImpersonatedCreateBelongsToTheImpersonatedUser(): void
    {
        ['headers' => $headers, 'userId' => $userId] = $this->impersonate();

        $created = $this->client->call(Client::METHOD_POST, '/videos', $headers, [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertEquals([
            Permission::read(Role::user($userId)),
            Permission::update(Role::user($userId)),
            Permission::delete(Role::user($userId)),
        ], $created['body']['$permissions']);
    }

    /**
     * A second session has no role on the suite user's video. Missing document
     * read is video_not_found for get, update, and delete. The owner can still
     * read it afterwards.
     */
    public function testOtherUserCannotManageVideo(): void
    {
        $ownerId = $this->getUser()['$id'];
        $otherId = Id::unique();
        $other = $this->createUser($otherId, $otherId . '@localhost.test');
        $this->assertEquals($otherId, $other['$id']);
        $this->assertNotEmpty($other['session']);

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'owner-only-' . Id::unique(),
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::user($ownerId)), $created['body']['$permissions']);

        $headers = $this->getUserHeaders($otherId);

        $get = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $headers);
        $this->assertEquals(404, $get['headers']['status-code']);
        $this->assertEquals('video_not_found', $get['body']['type']);

        $update = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $headers, [
            'name' => 'taken-over',
        ]);
        $this->assertEquals(404, $update['headers']['status-code']);
        $this->assertEquals('video_not_found', $update['body']['type']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/videos/' . $videoId, $headers);
        $this->assertEquals(404, $delete['headers']['status-code']);
        $this->assertEquals('video_not_found', $delete['body']['type']);

        $owner = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(200, $owner['headers']['status-code']);
        $this->assertEquals($videoId, $owner['body']['$id']);
    }

    /**
     * read(team:T) lets a confirmed member load the video. API-key memberships
     * are confirmed immediately. The suite session is not on the team.
     */
    public function testTeamRoleGrantsRead(): void
    {
        $teamId = Id::unique();
        $team = $this->createTeam($teamId, 'Readers');
        $this->assertEquals($teamId, $team['$id']);

        $memberId = Id::unique();
        $member = $this->createUser($memberId, $memberId . '@localhost.test');
        $this->assertEquals($memberId, $member['$id']);
        $this->assertNotEmpty($member['session']);

        $membership = $this->addToTeam($memberId, $teamId);
        $this->assertEquals($memberId, $membership['user']);
        $this->assertNotEmpty($membership['membership']);

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'team-readable-' . Id::unique(),
            'permissions' => [
                Permission::read(Role::team($teamId)),
            ],
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertContains((string) Permission::read(Role::team($teamId)), $created['body']['$permissions']);

        $memberGet = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->getUserHeaders($memberId));
        $this->assertEquals(200, $memberGet['headers']['status-code']);
        $this->assertEquals($videoId, $memberGet['body']['$id']);

        $outsider = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(404, $outsider['headers']['status-code']);
        $this->assertEquals('video_not_found', $outsider['body']['type']);
    }

    /**
     * Creating a video checks the source bucket before the file. A private
     * bucket rejects the session even when that file id was never uploaded.
     * With file security and an empty bucket ACL, an unreadable file is
     * storage_file_not_found until the file itself grants the session read.
     */
    public function testCreateVideoFromUnreadableBucket(): void
    {
        $private = $this->client->call(Client::METHOD_POST, '/storage/buckets', $this->serverHeaders(), [
            'bucketId' => 'unique()',
            'name' => 'Private videos bucket for create',
            'fileSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertEquals(201, $private['headers']['status-code']);

        $denied = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $private['body']['$id'],
            'fileId' => Id::unique(),
        ]);
        $this->assertEquals(401, $denied['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $denied['body']['type']);

        $secured = $this->client->call(Client::METHOD_POST, '/storage/buckets', $this->serverHeaders(), [
            'bucketId' => 'unique()',
            'name' => 'File-security videos bucket',
            'fileSecurity' => true,
            'permissions' => [],
        ]);
        $this->assertEquals(201, $secured['headers']['status-code']);
        $bucketId = $secured['body']['$id'];

        $file = $this->uploadVideoTo($bucketId, [], [
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $missing = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $file['$id'],
        ]);
        $this->assertEquals(404, $missing['headers']['status-code']);
        $this->assertEquals('storage_file_not_found', $missing['body']['type']);

        $userId = $this->getUser()['$id'];
        $granted = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $file['$id'], $this->serverHeaders(), [
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(200, $granted['headers']['status-code']);
        $this->assertContains((string) Permission::read(Role::user($userId)), $granted['body']['$permissions']);

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $file['$id'],
            'name' => 'from-granted-file-' . Id::unique(),
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $this->assertNotEmpty($created['body']['$id']);
        $this->assertEquals($file['$id'], $created['body']['fileId']);
        $this->assertContains((string) Permission::read(Role::user($userId)), $created['body']['$permissions']);
    }

    /**
     * A session may only grant roles it holds. Another user's role is rejected
     * on create and on update. Role::any() is held by every request, so it is
     * not foreign — same rule as storage file abuse permissions.
     */
    public function testCreateRejectsForeignRole(): void
    {
        $ownerId = $this->getUser()['$id'];
        $otherId = Id::unique();
        $other = $this->createUser($otherId, $otherId . '@localhost.test');
        $this->assertEquals($otherId, $other['$id']);

        $foreign = Permission::read(Role::user($otherId));

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'foreign-create-' . Id::unique(),
            'permissions' => [
                $foreign,
            ],
        ]);
        $this->assertEquals(401, $created['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $created['body']['type']);

        $owned = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'foreign-update-' . Id::unique(),
        ]);
        $this->assertEquals(201, $owned['headers']['status-code']);
        $videoId = $owned['body']['$id'];

        $updated = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->sessionHeaders(), [
            'name' => 'foreign-update-rejected',
            'permissions' => [
                $foreign,
            ],
        ]);
        $this->assertEquals(401, $updated['headers']['status-code']);
        $this->assertEquals('user_unauthorized', $updated['body']['type']);

        $still = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->sessionHeaders());
        $this->assertEquals(200, $still['headers']['status-code']);
        $this->assertContains((string) Permission::read(Role::user($ownerId)), $still['body']['$permissions']);
        $this->assertNotContains((string) Permission::read(Role::user($otherId)), $still['body']['$permissions']);
    }

    /**
     * Omitting permissions on update keeps the current ACL. An empty array
     * would clear read("any") and hide the guest timeline.
     */
    public function testUpdateKeepsPermissions(): void
    {
        $userId = $this->getUser()['$id'];
        $permissions = [
            (string) Permission::read(Role::any()),
            (string) Permission::update(Role::user($userId)),
        ];

        $created = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'name' => 'keeps-permissions-' . Id::unique(),
            'permissions' => $permissions,
        ]);
        $this->assertEquals(201, $created['headers']['status-code']);
        $videoId = $created['body']['$id'];
        $this->assertEqualsCanonicalizing($permissions, $created['body']['$permissions']);

        $timeline = $this->waitForTimeline($videoId);
        $this->assertEquals(200, $timeline['headers']['status-code']);

        $guest = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->anonymousHeaders());
        $this->assertEquals(200, $guest['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $guest['body']);

        $updated = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->sessionHeaders(), [
            'name' => 'renamed-keeps-permissions',
        ]);
        $this->assertEquals(200, $updated['headers']['status-code']);
        $this->assertEquals('renamed-keeps-permissions', $updated['body']['name']);
        $this->assertEqualsCanonicalizing($created['body']['$permissions'], $updated['body']['$permissions']);

        $guestAfter = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->anonymousHeaders());
        $this->assertEquals(200, $guestAfter['headers']['status-code']);
        $this->assertStringContainsString('WEBVTT', (string) $guestAfter['body']);
    }

    /**
     * Thumbnail responses are cached. After read("any") is replaced with one
     * user, the cache hook re-checks the video and the guest gets
     * video_not_found instead of a hit.
     */
    public function testThumbnailCacheRespectsPermissions(): void
    {
        $userId = $this->getUser()['$id'];
        $videoId = $this->createPublicVideo();

        $timeline = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', $this->anonymousHeaders());
        $this->assertEquals(200, $timeline['headers']['status-code']);
        $previewIds = $this->timelinePreviewIds((string) $timeline['body']);
        $this->assertNotEmpty($previewIds);
        $path = '/videos/' . $videoId . '/thumbnails/' . $previewIds[0];

        $thumbnail = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
        $this->assertEquals(200, $thumbnail['headers']['status-code']);
        $this->assertEquals('miss', $thumbnail['headers']['x-appwrite-cache']);
        $this->assertNotEmpty($thumbnail['body']);

        $cached = [];
        $this->assertEventually(function () use (&$cached, $path) {
            $cached = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
            $cachedAgain = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());

            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertSame('hit', $cachedAgain['headers']['x-appwrite-cache']);
            $this->assertSame($cached['body'], $cachedAgain['body']);
            // The format follows Accept, so a hit has to say so as well as the miss
            $this->assertEquals('Accept', $cached['headers']['vary']);
        });

        $this->assertEquals(200, $cached['headers']['status-code']);
        $this->assertNotEmpty($cached['body']);

        $video = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->serverHeaders());
        $this->assertEquals(200, $video['headers']['status-code']);

        $restricted = $this->client->call(Client::METHOD_PATCH, '/videos/' . $videoId, $this->serverHeaders(), [
            'name' => $video['body']['name'],
            'permissions' => [
                Permission::read(Role::user($userId)),
            ],
        ]);
        $this->assertEquals(200, $restricted['headers']['status-code']);
        $this->assertNotContains((string) Permission::read(Role::any()), $restricted['body']['$permissions']);
        $this->assertContains((string) Permission::read(Role::user($userId)), $restricted['body']['$permissions']);

        $denied = $this->client->call(Client::METHOD_GET, $path, $this->anonymousHeaders());
        $this->assertEquals(404, $denied['headers']['status-code']);
        $this->assertEquals('video_not_found', $denied['body']['type']);
    }

    /**
     * A video that grants read("any") is playable by the session and by a
     * guest, including DASH, both CMAF masters, and caption manifests.
     */
    public function testGuestCanPlayCaptionsAndDash(): void
    {
        $videoId = $this->createPublicVideo();
        $this->createReadyRendition($videoId, 'dash');
        $this->createReadyRendition($videoId, 'cmaf');
        $captionId = $this->createReadyCaption($videoId);
        $paths = $this->dashCmafCaptionPlayPaths($videoId, $captionId);

        foreach ([$this->sessionHeaders(), $this->anonymousHeaders()] as $headers) {
            foreach ($paths as $path) {
                $response = $this->client->call(Client::METHOD_GET, $path, $headers);
                $this->assertEquals(200, $response['headers']['status-code'], $path);
                $this->assertStringContainsString($this->playbackNeedle($path), (string) $response['body'], $path);
                if (\str_contains($path, '/captions/') && \str_contains($path, '/segments/')) {
                    $projectId = $this->getProject()['$id'];
                    $this->assertSame(
                        'public, max-age=31536000, immutable',
                        $response['headers']['cache-control'] ?? null,
                        $path
                    );
                    $this->assertSame('Origin', $response['headers']['vary'] ?? null, $path);
                    $this->assertSame(
                        'video-' . \strtolower($projectId) . '-' . \strtolower($videoId),
                        $response['headers']['surrogate-key'] ?? null,
                        $path
                    );
                }
            }
        }
    }

    /**
     * Replacing a public caption publishes a new segment URL with the new cue,
     * and the URL the player had stops being served. Deleting the caption does
     * the same for the replacement. Those are the URLs a shared cache would
     * otherwise keep for a year.
     */
    public function testPublicCaptionReplacementAndDeleteDropTheOldSegment(): void
    {
        $videoId = $this->createPublicVideo();
        $captionId = $this->createReadyCaption($videoId);
        $projectId = $this->getProject()['$id'];
        $previous = $this->hlsCaptionSegmentPath($videoId, $captionId);

        $segment = $this->client->call(Client::METHOD_GET, $previous, $this->anonymousHeaders());
        $this->assertEquals(200, $segment['headers']['status-code']);
        $this->assertStringContainsString('Good evening, have a good week.', (string) $segment['body']);
        $this->assertSame('public, max-age=31536000, immutable', $segment['headers']['cache-control'] ?? null);
        $this->assertSame(
            'video-' . \strtolower($projectId) . '-' . \strtolower($videoId),
            $segment['headers']['surrogate-key'] ?? null
        );

        $replaced = $this->client->call(
            Client::METHOD_PATCH,
            '/videos/' . $videoId . '/captions/' . $captionId,
            $this->serverHeaders(),
            [
                'bucketId' => $this->getVideoBucket()['$id'],
                'fileId' => $this->getOverrideCaptionFile()['$id'],
            ]
        );
        $this->assertEquals(200, $replaced['headers']['status-code']);

        // The old segment row is gone before this response returns, so the URL
        // cannot be refilled with the previous cue while the new file is written.
        $dropped = $this->client->call(Client::METHOD_GET, $previous, $this->anonymousHeaders());
        $this->assertEquals(404, $dropped['headers']['status-code']);

        $ready = $this->waitForCaptionTerminalState($videoId, $captionId);
        $this->assertEquals('ready', $ready['status']);

        $current = $this->hlsCaptionSegmentPath($videoId, $captionId);
        $this->assertNotSame($previous, $current);

        $fresh = $this->client->call(Client::METHOD_GET, $current, $this->anonymousHeaders());
        $this->assertEquals(200, $fresh['headers']['status-code']);
        $this->assertStringContainsString('OVERRIDE CUE', (string) $fresh['body']);
        $this->assertSame('public, max-age=31536000, immutable', $fresh['headers']['cache-control'] ?? null);
        $this->assertSame(
            'video-' . \strtolower($projectId) . '-' . \strtolower($videoId),
            $fresh['headers']['surrogate-key'] ?? null
        );

        $stale = $this->client->call(Client::METHOD_GET, $previous, $this->anonymousHeaders());
        $this->assertEquals(404, $stale['headers']['status-code']);

        $deleted = $this->client->call(
            Client::METHOD_DELETE,
            '/videos/' . $videoId . '/captions/' . $captionId,
            $this->serverHeaders()
        );
        $this->assertEquals(204, $deleted['headers']['status-code']);

        $gone = $this->client->call(Client::METHOD_GET, $current, $this->anonymousHeaders());
        $this->assertEquals(404, $gone['headers']['status-code']);
    }

    /**
     * Any signed-in user holds videos.write, so each one gets VIDEO_LIMIT creates per ENCODE_PERIOD of their own.
     * One user using up theirs leaves another user's, and the project's API keys', untouched. Uses a fresh
     * project so the spent counts do not break later creates in this suite.
     */
    #[Group('abuseEnabled')]
    public function testCreateVideoLimitIsPerUser(): void
    {
        if (System::getEnv('_APP_OPTIONS_ABUSE') === 'disabled') {
            $this->markTestSkipped('Abuse is not enabled.');
        }

        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $serverHeaders, [
            'bucketId' => 'unique()',
            'name' => 'Per-user video limit bucket',
            'fileSecurity' => false,
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $source = \realpath(__DIR__ . '/../../../resources/disk-a/short-silence.mov');
        $this->assertNotFalse($source);
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/quicktime', 'short-silence.mov'),
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $fileId = $file['body']['$id'];

        $create = fn (array $headers): array => $this->client->call(Client::METHOD_POST, '/videos', $headers, [
            'videoId' => Id::unique(),
            'bucketId' => $bucketId,
            'fileId' => $fileId,
        ]);

        $first = $this->sessionHeadersIn($projectId);
        for ($i = 0; $i < self::VIDEO_LIMIT; $i++) {
            $response = $create($first);
            $this->assertEquals(201, $response['headers']['status-code'], 'Video create ' . ($i + 1) . ' should be accepted');
            $this->assertSame(self::VIDEO_LIMIT, (int) $response['headers']['x-ratelimit-limit']);
        }

        $limited = $create($first);
        $this->assertEquals(429, $limited['headers']['status-code']);
        $this->assertEquals('general_rate_limit_exceeded', $limited['body']['type']);

        $second = $create($this->sessionHeadersIn($projectId));
        $this->assertEquals(201, $second['headers']['status-code'], 'Another user keeps their own budget');
        $this->assertSame(self::VIDEO_LIMIT - 1, (int) $second['headers']['x-ratelimit-remaining']);

        $server = $create($serverHeaders);
        $this->assertEquals(201, $server['headers']['status-code'], 'The project\'s API keys keep their own budget');
        $this->assertSame(self::VIDEO_LIMIT - 1, (int) $server['headers']['x-ratelimit-remaining']);
    }

    /**
     * Headers for a new user's session in the given project, without replacing the suite's cached user.
     *
     * @return array<string, string>
     */
    private function sessionHeadersIn(string $projectId): array
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];
        $email = \uniqid('', true) . \bin2hex(\random_bytes(4)) . '@localhost.test';

        $account = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => 'password',
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);

        return \array_merge($headers, [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);
    }

    // Licences from the viewer's side: whoever may read a protected video gets a
    // licence for it, and nobody else learns that it exists.

    /**
     * A guest on a site the project knows: a browser always names its origin.
     *
     * @return array<string, string>
     */
    private function guestHeaders(): array
    {
        return [
            'content-type' => 'application/json',
            'origin' => 'http://localhost',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    /**
     * A protected video with a ready CMAF rendition, readable by $permissions.
     *
     * @param list<string> $permissions
     */
    private function createReadyProtectedVideo(array $permissions): string
    {
        $videoId = $this->createProtectedVideo($permissions);
        $this->createReadyRendition($videoId, 'cmaf');

        return $videoId;
    }

    /**
     * A protected video, probed and without renditions, readable by $permissions.
     * Clear Key licenses it: the tests here are about who is licensed, and it
     * hands a key to whoever is.
     *
     * @param list<string> $permissions
     */
    private function createProtectedVideo(array $permissions): string
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->serverHeaders());
        $this->assertSame(200, $list['headers']['status-code'], \json_encode($list['body']) ?: '');

        if (!\in_array('clearkey', \array_column($list['body']['providers'], 'provider'), true)) {
            $created = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $this->serverHeaders(), [
                'providerId' => Id::unique(),
                'name' => 'Clear Key',
            ]);
            $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']) ?: '');
        }

        $video = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
            'permissions' => $permissions,
        ]);
        $this->assertSame(201, $video['headers']['status-code'], \json_encode($video['body']) ?: '');

        $videoId = $video['body']['$id'];
        $this->waitForVideoProbed($videoId);

        return $videoId;
    }

    /**
     * A Clear Key licence request for a key the video does not have. Whoever
     * gets past the read check is told so; whoever does not is told nothing.
     *
     * @param array<string, string> $headers
     * @return array<string, mixed>
     */
    private function license(string $videoId, array $headers): array
    {
        return $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $headers, [
            'kids' => ['AAAAAAAAAAAAAAAAAAAAAA'],
        ]);
    }

    /**
     * The key ID the CMAF manifest names, as the caller with $headers reads it.
     *
     * @param array<string, string> $headers
     */
    private function kid(string $videoId, array $headers): string
    {
        $mpd = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $headers, decode: false);
        $this->assertSame(200, $mpd['headers']['status-code'], (string) $mpd['body']);
        $this->assertStringContainsString('urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e', (string) $mpd['body']);

        $kid = '';
        $document = new \DOMDocument();
        $document->loadXML((string) $mpd['body']);
        foreach ($document->getElementsByTagName('ContentProtection') as $element) {
            if ($element->getAttribute('schemeIdUri') === 'urn:mpeg:dash:mp4protection:2011') {
                $kid = \str_replace('-', '', $element->getAttributeNS('urn:mpeg:cenc:2013', 'default_KID'));
                break;
            }
        }
        $this->assertSame(32, \strlen($kid));

        return $kid;
    }

    /**
     * A Clear Key request for one key ID: the ID goes base64url encoded.
     *
     * @return array{kids: list<string>}
     */
    private function request(string $kid): array
    {
        return ['kids' => [\rtrim(\strtr(\base64_encode((string) \hex2bin($kid)), '+/', '-_'), '=')]];
    }

    public function testAGuestReadingAPublicVideoIsLicensed(): void
    {
        $videoId = $this->createReadyProtectedVideo(['read("any")']);
        $kid = $this->kid($videoId, $this->guestHeaders());

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->guestHeaders(), $this->request($kid));
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertCount(1, $licence['body']['keys']);
        $this->assertSame($this->request($kid)['kids'][0], $licence['body']['keys'][0]['kid']);

        // The same request from a site the project does not know is refused.
        $foreign = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', \array_merge($this->guestHeaders(), [
            'origin' => 'https://unknown.example.com',
        ]), $this->request($kid));
        $this->assertSame(403, $foreign['headers']['status-code']);
        $this->assertSame('general_unknown_origin', $foreign['body']['type']);
    }

    /**
     * A reader follows the encode in realtime. Every event carries the stored
     * rendition, and none of them carries the key it was encrypted with.
     */
    public function testRealtimeNeverCarriesTheKey(): void
    {
        $user = $this->getUser();
        $websocket = $this->getWebsocket(['videos'], $this->websocketHeaders());
        $connected = \json_decode($websocket->receive(), true);
        $this->assertSame('connected', $connected['type'] ?? '');

        $videoId = $this->createProtectedVideo(['read("user:' . $user['$id'] . '")']);
        $renditionId = $this->createRendition($videoId, 'cmaf');

        $frames = [];
        $ready = $this->receiveUntilEvent($websocket, function (array $message) use ($renditionId, &$frames): bool {
            $frames[] = $message;

            return ($message['type'] ?? '') === 'event'
                && ($message['data']['payload']['$id'] ?? '') === $renditionId
                && ($message['data']['payload']['status'] ?? '') === 'ready';
        }, 300000);
        $websocket->close();
        $this->assertSame('cbcs', $ready['data']['payload']['encryption'] ?? '');

        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->sessionHeaders(), $this->request($this->kid($videoId, $this->sessionHeaders())));
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $key = (string) \base64_decode(\strtr($licence['body']['keys'][0]['k'], '-_', '+/'), true);
        $this->assertSame(16, \strlen($key));

        $sent = (string) \json_encode($frames, JSON_UNESCAPED_SLASHES);
        foreach ([\bin2hex($key), \strtoupper(\bin2hex($key)), \base64_encode($key), \rtrim(\strtr(\base64_encode($key), '+/', '-_'), '=')] as $form) {
            $this->assertStringNotContainsString($form, $sent);
        }
    }

    public function testAViewerWhoCannotReadTheVideoLearnsNothing(): void
    {
        $videoId = $this->createReadyProtectedVideo([]);

        $guest = $this->license($videoId, $this->guestHeaders());
        $this->assertSame(404, $guest['headers']['status-code']);
        $this->assertSame('video_not_found', $guest['body']['type']);

        $session = $this->license($videoId, $this->sessionHeaders());
        $this->assertSame(404, $session['headers']['status-code']);
        $this->assertSame('video_not_found', $session['body']['type']);

        // Nor the manifest that would name the key.
        $manifest = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/outputs/cmaf/master.mpd', $this->guestHeaders());
        $this->assertSame(404, $manifest['headers']['status-code']);
    }

    public function testAReaderIsLicensedAndAnotherUserIsNot(): void
    {
        $videoId = $this->createReadyProtectedVideo(['read("user:' . $this->getUser()['$id'] . '")']);

        // A request for another key still proves the gate was passed: it fails on the key, not the video.
        $reader = $this->license($videoId, $this->sessionHeaders());
        $this->assertSame(400, $reader['headers']['status-code']);
        $this->assertSame('video_license_not_valid', $reader['body']['type']);

        // And the key the manifest names is handed to the reader.
        $licence = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/outputs/cmaf/licenses/clearkey', $this->sessionHeaders(), $this->request($this->kid($videoId, $this->sessionHeaders())));
        $this->assertSame(200, $licence['headers']['status-code'], \json_encode($licence['body']) ?: '');
        $this->assertCount(1, $licence['body']['keys']);

        $guest = $this->license($videoId, $this->guestHeaders());
        $this->assertSame(404, $guest['headers']['status-code']);

        $other = $this->license($videoId, $this->sessionHeadersIn($this->getProject()['$id']));
        $this->assertSame(404, $other['headers']['status-code']);
        $this->assertSame('video_not_found', $other['body']['type']);
    }

    /**
     * Protection decides what a project's viewers must be licensed for, so only
     * the project's keys and the Console set it.
     */
    public function testASessionCannotProtectAVideo(): void
    {
        $videoId = Id::unique();
        $response = $this->client->call(Client::METHOD_POST, '/videos', $this->sessionHeaders(), [
            'videoId' => $videoId,
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'protection' => 'drm',
        ]);
        $this->assertSame(401, $response['headers']['status-code']);

        // Nothing was created for the refusal.
        $missing = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, $this->serverHeaders());
        $this->assertSame(404, $missing['headers']['status-code']);

        // A user who may update a video still cannot change its protection, either way.
        $user = $this->getUser();
        $own = $this->client->call(Client::METHOD_POST, '/videos', $this->serverHeaders(), [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => $this->getVideoFile()['$id'],
            'permissions' => [
                Permission::read(Role::user($user['$id'])),
                Permission::update(Role::user($user['$id'])),
            ],
        ]);
        $this->assertSame(201, $own['headers']['status-code'], \json_encode($own['body']) ?: '');

        $protect = $this->client->call(Client::METHOD_PATCH, '/videos/' . $own['body']['$id'], $this->sessionHeaders(), [
            'protection' => 'drm',
        ]);
        $this->assertSame(401, $protect['headers']['status-code']);

        // The same user renames it, so the refusal was about the protection.
        $rename = $this->client->call(Client::METHOD_PATCH, '/videos/' . $own['body']['$id'], $this->sessionHeaders(), [
            'name' => 'Renamed by its owner',
        ]);
        $this->assertSame(200, $rename['headers']['status-code'], \json_encode($rename['body']) ?: '');

        $stored = $this->client->call(Client::METHOD_GET, '/videos/' . $own['body']['$id'], $this->serverHeaders());
        $this->assertSame('none', $stored['body']['protection']);
        $this->assertSame('Renamed by its owner', $stored['body']['name']);
    }

    public function testAnotherProjectsKeyIsRefused(): void
    {
        $project = $this->getProject();
        $videoId = $this->createReadyProtectedVideo(['read("any")']);

        $other = $this->getProject(true);

        $response = $this->license($videoId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
    }
}
