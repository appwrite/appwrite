<?php

namespace Tests\E2E\Scopes;

use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;

/**
 * Fixtures shared by the Videos e2e suites: a bucket, a source video file and a
 * caption file.
 *
 * Each is uploaded once per test class and cached statically. The default video
 * is the 327 KB `small-video.mp4` (640x360, 5 s), which keeps every timeline and
 * encode job under a second. The 23 MB 4K `large-file.mp4` costs seconds per job,
 * so only getLargeVideoFile() chunk-uploads it, for the one test that checks
 * production-sized output.
 */
trait VideoCustom
{
    use ProjectCustom {
        createNewProject as createProject;
    }

    /**
     * Encoding ladder created after each video test project, in height order.
     *
     * @var list<array{name: string, codec: string, videoBitRate: int, audioBitRate: int, width: int, height: int}>
     */
    private const PROFILES = [
        [
            'name' => '360p',
            'codec' => 'h264',
            'videoBitRate' => 890000,
            'audioBitRate' => 64000,
            'width' => 640,
            'height' => 360,
        ],
        [
            'name' => '480p',
            'codec' => 'h264',
            'videoBitRate' => 2100000,
            'audioBitRate' => 64000,
            'width' => 854,
            'height' => 480,
        ],
        [
            'name' => '576p',
            'codec' => 'h264',
            'videoBitRate' => 2538000,
            'audioBitRate' => 128000,
            'width' => 1024,
            'height' => 576,
        ],
        [
            'name' => '720p',
            'codec' => 'h264',
            'videoBitRate' => 3551000,
            'audioBitRate' => 128000,
            'width' => 1280,
            'height' => 720,
        ],
        [
            'name' => '1080p',
            'codec' => 'h264',
            'videoBitRate' => 4800000,
            'audioBitRate' => 128000,
            'width' => 1920,
            'height' => 1080,
        ],
        [
            'name' => '2160p',
            'codec' => 'h264',
            'videoBitRate' => 16000000,
            'audioBitRate' => 128000,
            'width' => 3840,
            'height' => 2160,
        ],
    ];

    protected static array $videoBucket = [];
    protected static array $videoFile = [];
    protected static array $largeVideoFile = [];
    protected static array $captionFile = [];
    protected static array $videoFileWithCaptions = [];
    protected static array $videoFileWithUndeterminedCaptions = [];
    protected static array $videoFileWithTwoCaptions = [];
    protected static array $videoFileWithSameNameCaptions = [];
    protected static array $overrideCaptionFile = [];
    protected static array $audioOnlyFile = [];
    protected static array $shortSilenceFile = [];
    protected static array $invalidVideoFile = [];
    protected static array $brokenCaptionFile = [];

    /**
     * Creates a project and its encoding ladder. Renditions need a profile, so
     * the presets are posted one by one after the project exists.
     *
     * @return array<string, mixed>
     */
    protected function createNewProject(): array
    {
        $project = $this->createProject();

        foreach (self::PROFILES as $profile) {
            $response = $this->client->call(Client::METHOD_POST, '/project/videos/profiles', [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ], ['profileId' => Id::unique(), ...$profile]);
            $this->assertEquals(201, $response['headers']['status-code'], 'Failed to create profile ' . $profile['name']);
        }

        return $project;
    }

    /**
     * Bucket holding the source media, readable by anyone so the client-side
     * suite can exercise access with a plain session.
     */
    public function getVideoBucket(): array
    {
        if (!empty(self::$videoBucket)) {
            return self::$videoBucket;
        }

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => 'unique()',
            'name' => 'Videos source bucket',
            'fileSecurity' => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        self::$videoBucket = ['$id' => $bucket['body']['$id']];

        return self::$videoBucket;
    }

    /**
     * Uploads the default (small) source video.
     */
    public function getVideoFile(): array
    {
        if (!empty(self::$videoFile)) {
            return self::$videoFile;
        }

        $file = $this->uploadVideoTo($this->getVideoBucket()['$id']);

        self::$videoFile = [
            '$id' => $file['$id'],
            'sizeOriginal' => $file['sizeOriginal'],
        ];

        return self::$videoFile;
    }

    /**
     * Chunk-uploads the 23 MB 4K `large-file.mp4`. Every timeline and encode on
     * it costs seconds, so only tests that need production-sized output use it.
     */
    public function getLargeVideoFile(): array
    {
        if (!empty(self::$largeVideoFile)) {
            return self::$largeVideoFile;
        }

        $file = $this->uploadVideoTo($this->getVideoBucket()['$id'], name: 'large-file.mp4');

        self::$largeVideoFile = [
            '$id' => $file['$id'],
            'sizeOriginal' => $file['sizeOriginal'],
        ];

        return self::$largeVideoFile;
    }

    /**
     * A 3 second 640x360 HEVC clip with 10 bits per sample, the depth HDR
     * cameras and recent phones record in.
     */
    public function getTenBitVideoFile(): array
    {
        $file = $this->uploadVideoTo($this->getVideoBucket()['$id'], name: 'ten-bit.mp4');

        return [
            '$id' => $file['$id'],
            'sizeOriginal' => $file['sizeOriginal'],
        ];
    }

    /**
     * A 4 second 640x360 clip with four audio tracks, tagged `eng`, `eng`,
     * `spa` and nothing: two that share a language, one whose language is its
     * own, and one with no language at all.
     */
    public function getFourAudiosVideoFile(): array
    {
        $file = $this->uploadVideoTo($this->getVideoBucket()['$id'], name: 'video-with-4-audios.mp4');

        return [
            '$id' => $file['$id'],
            'sizeOriginal' => $file['sizeOriginal'],
        ];
    }

    /**
     * Uploads a source video into an arbitrary bucket, so tests can put one in
     * a bucket with different permissions. Files over one chunk are sent in 5 MB
     * pieces, mirroring `tests/e2e/Services/Storage/StorageBase.php`.
     *
     * @param array<string> $permissions file-level permissions, when the bucket
     *                                   has fileSecurity enabled
     * @param array<string, string>|null $auth overrides the suite's auth headers,
     *                                         needed to upload into a bucket the
     *                                         current side cannot write to
     * @param string $name fixture under `tests/resources/disk-a`
     */
    public function uploadVideoTo(string $bucketId, array $permissions = [], ?array $auth = null, string $name = 'small-video.mp4'): array
    {
        $source = __DIR__ . '/../../resources/disk-a/' . $name;
        $chunkSize = 5 * 1024 * 1024;
        $size = \filesize($source);
        $mimeType = \mime_content_type($source);
        $handle = @\fopen($source, 'rb');
        $counter = 0;
        $id = '';
        $file = null;

        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        while (!\feof($handle)) {
            $curlFile = new \CURLFile('data://' . $mimeType . ';base64,' . \base64_encode(@\fread($handle, $chunkSize)), $mimeType, $name);
            if ($size > $chunkSize) {
                $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . \min((($counter * $chunkSize) + $chunkSize) - 1, $size - 1) . '/' . $size;
            }

            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }

            $params = [
                'fileId' => $counter === 0 ? 'unique()' : $id,
                'file' => $curlFile,
            ];

            if (!empty($permissions)) {
                $params['permissions'] = $permissions;
            }

            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge($headers, $auth ?? $this->getHeaders()), $params);

            $counter++;
            $id = $file['body']['$id'] ?? '';
        }

        @\fclose($handle);

        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertEquals('video/mp4', $file['body']['mimeType']);

        return [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];
    }

    /**
     * Uploads the SubRip fixture. Sent as `text/plain`, which is what the mime
     * detector reports for `.srt`.
     */
    public function getCaptionFile(): array
    {
        if (!empty(self::$captionFile)) {
            return self::$captionFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-srt.srt');

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'text/plain', 'video-srt.srt'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$captionFile = ['$id' => $file['body']['$id']];

        return self::$captionFile;
    }

    /**
     * Uploads the audio-only AAC fixture used to prove timeline create rejects
     * sources with no video track.
     */
    public function getAudioOnlyFile(): array
    {
        if (!empty(self::$audioOnlyFile)) {
            return self::$audioOnlyFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/audio-only.m4a');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'audio/mp4', 'audio-only.m4a'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$audioOnlyFile = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$audioOnlyFile;
    }

    /**
     * Two seconds of black H.264 plus PCM digital silence (`anullsrc`).
     *
     * Loudnorm's short-input path (under 3s) turns that -inf loudness into
     * non-finite samples. Ordinary rendition fixtures have real audio, so
     * they still pass if the cleanup that maps those samples back to silence
     * is removed and the AAC encoder fails again.
     */
    public function getShortSilenceFile(): array
    {
        if (!empty(self::$shortSilenceFile)) {
            return self::$shortSilenceFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/short-silence.mov');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/quicktime', 'short-silence.mov'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$shortSilenceFile = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$shortSilenceFile;
    }

    /**
     * Uploads a file with a video MIME type that is not a valid media container,
     * so create succeeds and the download worker settles on `error`.
     */
    public function getInvalidVideoFile(): array
    {
        if (!empty(self::$invalidVideoFile)) {
            return self::$invalidVideoFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/not-a-video.mp4');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/mp4', 'not-a-video.mp4'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$invalidVideoFile = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$invalidVideoFile;
    }

    /**
     * Uploads the short MP4 that carries a soft `mov_text` English track with the
     * cue text `EMBEDDED CUE` (see `video-with-subs.mp4`).
     */
    public function getVideoFileWithCaptions(): array
    {
        if (!empty(self::$videoFileWithCaptions)) {
            return self::$videoFileWithCaptions;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-with-subs.mp4');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/mp4', 'video-with-subs.mp4'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$videoFileWithCaptions = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$videoFileWithCaptions;
    }

    /**
     * Uploads the short MP4 whose `mov_text` track is tagged `und` (no real
     * language in the container), so extract stores `code=und`.
     */
    public function getVideoFileWithUndeterminedCaptions(): array
    {
        if (!empty(self::$videoFileWithUndeterminedCaptions)) {
            return self::$videoFileWithUndeterminedCaptions;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-with-und-subs.mp4');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/mp4', 'video-with-und-subs.mp4'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$videoFileWithUndeterminedCaptions = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$videoFileWithUndeterminedCaptions;
    }

    /**
     * Uploads the short MP4 with two soft `mov_text` tracks: English
     * (`EMBEDDED CUE EN`) and French (`EMBEDDED CUE FR`).
     */
    public function getVideoFileWithTwoCaptions(): array
    {
        if (!empty(self::$videoFileWithTwoCaptions)) {
            return self::$videoFileWithTwoCaptions;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-with-2-subs.mp4');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/mp4', 'video-with-2-subs.mp4'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$videoFileWithTwoCaptions = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$videoFileWithTwoCaptions;
    }

    /**
     * Uploads the short MP4 with two untitled English `mov_text` tracks
     * (one full, one forced). Both resolve to the same caption name.
     * Cues are `EMBEDDED CUE FULL` and `EMBEDDED CUE FORCED`.
     */
    public function getVideoFileWithSameNameCaptions(): array
    {
        if (!empty(self::$videoFileWithSameNameCaptions)) {
            return self::$videoFileWithSameNameCaptions;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-with-same-name-subs.mp4');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'video/mp4', 'video-with-same-name-subs.mp4'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$videoFileWithSameNameCaptions = [
            '$id' => $file['body']['$id'],
            'sizeOriginal' => $file['body']['sizeOriginal'],
        ];

        return self::$videoFileWithSameNameCaptions;
    }

    /**
     * Uploads the SubRip fixture whose single cue is `OVERRIDE CUE`.
     */
    public function getOverrideCaptionFile(): array
    {
        if (!empty(self::$overrideCaptionFile)) {
            return self::$overrideCaptionFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-override.srt');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'text/plain', 'video-override.srt'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$overrideCaptionFile = ['$id' => $file['body']['$id']];

        return self::$overrideCaptionFile;
    }

    /**
     * Uploads a SubRip fixture whose only cue has a malformed end timestamp, so
     * create succeeds and the caption worker settles on `error`.
     */
    public function getBrokenCaptionFile(): array
    {
        if (!empty(self::$brokenCaptionFile)) {
            return self::$brokenCaptionFile;
        }

        $source = \realpath(__DIR__ . '/../../resources/disk-a/video-broken.srt');
        $this->assertNotFalse($source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $this->getVideoBucket()['$id'] . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => 'unique()',
            'file' => new \CURLFile($source, 'text/plain', 'video-broken.srt'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        self::$brokenCaptionFile = ['$id' => $file['body']['$id']];

        return self::$brokenCaptionFile;
    }

    /**
     * Polls until at least one ready caption with an empty fileId appears
     * (auto-extracted from the source), or the timeout elapses.
     *
     * @return array<string, mixed>|null
     */
    public function waitForEmbeddedCaption(string $videoId, int $timeout = 300): ?array
    {
        $deadline = \time() + $timeout;

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            foreach ($response['body']['captions'] ?? [] as $caption) {
                $fileId = $caption['fileId'] ?? '';
                if (($caption['status'] ?? '') === 'ready' && $fileId === '') {
                    return $caption;
                }
            }

            \usleep(500000);
        }

        return null;
    }

    /**
     * Polls until at least $count ready embedded captions (empty fileId) exist.
     *
     * @return list<array<string, mixed>>
     */
    public function waitForEmbeddedCaptions(string $videoId, int $count = 1, int $timeout = 300): array
    {
        $deadline = \time() + $timeout;
        $embedded = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $embedded = [];
            foreach ($response['body']['captions'] ?? [] as $caption) {
                $fileId = $caption['fileId'] ?? '';
                if (($caption['status'] ?? '') === 'ready' && $fileId === '') {
                    $embedded[] = $caption;
                }
            }

            if (\count($embedded) >= $count) {
                return $embedded;
            }

            \usleep(500000);
        }

        return $embedded;
    }

    /**
     * @param array<string, mixed>|null $file source file, defaults to the shared video fixture
     */
    public function createVideo(?array $file = null): string
    {
        $response = $this->client->call(Client::METHOD_POST, '/videos', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'videoId' => Id::unique(),
            'bucketId' => $this->getVideoBucket()['$id'],
            'fileId' => ($file ?? $this->getVideoFile())['$id'],
        ]);
        $this->assertEquals(201, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    /**
     * Queues a rendition on the 360p profile created with the project.
     */
    public function createRendition(string $videoId, string $output): string
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $profiles = $this->client->call(Client::METHOD_GET, '/project/videos/profiles', $headers);
        $this->assertEquals(200, $profiles['headers']['status-code']);
        $profileId = null;
        foreach ($profiles['body']['profiles'] as $profile) {
            if (($profile['name'] ?? '') === '360p') {
                $profileId = $profile['$id'];
                break;
            }
        }
        $this->assertNotNull($profileId, '360p profile missing');

        $response = $this->client->call(Client::METHOD_POST, '/videos/' . $videoId . '/renditions', $headers, [
            'profileId' => $profileId,
            'output' => $output,
        ]);
        $this->assertEquals(202, $response['headers']['status-code']);

        return $response['body']['$id'];
    }

    public function createReadyRendition(string $videoId, string $output): string
    {
        $renditionId = $this->createRendition($videoId, $output);

        $body = $this->waitForRenditionTerminalState($videoId, $renditionId);
        $this->assertEquals('ready', $body['status'], 'Rendition did not become ready');

        return $renditionId;
    }

    /**
     * Create a video and wait until the timeline job has probed its metadata
     * (duration > 0). Creating a video queues that job, so callers do not
     * enqueue it themselves.
     *
     * @return array<string, mixed> video document after probe
     */
    public function createReadyVideo(?array $file = null, string $name = '', array $headers = []): array
    {
        $file ??= $this->getVideoFile();
        $payload = [
            'videoId' => Id::unique(),
            // A file uploaded to another bucket names it; the default fixtures do not.
            'bucketId' => $file['bucketId'] ?? $this->getVideoBucket()['$id'],
            'fileId' => $file['$id'],
        ];
        if ($name !== '') {
            $payload['name'] = $name;
        }

        $create = $this->client->call(Client::METHOD_POST, '/videos', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $headers !== [] ? $headers : $this->getHeaders()), $payload);

        $this->assertEquals(201, $create['headers']['status-code']);
        $videoId = $create['body']['$id'];
        $this->assertArrayNotHasKey('status', $create['body']);
        $this->assertSame(0, (int) ($create['body']['duration'] ?? 0));

        $ready = $this->waitForVideoProbed($videoId);
        $this->assertGreaterThan(0, (int) $ready['duration'], 'Video was not probed');

        return $ready;
    }

    /**
     * Poll until the timeline job settled: timelineStatus leaves pending/started.
     */
    public function waitForTimelineTerminalState(string $videoId, int $timeout = 300): array
    {
        $deadline = \time() + $timeout;
        $body = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $body = $response['body'];

            if (!\in_array($body['timelineStatus'] ?? '', ['', 'pending', 'started'], true)) {
                return $body;
            }

            \usleep(500000);
        }

        return $body;
    }

    /**
     * Poll until the video document has probed duration (written by the first
     * rendition or timeline job).
     */
    public function waitForVideoProbed(string $videoId, int $timeout = 120): array
    {
        $deadline = \time() + $timeout;
        $body = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $body = $response['body'];

            if ((int) ($body['duration'] ?? 0) > 0) {
                return $body;
            }

            \usleep(500000);
        }

        return $body;
    }

    public function tmpJobsRoot(): string
    {
        $root = \defined('APP_STORAGE_VIDEOS_TMP') ? APP_STORAGE_VIDEOS_TMP : '/storage/videos-tmp';

        return \rtrim($root, '/') . '/jobs';
    }

    /**
     * True when this process shares the videos worker's scratch mount.
     *
     * Compose mounts videos-tmp into the API container. On Kubernetes it is an
     * emptyDir on the videos pod only; the image still creates the directory
     * here, so is_dir is true even though the worker's files are elsewhere.
     */
    public function sharesVideoScratch(): bool
    {
        $root = \defined('APP_STORAGE_VIDEOS_TMP') ? \rtrim(APP_STORAGE_VIDEOS_TMP, '/') : '/storage/videos-tmp';
        $rootStat = @\stat($root);
        $parentStat = @\stat(\dirname($root));

        // The image creates this directory, so is_dir is true on the API pod
        // even when the worker's emptyDir is another filesystem. A shared
        // Compose volume is a mount and has a different device than its parent.
        return $rootStat !== false
            && $parentStat !== false
            && $rootStat['dev'] !== $parentStat['dev'];
    }

    /**
     * Job folders for a video: `{stamp}~{projectId}~{videoId}~…` under jobs/.
     *
     * @return list<string>
     */
    public function videoTmpJobs(string $videoId): array
    {
        $jobsRoot = $this->tmpJobsRoot();
        if (!\is_dir($jobsRoot)) {
            return [];
        }

        $needle = '~' . $this->getProject()['$id'] . '~' . $videoId . '~';
        $matches = [];

        foreach (\scandir($jobsRoot) ?: [] as $name) {
            if ($name[0] === '.') {
                continue;
            }
            if (\str_contains($name, $needle)) {
                $matches[] = $jobsRoot . '/' . $name;
            }
        }

        return $matches;
    }

    public function videoStoragePath(string $videoId, string $suffix = ''): string
    {
        $root = \defined('APP_STORAGE_VIDEOS') ? APP_STORAGE_VIDEOS : '/storage/videos';
        $path = \rtrim($root, '/') . '/app-' . $this->getProject()['$id'] . '/' . $videoId;

        if ($suffix !== '') {
            $path .= '/' . \ltrim($suffix, '/');
        }

        return $path;
    }

    public function renditionStoragePath(string $videoId, string $name, string $renditionId): string
    {
        return $this->videoStoragePath($videoId, $name . '-' . $renditionId);
    }

    public function captionStoragePath(string $videoId, string $captionId): string
    {
        return $this->videoStoragePath($videoId, 'captions/' . $captionId . '.vtt');
    }

    public function waitUntilPathExists(string $path, int $timeout = 30): void
    {
        $deadline = \time() + $timeout;
        $normalized = \rtrim($path, '/');

        while (\time() < $deadline) {
            \clearstatcache(true, $normalized);
            if (\is_file($normalized) || \is_dir($normalized)) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Path never appeared: ' . $path);
    }

    public function waitUntilPathGone(string $path, int $timeout = 60): void
    {
        $deadline = \time() + $timeout;
        $normalized = \rtrim($path, '/');

        while (\time() < $deadline) {
            \clearstatcache(true, $normalized);
            if (!\is_file($normalized) && !\is_dir($normalized)) {
                return;
            }
            \usleep(100000);
        }

        $this->fail('Path still present: ' . $path);
    }

    /**
     * @return list<string>
     */
    public function timelinePreviewIds(string $vtt): array
    {
        // Cues are `thumbnails/{id}?project=...#xywh=...` (serve-time rewrite) or
        // the older on-disk form without the query; stop before either.
        $ids = [];

        foreach (\explode("\n", $vtt) as $line) {
            $line = \rtrim($line, "\r");
            if (!\str_starts_with($line, 'thumbnails/')) {
                continue;
            }

            $cue = \substr($line, \strlen('thumbnails/'));
            $end = false;
            foreach (['?', '#'] as $stop) {
                $position = \strpos($cue, $stop);
                if ($position !== false && ($end === false || $position < $end)) {
                    $end = $position;
                }
            }

            if ($end === false || $end === 0) {
                continue;
            }

            $ids[] = \substr($cue, 0, $end);
        }

        return $ids;
    }

    /**
     * Polls until the thumbnail timeline exists and its preview ids differ from
     * `$previousPreviewIds`, so a source update is not mistaken for the old sheet.
     */
    public function waitForTimelineRegenerated(string $videoId, array $previousPreviewIds, int $timeout = 300): array
    {
        $deadline = \time() + $timeout;
        $response = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            if (($response['headers']['status-code'] ?? 0) === 200) {
                $ids = $this->timelinePreviewIds((string) $response['body']);
                if ($ids !== [] && $ids !== $previousPreviewIds) {
                    return $response;
                }
            }

            \usleep(500000);
        }

        $this->fail('Timeline did not regenerate for video ' . $videoId);
    }

    /**
     * Polls a rendition until it leaves the queue-side states (`pending`,
     * `started`, `ended`) and settles on `ready` or `error`.
     *
     * Encoding a multi-megabyte source can take minutes, so the default timeout
     * is deliberately generous.
     */
    public function waitForRenditionTerminalState(string $videoId, string $renditionId, int $timeout = 300): array
    {
        $pending = ['pending', 'started', 'ended'];
        $deadline = \time() + $timeout;
        $body = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/renditions/' . $renditionId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $body = $response['body'];

            if (!\in_array($body['status'] ?? '', $pending, true)) {
                return $body;
            }

            \usleep(500000);
        }

        return $body;
    }

    /**
     * Polls until the thumbnail timeline WebVTT is available for a video.
     */
    public function waitForTimeline(string $videoId, int $timeout = 300): array
    {
        $deadline = \time() + $timeout;
        $response = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/timeline', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            if (($response['headers']['status-code'] ?? 0) === 200) {
                return $response;
            }

            \usleep(500000);
        }

        return $response;
    }

    /**
     * Polls a caption until it leaves `pending`/`started` and settles.
     */
    public function waitForCaptionTerminalState(string $videoId, string $captionId, int $timeout = 120): array
    {
        $pending = ['pending', 'started'];
        $deadline = \time() + $timeout;
        $body = [];

        while (\time() < $deadline) {
            $response = $this->client->call(Client::METHOD_GET, '/videos/' . $videoId . '/captions', \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            foreach ($response['body']['captions'] ?? [] as $caption) {
                if (($caption['$id'] ?? '') === $captionId) {
                    $body = $caption;
                    if (!\in_array($caption['status'] ?? '', $pending, true)) {
                        return $caption;
                    }
                    break;
                }
            }

            \usleep(500000);
        }

        return $body;
    }
}
