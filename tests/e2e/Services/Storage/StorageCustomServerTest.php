<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Storage;

use Ahc\Jwt\JWT;
use Appwrite\Extend\Exception;
use CURLFile;
use PHPUnit\Framework\Attributes\Group;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Compression\Compression;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Datetime as DatetimeValidator;
use Utopia\DSN\DSN;
use Utopia\Storage\Device;
use Utopia\Storage\Device\Local;
use Utopia\Storage\Device\S3;
use Utopia\System\System;

use function Swoole\Coroutine\run;

final class StorageCustomServerTest extends Scope
{
    use StorageBase;
    use ProjectCustom;
    use SideServer;

    private const string CACHE_OUTAGE_STATE = '/tmp/appwrite-response-cache-outage.json';

    /**
     * Seconds a request may take with the device down: a read and a copy, each a 1s
     * timeout retried once, and margin. A default client's 30s timeout can't fit in this.
     */
    private const int CACHE_OUTAGE_BUDGET = 6;

    /**
     * @var array Cached bucket data for tests
     */
    private static array $cachedBucket = [];

    /**
     * Helper method to set up a bucket for tests.
     * Uses static caching to avoid recreating resources.
     */
    protected function setupBucket(): array
    {
        $cacheKey = $this->getProject()['$id'];

        if (!empty(self::$cachedBucket[$cacheKey])) {
            return self::$cachedBucket[$cacheKey];
        }

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
        ]);

        self::$cachedBucket[$cacheKey] = ['bucketId' => $bucket['body']['$id']];

        return self::$cachedBucket[$cacheKey];
    }

    public function testGetFilePreviewWithAutomaticGravity(): void
    {
        $bucketId = $this->setupBucket()['bucketId'];
        $source = \tempnam(\sys_get_temp_dir(), 'appwrite-autogravity-');
        if ($source === false) {
            $this->fail('Failed to create a temporary image');
        }
        $subject = \imagecreatefromjpeg(__DIR__ . '/../../../resources/disk-a/kitten-1.jpg');
        $this->assertNotFalse($subject);
        $subject = \imagescale($subject, 900);
        $this->assertNotFalse($subject);
        $canvas = \imagecreatetruecolor(2400, 1920);
        $this->assertNotFalse($canvas);
        \imagefill($canvas, 0, 0, 0xFFFFFF);
        \imagecopy($canvas, $subject, 1450, 0, 0, 0, \imagesx($subject), \imagesy($subject));
        \imagepng($canvas, $source);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile($source, 'image/png', 'autogravity.png'),
        ]);
        \unlink($source);

        $this->assertEquals(201, $file['headers']['status-code']);

        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $params = [
            'width' => 120,
            'height' => 320,
            'gravity' => 'auto',
            'output' => 'png',
        ];
        $path = '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview';

        $preview = $this->client->call(Client::METHOD_GET, $path, $headers, $params);

        if (System::getEnv('_APP_AUTOGRAVITY_HOST', '') === '') {
            $this->assertEquals(400, $preview['headers']['status-code']);
            $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $preview['body']['type']);
            $this->assertSame(
                'Autogravity needs to be configured with _APP_AUTOGRAVITY_HOST to use automatic gravity',
                $preview['body']['message']
            );

            return;
        }

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertEquals('image/png', $preview['headers']['content-type']);
        $this->assertEquals('miss', $preview['headers']['x-appwrite-cache']);
        $this->assertNotEmpty($preview['body']);

        $size = \getimagesizefromstring($preview['body']);
        $this->assertSame(120, $size[0]);
        $this->assertSame(320, $size[1]);
        $image = $this->getImageSignature($preview['body']);

        $center = $this->client->call(Client::METHOD_GET, $path, $headers, [...$params, 'gravity' => 'center']);
        $this->assertNotSame($this->getImageSignature($center['body']), $image);

        $cached = [];
        $this->assertEventually(function () use (&$cached, $path, $headers, $params, $image): void {
            $cached = $this->client->call(Client::METHOD_GET, $path, $headers, $params);

            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertSame($image, $this->getImageSignature($cached['body']));
        });

        $this->assertEquals(200, $cached['headers']['status-code']);
        $this->assertEquals('image/png', $cached['headers']['content-type']);
    }

    public function testGetFilePreviewWithAutomaticGravityFailure(): void
    {
        if (System::getEnv('_APP_AUTOGRAVITY_HOST', '') === '') {
            $this->markTestSkipped('Autogravity is not configured');
        }

        $bucketId = $this->setupBucket()['bucketId'];

        // A valid header with damaged pixel data: the preview reads the header, Autogravity rejects the image.
        $canvas = \imagecreatetruecolor(2400, 1920);
        $this->assertNotFalse($canvas);
        \ob_start();
        \imagepng($canvas);
        $png = (string) \ob_get_clean();
        $pixels = \str_repeat('x', 512);
        $source = \substr($png, 0, 33)
            . \pack('N', \strlen($pixels)) . 'IDAT' . $pixels . \pack('N', \crc32('IDAT' . $pixels))
            . \pack('N', 0) . 'IEND' . \pack('N', \crc32('IEND'));

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile('data://image/png;base64,' . \base64_encode($source), 'image/png', 'damaged.png'),
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 120,
            'height' => 320,
            'gravity' => 'auto',
            'output' => 'png',
        ]);

        $this->assertEquals(500, $preview['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_SERVER_ERROR, $preview['body']['type']);
    }

    public function testFilePreviewCacheStore(): void
    {
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $connection = System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '');
        $devices = $this->getCacheStores($project['$id']);
        $stored = fn (): int => \array_sum(\array_map(fn ($device) => \count($device->listFiles($device->getRoot())->files), $devices));

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Cache store',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        $upload = function () use ($bucket, $headers): string {
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', ['content-type' => 'multipart/form-data'] + $headers, [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            ]);
            $this->assertSame(201, $file['headers']['status-code']);

            return $file['body']['$id'];
        };
        $preview = fn (string $fileId): array => $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucket['body']['$id'] . '/files/' . $fileId . '/preview', $headers, ['width' => 77, 'output' => 'png']);

        $fileId = $upload();
        $this->assertSame('miss', $preview($fileId)['headers']['x-appwrite-cache']);
        $this->assertEventually(fn () => $this->assertSame('hit', $preview($fileId)['headers']['x-appwrite-cache']));

        // An emptied store refills, though the row is fresh and the signature unchanged.
        foreach ($devices as $device) {
            $device->delete($device->getRoot(), true);
        }
        $this->assertSame(0, $stored());
        $this->assertSame('miss', $preview($fileId)['headers']['x-appwrite-cache']);
        $this->assertEventually(fn () => $this->assertSame('hit', $preview($fileId)['headers']['x-appwrite-cache']));
        $this->assertSame(1, $stored());

        // At 100 percent the entry is on the device, not the filesystem.
        if ($connection !== '' && System::getEnv('_APP_STORAGE_CACHE_PERCENT', '100') === '100') {
            $this->assertCount(1, $devices[1]->listFiles($devices[1]->getRoot())->files);
        }

        // A purge clears where the API wrote.
        $delete = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucket['body']['$id'] . '/files/' . $fileId, $headers);
        $this->assertSame(204, $delete['headers']['status-code']);
        $this->assertEventually(fn () => $this->assertSame(0, $stored()), 30_000, 500);

        // So does deleting the project.
        $fileId = $upload();
        $this->assertSame('miss', $preview($fileId)['headers']['x-appwrite-cache']);
        $this->assertEventually(fn () => $this->assertSame('hit', $preview($fileId)['headers']['x-appwrite-cache']));
        $this->assertSame(1, $stored());

        $deleted = $this->client->call(Client::METHOD_DELETE, '/projects/' . $project['$id'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ]);
        $this->assertSame(204, $deleted['headers']['status-code']);
        $this->assertEventually(fn () => $this->assertSame(0, $stored()), 60_000, 500);
    }

    #[Group('responseCache')]
    public function testFilePreviewCacheSplitsKeysByPercent(): void
    {
        [$headers, $filesystem, $device] = $this->getCacheFixture();
        $percent = (int) System::getEnv('_APP_STORAGE_CACHE_PERCENT', '100');

        ['path' => $path, 'entries' => $entries] = $this->warmPreviewCache($headers, $filesystem, $device);
        $onDevice = $this->getCacheKeys($device);
        $onFilesystem = $this->getCacheKeys($filesystem);

        $this->assertCount(\count($entries), [...$onDevice, ...$onFilesystem]);
        foreach ($onDevice as $key) {
            $this->assertLessThan($percent, \crc32($key) % 100, $key . ' is on the device');
        }
        foreach ($onFilesystem as $key) {
            $this->assertGreaterThanOrEqual($percent, \crc32($key) % 100, $key . ' is on the filesystem');
        }
        if ($percent < 100) {
            $this->assertNotEmpty($onDevice);
            $this->assertNotEmpty($onFilesystem);
        }

        // Every key answers from the side it landed on, and stays there.
        foreach ($entries as $width => $entry) {
            $preview = $this->client->call(Client::METHOD_GET, $path, $headers, ['width' => $width, 'output' => 'png']);
            $this->assertSame('hit', $preview['headers']['x-appwrite-cache']);
            $this->assertSame($entry['image'], $this->getImageSignature($preview['body']));
        }
        $this->assertSame($onDevice, $this->getCacheKeys($device));
        $this->assertSame($onFilesystem, $this->getCacheKeys($filesystem));
    }

    #[Group('responseCache')]
    public function testFilePreviewCacheCopiesFilesystemEntryToDevice(): void
    {
        [$headers, $filesystem, $device] = $this->getCacheFixture();

        ['path' => $path, 'entries' => $entries] = $this->warmPreviewCache($headers, $filesystem, $device);
        $onDevice = $this->getCacheKeys($device);
        $this->assertNotEmpty($onDevice);

        // As if these keys were written before the percentage was raised over them.
        foreach ($onDevice as $key) {
            $this->copyCacheEntryToFilesystem($filesystem, $device, $key);
            $device->delete($device->getPath($key));
        }
        $this->assertSame([], $this->getCacheKeys($device));

        foreach ($entries as $width => $entry) {
            $preview = $this->client->call(Client::METHOD_GET, $path, $headers, ['width' => $width, 'output' => 'png']);
            $this->assertSame('hit', $preview['headers']['x-appwrite-cache'], 'served from the filesystem, not regenerated');
            $this->assertSame($entry['image'], $this->getImageSignature($preview['body']));
        }

        // Copied across with the same image, and the original kept so lowering the percentage finds it warm.
        $this->assertSame($onDevice, $this->getCacheKeys($device));
        $this->assertCount(\count($entries), $this->getCacheKeys($filesystem));
        foreach ($onDevice as $key) {
            $this->assertSame($this->getImageSignature((string) \file_get_contents($filesystem->getPath($key))), $this->getImageSignature((string) $device->read($device->getPath($key))));
        }

        // The copy answers once the original is gone.
        foreach ($onDevice as $key) {
            $filesystem->delete($filesystem->getPath($key));
        }
        foreach ($entries as $width => $entry) {
            $preview = $this->client->call(Client::METHOD_GET, $path, $headers, ['width' => $width, 'output' => 'png']);
            $this->assertSame('hit', $preview['headers']['x-appwrite-cache']);
        }
    }

    #[Group('responseCache')]
    public function testFilePreviewCachePurgeClearsBothStores(): void
    {
        [$headers, $filesystem, $device] = $this->getCacheFixture();

        ['path' => $path] = $this->warmPreviewCache($headers, $filesystem, $device);
        foreach ($this->getCacheKeys($device) as $key) {
            $this->copyCacheEntryToFilesystem($filesystem, $device, $key);
        }
        $this->assertNotEmpty($this->getCacheKeys($device));
        $this->assertNotEmpty($this->getCacheKeys($filesystem));

        $delete = $this->client->call(Client::METHOD_DELETE, \dirname($path), $headers);
        $this->assertSame(204, $delete['headers']['status-code']);

        $this->assertEventually(function () use ($filesystem, $device): void {
            $this->assertSame([], $this->getCacheKeys($filesystem), 'the filesystem');
            $this->assertSame([], $this->getCacheKeys($device), 'the device');
        }, 30_000, 500);
    }

    #[Group('responseCache')]
    public function testProjectDeletionClearsBothCacheStores(): void
    {
        [$headers, $filesystem, $device] = $this->getCacheFixture();

        $this->warmPreviewCache($headers, $filesystem, $device);
        foreach ($this->getCacheKeys($device) as $key) {
            $this->copyCacheEntryToFilesystem($filesystem, $device, $key);
        }
        $this->assertNotEmpty($this->getCacheKeys($device));
        $this->assertNotEmpty($this->getCacheKeys($filesystem));

        $deleted = $this->client->call(Client::METHOD_DELETE, '/projects/' . $headers['x-appwrite-project'], [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ]);
        $this->assertSame(204, $deleted['headers']['status-code']);

        $this->assertEventually(function () use ($filesystem, $device): void {
            $this->assertSame([], $this->getCacheKeys($filesystem), 'the filesystem');
            $this->assertSame([], $this->getCacheKeys($device), 'the device');
        }, 60_000, 500);
    }

    /**
     * Leaves entries for the outage test to read after CI has taken the device down: the
     * test process can't, and once it's down they can no longer be written or found.
     */
    #[Group('responseCache')]
    public function testFilePreviewCachePrepareOutage(): void
    {
        [$headers, $filesystem, $device] = $this->getCacheFixture();

        ['path' => $path, 'entries' => $entries] = $this->warmPreviewCache($headers, $filesystem, $device);

        // One width with a copy on the filesystem for the outage to fall back to, one without.
        $widths = \array_keys(\array_filter($entries, fn (array $entry): bool => $entry['onDevice']));
        $this->assertGreaterThanOrEqual(2, \count($widths));
        [$copied, $uncopied] = $widths;
        $this->copyCacheEntryToFilesystem($filesystem, $device, $entries[$copied]['key']);

        $this->assertNotFalse(\file_put_contents(self::CACHE_OUTAGE_STATE, \json_encode([
            'headers' => $headers,
            'path' => $path,
            'entries' => $entries,
            'copied' => $copied,
            'uncopied' => $uncopied,
        ])));
    }

    /**
     * Runs twice in the Response Cache lane: with the device paused, so connections are
     * accepted and never answered, and with it stopped, so its name no longer resolves.
     */
    #[Group('responseCacheOutage')]
    public function testFilePreviewCacheSurvivesDeviceOutage(): void
    {
        $this->skipUnlessCacheDeviceDown();

        $state = \json_decode((string) \file_get_contents(self::CACHE_OUTAGE_STATE), true);
        ['headers' => $headers, 'path' => $path, 'entries' => $entries, 'copied' => $copied, 'uncopied' => $uncopied] = $state;
        $request = function (int $width) use ($headers, $path): array {
            $started = \microtime(true);
            $preview = $this->client->call(Client::METHOD_GET, $path, $headers, ['width' => $width, 'output' => 'png']);
            $this->assertSame(200, $preview['headers']['status-code']);
            $this->assertSame('image/png', $preview['headers']['content-type']);

            return [$preview, \microtime(true) - $started];
        };

        // On the filesystem side nothing waits on the device.
        $width = \array_key_first(\array_filter($entries, fn (array $entry): bool => ! $entry['onDevice']));
        [$preview, $elapsed] = $request($width);
        $this->assertSame('hit', $preview['headers']['x-appwrite-cache']);
        $this->assertSame($entries[$width]['image'], $this->getImageSignature($preview['body']));
        $this->assertLessThan(2, $elapsed);

        // On the device side a copy on the filesystem answers once the read has failed.
        [$preview, $elapsed] = $request($copied);
        $this->assertSame('hit', $preview['headers']['x-appwrite-cache']);
        $this->assertSame($entries[$copied]['image'], $this->getImageSignature($preview['body']));
        $this->assertLessThan(self::CACHE_OUTAGE_BUDGET, $elapsed);

        // With no copy the route regenerates.
        [$preview, $elapsed] = $request($uncopied);
        $this->assertSame('miss', $preview['headers']['x-appwrite-cache']);
        $this->assertLessThan(self::CACHE_OUTAGE_BUDGET, $elapsed);

        // Twice as many requests per worker as it has device connections: the rest get a miss from the
        // pool, not an error. They're all on one key, so each of them has the filesystem copy to answer with.
        $workers = \swoole_cpu_num() * (int) System::getEnv('_APP_WORKER_PER_CORE', '6');
        $started = \microtime(true);
        $previews = $this->client->callConcurrently(\array_fill(0, $workers * 8, [Client::METHOD_GET, $path, $headers, ['width' => $copied, 'output' => 'png']]));
        $elapsed = \microtime(true) - $started;
        foreach ($previews as $preview) {
            $this->assertSame(200, $preview['headers']['status-code']);
            $this->assertSame('hit', $preview['headers']['x-appwrite-cache']);
        }
        $this->assertLessThan(self::CACHE_OUTAGE_BUDGET, $elapsed);
    }

    /**
     * A purge the device can't answer must not stop the rest: the rows are gone by the time
     * it fails, so an entry skipped here is never purged. The default client waits out a
     * paused device, retries included, before the first purge fails.
     */
    #[Group('responseCacheOutage')]
    public function testFilePreviewCachePurgeSurvivesDeviceOutage(): void
    {
        $this->skipUnlessCacheDeviceDown();

        [$headers, $filesystem] = $this->getCacheFixture();
        $path = $this->createPreviewFile($headers);

        // The first row's filesystem entry goes before its device purge fails, so it takes a second to tell.
        // A key's store is picked by its hash, half each way, so a fixed run of sizes can leave fewer than two
        // on the filesystem (13 runs in 4096 for twelve sizes): add sizes until two have landed there.
        $width = 20;
        $this->assertEventually(function () use (&$width, $path, $headers, $filesystem): void {
            if (\count($this->getCacheKeys($filesystem)) < 2 && $width < 60) {
                $preview = $this->client->call(Client::METHOD_GET, $path, $headers, ['width' => $width++, 'output' => 'png']);
                $this->assertSame(200, $preview['headers']['status-code']);
            }
            $this->assertGreaterThanOrEqual(2, \count($this->getCacheKeys($filesystem)));
        }, 240_000, 100);

        // A preview's cache row and file are written in the shutdown hook, after its response, so
        // the bucket DELETE could list rows before the last ones exist and orphan their files. Nothing
        // reports a finished hook; the filesystem holding the same keys across two reads does.
        /** @var list<string>|null $previous the closure updates it by reference */
        $previous = null;
        $this->assertEventually(function () use (&$previous, $filesystem): void {
            $keys = $this->getCacheKeys($filesystem);
            $settled = $keys === $previous;
            $previous = $keys;
            $this->assertTrue($settled, 'the filesystem cache is still being written');
        }, 30_000, 1000);

        $delete = $this->client->call(Client::METHOD_DELETE, \dirname($path), $headers);
        $this->assertSame(204, $delete['headers']['status-code']);

        $this->assertEventually(fn () => $this->assertSame([], $this->getCacheKeys($filesystem)), 300_000, 1000);
    }

    private function skipUnlessCacheDeviceDown(): void
    {
        $handle = \curl_init(System::getEnv('_APP_STORAGE_S3_ENDPOINT', ''));
        \curl_setopt_array($handle, [CURLOPT_RETURNTRANSFER => true, CURLOPT_TIMEOUT => 2]);
        if (System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '') === '' || \curl_exec($handle) !== false) {
            $this->markTestSkipped('Needs the cache device to be down');
        }
    }

    /**
     * @return array<Device> The filesystem, then the device when one is configured
     */
    private function getCacheStores(string $projectId): array
    {
        $root = '/storage/cache/app-' . $projectId;
        $connection = System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '');
        if ($connection === '') {
            return [new Local($root)];
        }

        $dsn = new DSN($connection);

        return [new Local($root), new S3(
            $dsn->getPath() . $root,
            $dsn->getUser() ?? '',
            $dsn->getPassword() ?? '',
            System::getEnv('_APP_STORAGE_S3_ENDPOINT', ''),
            $dsn->getParam('region'),
            bucket: $dsn->getPath(),
        )];
    }

    /**
     * @return array{0: array<string, string>, 1: Device, 2: Device} A new project's headers and its two stores
     */
    private function getCacheFixture(): array
    {
        if (System::getEnv('_APP_CONNECTIONS_STORAGE_CACHE', '') === '' || System::getEnv('_APP_STORAGE_CACHE_PERCENT', '100') === '0') {
            $this->markTestSkipped('Needs keys routed to a cache device');
        }

        $project = $this->getProject(true);
        [$filesystem, $device] = $this->getCacheStores($project['$id']);

        return [
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ],
            $filesystem,
            $device,
        ];
    }

    /**
     * Caches a run of preview sizes, each its own key, noting where each one landed.
     *
     * @param array<string, string> $headers
     * @return array{path: string, entries: array<int, array{key: string, image: string, onDevice: bool}>}
     */
    private function warmPreviewCache(array $headers, Device $filesystem, Device $device): array
    {
        $path = $this->createPreviewFile($headers);
        $entries = [];
        foreach (\range(20, 51) as $width) {
            $before = $this->getCacheKeys($device);
            $beforeFilesystem = $this->getCacheKeys($filesystem);

            $params = ['width' => $width, 'output' => 'png'];
            $first = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
            $this->assertSame('miss', $first['headers']['x-appwrite-cache']);
            $this->assertEventually(fn () => $this->assertSame('hit', $this->client->call(Client::METHOD_GET, $path, $headers, $params)['headers']['x-appwrite-cache']));

            $added = \array_diff($this->getCacheKeys($device), $before);
            $addedFilesystem = \array_diff($this->getCacheKeys($filesystem), $beforeFilesystem);
            $this->assertCount(1, [...$added, ...$addedFilesystem]);
            $entries[$width] = [
                'key' => [...$added, ...$addedFilesystem][0],
                'image' => $this->getImageSignature($first['body']),
                'onDevice' => $added !== [],
            ];
        }

        return ['path' => $path, 'entries' => $entries];
    }

    /**
     * @param array<string, string> $headers
     * @return string The preview path of a new file in a new bucket
     */
    private function createPreviewFile(array $headers): string
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Cache stores',
            'permissions' => [Permission::read(Role::any())],
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', ['content-type' => 'multipart/form-data'] + $headers, [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        return '/storage/buckets/' . $bucket['body']['$id'] . '/files/' . $file['body']['$id'] . '/preview';
    }

    /**
     * @return array<string> A store's keys in order: an entry's file name is its key
     */
    private function getCacheKeys(Device $store): array
    {
        $keys = \array_map(fn ($file): string => \basename($file->path), $store->listFiles($store->getRoot())->files);
        \sort($keys);

        return $keys;
    }

    /**
     * Compares pixels, since a render stamps the time into the file and a read that beats the cache write renders again.
     */
    private function getImageSignature(string $body): string
    {
        return \hash('sha256', $this->getImagePixels($body));
    }

    private function copyCacheEntryToFilesystem(Device $filesystem, Device $device, string $key): void
    {
        $filesystem->write($filesystem->getPath($key), $device->read($device->getPath($key)), 'application/octet-stream');
    }

    public function testCreateBucket(): void
    {
        /**
         * Test for SUCCESS
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($bucket['body']['$createdAt']));
        $this->assertIsArray($bucket['body']['$permissions']);
        $this->assertIsArray($bucket['body']['allowedFileExtensions']);
        $this->assertEquals('Test Bucket', $bucket['body']['name']);
        $this->assertEquals(true, $bucket['body']['enabled']);
        $this->assertEquals(true, $bucket['body']['encryption']);
        $this->assertEquals(true, $bucket['body']['antivirus']);
        $this->assertFalse($bucket['body']['stripMetadata']);
        $bucketId = $bucket['body']['$id'];

        /**
         * Test create with Custom ID
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::custom('bucket1'),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertEquals('bucket1', $bucket['body']['$id']);

        /**
         * Test for FAILURE
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => '',
            'fileSecurity' => true,
        ]);
        $this->assertEquals(400, $bucket['headers']['status-code']);
    }

    public function testListBucket(): void
    {
        $data = $this->setupBucket();
        $id = $data['bucketId'] ?? '';

        // Create bucket1 for this test (may already exist from testCreateBucket in parallel runs)
        $bucket1Response = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::custom('bucket1'),
            'name' => 'Test Bucket 1',
            'fileSecurity' => true,
        ]);
        // Accept both 201 (created) and 409 (already exists from parallel test)
        $this->assertContains($bucket1Response['headers']['status-code'], [201, 409]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets',
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        // Find our bucket in the list (may not be first in parallel execution)
        $bucketIds = array_column($response['body']['buckets'], '$id');
        $this->assertContains($id, $bucketIds, 'Created bucket should exist in bucket list');
        // Find our bucket for name assertion
        $ourBucket = null;
        foreach ($response['body']['buckets'] as $bucket) {
            if ($bucket['$id'] === $id) {
                $ourBucket = $bucket;
                break;
            }
        }
        $this->assertNotNull($ourBucket);
        $this->assertEquals('Test Bucket', $ourBucket['name']);

        foreach ($response['body']['buckets'] as $bucket) {
            $this->assertArrayHasKey('totalSize', $bucket);
            $this->assertIsInt($bucket['totalSize']);

            /* always 0 because the stats worker runs hourly! */
            $this->assertGreaterThanOrEqual(0, $bucket['totalSize']);
        }

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['buckets']);

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        // With offset(1) and at least 2 buckets created, expect at least 1 result
        $this->assertGreaterThanOrEqual(1, count($response['body']['buckets']));

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('$id', ['bucket1'])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['buckets']);

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('fileSecurity', [true])->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        // We created 2 buckets with fileSecurity=true (setupBucket + bucket1)
        $this->assertGreaterThanOrEqual(2, count($response['body']['buckets']));

        $response = $this->client->call(Client::METHOD_GET, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $response['body']['buckets'][0]['$id']]))->toString(),
            ],
        ]);

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertNotEmpty($response['body']['buckets']);
        // In parallel execution, there may be more buckets after the cursor
        $this->assertGreaterThanOrEqual(1, count($response['body']['buckets']));
        // Find bucket1 by ID (may not be first in parallel execution)
        $bucketIds = array_column($response['body']['buckets'], '$id');
        $this->assertContains('bucket1', $bucketIds, 'bucket1 should exist in bucket list after cursor');
    }

    public function testGetBucket(): void
    {
        $data = $this->setupBucket();
        $id = $data['bucketId'] ?? '';
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets/' . $id,
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']);
        $this->assertEquals($id, $response['body']['$id']);
        $this->assertEquals('Test Bucket', $response['body']['name']);
        $this->assertArrayHasKey('totalSize', $response['body']);

        /**
         * Test for FAILURE
         */

        $response = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets/empty',
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        $this->assertEquals(404, $response['headers']['status-code']);

        $response = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets/id-is-really-long-id-is-really-long-id-is-really-long-id-is-really-long',
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        // UID validator always limits to 36 chars regardless of adapter, so validation catches this and returns 400
        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testUpdateBucket(): void
    {
        $data = $this->setupBucket();
        $id = $data['bucketId'] ?? '';
        /**
         * Test for SUCCESS
         */
        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Updated',
            'enabled' => false,
            'fileSecurity' => true,
        ]);
        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($bucket['body']['$createdAt']));
        $this->assertIsArray($bucket['body']['$permissions']);
        $this->assertIsArray($bucket['body']['allowedFileExtensions']);
        $this->assertEquals('Test Bucket Updated', $bucket['body']['name']);
        $this->assertEquals(false, $bucket['body']['enabled']);
        $this->assertEquals(true, $bucket['body']['encryption']);
        $this->assertEquals(true, $bucket['body']['antivirus']);
        $bucketId = $bucket['body']['$id'];
        /**
         * Test for FAILURE
         */
        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => '',
            'enabled' => 'false',
        ]);
        $this->assertEquals(400, $bucket['headers']['status-code']);
    }

    public function testUpdateBucketKeepsSettingsOnNull(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Null Update',
            'fileSecurity' => true,
            'enabled' => false,
            'maximumFileSize' => 1000000,
            'allowedFileExtensions' => ['png'],
            'compression' => Compression::GZIP,
            'encryption' => false,
            'antivirus' => false,
            'transformations' => false,
            'stripMetadata' => true,
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);

        // A rename that omits every setting keeps them all
        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucket['body']['$id'], $headers, [
            'name' => 'Test Bucket Renamed',
        ]);
        $this->assertSame(200, $bucket['headers']['status-code']);
        $this->assertSame('Test Bucket Renamed', $bucket['body']['name']);
        $this->assertTrue($bucket['body']['fileSecurity']);
        $this->assertFalse($bucket['body']['enabled']);
        $this->assertSame(1000000, $bucket['body']['maximumFileSize']);
        $this->assertSame(['png'], $bucket['body']['allowedFileExtensions']);
        $this->assertSame(Compression::GZIP, $bucket['body']['compression']);
        $this->assertFalse($bucket['body']['encryption']);
        $this->assertFalse($bucket['body']['antivirus']);
        $this->assertFalse($bucket['body']['transformations']);
        $this->assertTrue($bucket['body']['stripMetadata']);

        // An explicit null keeps the bucket's current value rather than resetting it to the param default
        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucket['body']['$id'], $headers, [
            'name' => 'Test Bucket Null Update',
            'fileSecurity' => null,
            'enabled' => null,
            'maximumFileSize' => null,
            'allowedFileExtensions' => null,
            'compression' => null,
            'encryption' => null,
            'antivirus' => null,
            'transformations' => null,
            'stripMetadata' => null,
        ]);
        $this->assertSame(200, $bucket['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucket['body']['$id'], $headers);
        $this->assertSame(200, $bucket['headers']['status-code']);
        $this->assertTrue($bucket['body']['fileSecurity']);
        $this->assertFalse($bucket['body']['enabled']);
        $this->assertSame(1000000, $bucket['body']['maximumFileSize']);
        $this->assertSame(['png'], $bucket['body']['allowedFileExtensions']);
        $this->assertSame(Compression::GZIP, $bucket['body']['compression']);
        $this->assertFalse($bucket['body']['encryption']);
        $this->assertFalse($bucket['body']['antivirus']);
        $this->assertFalse($bucket['body']['transformations']);
        $this->assertTrue($bucket['body']['stripMetadata']);

        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucket['body']['$id'], $headers);
    }

    public function testCreateBucketZeroFileSize(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for SUCCESS
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Zero File Size',
            'maximumFileSize' => 0,
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $this->assertSame(0, $bucket['body']['maximumFileSize']);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, [
            'content-type' => 'multipart/form-data',
        ]), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Zero File Size',
            'maximumFileSize' => 1000000,
        ]);
        $this->assertSame(200, $bucket['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Zero File Size',
            'maximumFileSize' => 0,
        ]);
        $this->assertSame(200, $bucket['headers']['status-code']);
        $this->assertSame(0, $bucket['body']['maximumFileSize']);

        /**
         * Test for FAILURE
         */
        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Zero File Size',
            'maximumFileSize' => -1,
        ]);
        $this->assertSame(400, $bucket['headers']['status-code']);

        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, $headers);
    }

    public function testUpdateBucketDescription(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $keyword = ID::unique();
        $newKeyword = ID::unique();

        /**
         * Test for SUCCESS
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => ID::unique(),
            'name' => 'Invoices',
            'description' => 'Customer invoices tagged ' . $keyword,
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertSame('Customer invoices tagged ' . $keyword, $bucket['body']['description']);

        $bucketId = $bucket['body']['$id'];

        $bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, $headers);

        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertSame('Customer invoices tagged ' . $keyword, $bucket['body']['description']);

        $buckets = $this->client->call(Client::METHOD_GET, '/storage/buckets', $headers, [
            'search' => $keyword,
        ]);

        $this->assertEquals(200, $buckets['headers']['status-code']);
        $this->assertCount(1, $buckets['body']['buckets']);
        $this->assertSame($bucketId, $buckets['body']['buckets'][0]['$id']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Invoices',
            'description' => 'Receipts tagged ' . $newKeyword,
        ]);

        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertSame('Receipts tagged ' . $newKeyword, $bucket['body']['description']);

        $buckets = $this->client->call(Client::METHOD_GET, '/storage/buckets', $headers, [
            'search' => $newKeyword,
        ]);

        $this->assertEquals(200, $buckets['headers']['status-code']);
        $this->assertCount(1, $buckets['body']['buckets']);
        $this->assertSame($bucketId, $buckets['body']['buckets'][0]['$id']);

        $buckets = $this->client->call(Client::METHOD_GET, '/storage/buckets', $headers, [
            'search' => $keyword,
        ]);

        $this->assertEquals(200, $buckets['headers']['status-code']);
        $this->assertCount(0, $buckets['body']['buckets']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Invoices',
        ]);

        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertSame('Receipts tagged ' . $newKeyword, $bucket['body']['description']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Invoices',
            'description' => '',
        ]);

        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertSame('', $bucket['body']['description']);

        $plain = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => ID::unique(),
            'name' => 'Plain',
        ]);

        $this->assertEquals(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => ID::unique(),
            'name' => 'Too long',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $bucket['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $bucket['body']['type']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId, $headers, [
            'name' => 'Invoices',
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertEquals(400, $bucket['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $bucket['body']['type']);

        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, $headers);
        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $plain['body']['$id'], $headers);
    }

    public function testDeleteBucket(): void
    {
        // Create a fresh bucket for deletion testing (not using cache since we delete it)
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Delete',
            'fileSecurity' => true,
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        $id = $bucket['body']['$id'];
        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(
            Client::METHOD_DELETE,
            '/storage/buckets/' . $id,
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        $this->assertEquals(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        $response = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets/' . $id,
            array_merge(
                [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ],
                $this->getHeaders()
            )
        );
        $this->assertEquals(404, $response['headers']['status-code']);
    }

    public function testDeleteBucketKeepsBucketsSharingItsPrefix(): void
    {
        $headers = array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $deletedId = Id::unique();
        $keptId = $deletedId . '2';
        $files = [];

        foreach ([$deletedId, $keptId] as $bucketId) {
            $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
                'content-type' => 'application/json',
            ], $headers), [
                'bucketId' => $bucketId,
                'name' => 'Prefix ' . $bucketId,
                'fileSecurity' => false,
            ]);
            $this->assertSame(201, $bucket['headers']['status-code']);

            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
            ], $headers), [
                'fileId' => Id::unique(),
                'file' => new CURLFile('data://text/plain;base64,' . \base64_encode('in ' . $bucketId), 'text/plain', 'file.txt'),
            ]);
            $this->assertSame(201, $file['headers']['status-code']);

            $files[$bucketId] = $file['body']['$id'];
        }

        $uploads = getDevice(APP_STORAGE_UPLOADS . '/app-' . $this->getProject()['$id']);
        $stored = fn (string $bucketId): array => $uploads->listFiles($uploads->getRoot() . '/' . $bucketId . '/', 10)->files;

        $this->assertNotEmpty($stored($deletedId), 'The file is not visible under ' . $uploads->getRoot() . '/' . $deletedId);
        $this->assertNotEmpty($stored($keptId), 'The file is not visible under ' . $uploads->getRoot() . '/' . $keptId);

        $response = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $deletedId, array_merge([
            'content-type' => 'application/json',
        ], $headers));
        $this->assertSame(204, $response['headers']['status-code']);

        $this->assertEventually(function () use ($stored, $deletedId): void {
            $this->assertSame([], $stored($deletedId));
        }, 60000, 500);

        $this->assertNotEmpty($stored($keptId), 'Deleting bucket ' . $deletedId . ' also deleted the files of bucket ' . $keptId);

        $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $keptId . '/files/' . $files[$keptId] . '/download', $headers);
        $this->assertSame(200, $download['headers']['status-code']);
        $this->assertSame('in ' . $keptId, $download['body']);
    }

    /**
     * Regression for chunked uploads under the antivirus size limit.
     *
     * Requires ClamAV (compose profile `antivirus`) and
     * `_APP_STORAGE_ANTIVIRUS=enabled`. File must be >5MB (chunked) and
     * ≤20MB (`APP_LIMIT_ANTIVIRUS`) so the last chunk triggers a scan.
     */
    #[Group('antivirus')]
    public function testCreateBucketFileChunkedUploadWithAntivirus(): void
    {
        if (System::getEnv('_APP_STORAGE_ANTIVIRUS', 'disabled') === 'disabled') {
            $this->markTestSkipped('Antivirus is disabled.');
        }

        $health = $this->client->call(Client::METHOD_GET, '/health/anti-virus', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $health['headers']['status-code']);
        $this->assertEquals('pass', $health['body']['status'], 'ClamAV must be reachable when antivirus is enabled.');

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Antivirus Chunked Upload Bucket',
            'fileSecurity' => true,
            'antivirus' => true,
            'permissions' => [
                Permission::create(Role::any()),
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        $source = __DIR__ . '/../../../resources/functions/large/blue.mp4';
        $totalSize = \filesize($source);
        $this->assertGreaterThan(5 * 1024 * 1024, $totalSize, 'Fixture must be large enough to chunk.');
        $this->assertLessThanOrEqual(20_000_000, $totalSize, 'Fixture must stay under APP_LIMIT_ANTIVIRUS.');

        $chunkSize = 5 * 1024 * 1024;
        $handle = \fopen($source, 'rb');
        $this->assertNotFalse($handle);

        $fileId = 'unique()';
        $mimeType = \mime_content_type($source);
        $counter = 0;
        $id = '';
        $file = null;
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        while (!\feof($handle)) {
            $curlFile = new CURLFile(
                'data://' . $mimeType . ';base64,' . \base64_encode(\fread($handle, $chunkSize)),
                $mimeType,
                'blue.mp4'
            );
            $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . \min(((($counter * $chunkSize) + $chunkSize) - 1), $totalSize - 1) . '/' . $totalSize;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }

            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', \array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => $curlFile,
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
            $counter++;
            $id = $file['body']['$id'] ?? $id;
        }
        \fclose($handle);

        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);
        $this->assertEquals('blue.mp4', $file['body']['name']);
        $this->assertEquals($totalSize, $file['body']['sizeOriginal']);
        $this->assertEquals($file['body']['chunksTotal'], $file['body']['chunksUploaded']);
        $this->assertNotEmpty($file['body']['mimeType']);
    }

    public function testStripMetadataOnUpload(): void
    {
        /**
         * Test for SUCCESS
         */
        $photo = $this->createTaggedPhoto(64, 48);
        $text = \tempnam(\sys_get_temp_dir(), 'strip-text-');
        \file_put_contents($text, 'GPSLatitude 37.7749 is just text here');

        $stripBucket = $this->createBucketForStripping(true);
        $keepBucket = $this->createBucketForStripping(false);

        $file = $this->uploadFile($stripBucket, new CURLFile($photo, 'image/jpeg', 'photo.jpg'));
        $this->assertSame(201, $file['headers']['status-code']);
        $this->assertLessThan(\filesize($photo), $file['body']['sizeOriginal']);

        $download = $this->downloadFile($stripBucket, $file['body']['$id']);
        $this->assertSame($file['body']['sizeOriginal'], \strlen($download));
        $tags = $this->readTags($download);
        foreach (['GPSLatitude', 'GPSLongitude', 'Make', 'Model', 'DateTimeOriginal', 'XMP', 'IPTC'] as $tag) {
            $this->assertArrayNotHasKey($tag, $tags, "{$tag} was not removed");
        }
        $this->assertSame('6', $tags['Orientation'] ?? null);

        // The format comes from the content, so a renamed photo can't keep its location.
        $file = $this->uploadFile($stripBucket, new CURLFile($photo, 'image/png', 'disguised.png'));
        $this->assertSame(201, $file['headers']['status-code']);
        $this->assertArrayNotHasKey('GPSLatitude', $this->readTags($this->downloadFile($stripBucket, $file['body']['$id'])));

        $file = $this->uploadFile($keepBucket, new CURLFile($photo, 'image/jpeg', 'photo.jpg'));
        $this->assertSame(201, $file['headers']['status-code']);
        $download = $this->downloadFile($keepBucket, $file['body']['$id']);
        $this->assertSame(\file_get_contents($photo), $download);
        $this->assertArrayHasKey('GPSLatitude', $this->readTags($download));

        $file = $this->uploadFile($stripBucket, new CURLFile($text, 'text/plain', 'notes.txt'));
        $this->assertSame(201, $file['headers']['status-code']);
        $this->assertSame(\file_get_contents($text), $this->downloadFile($stripBucket, $file['body']['$id']));

        \unlink($photo);
        \unlink($text);

        /**
         * Test for FAILURE
         */
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Strip Metadata Invalid',
            'stripMetadata' => 'invalid',
        ]);
        $this->assertSame(400, $bucket['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $bucket['body']['type']);

        $bucket = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $stripBucket, $headers, [
            'name' => 'Strip Metadata Invalid',
            'stripMetadata' => 'invalid',
        ]);
        $this->assertSame(400, $bucket['headers']['status-code']);
        $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $bucket['body']['type']);

        $bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $stripBucket, $headers);
        $this->assertSame(200, $bucket['headers']['status-code']);
        $this->assertTrue($bucket['body']['stripMetadata']);
    }

    public function testStripMetadataOnChunkedUpload(): void
    {
        /**
         * Test for SUCCESS
         */
        // Random noise compresses poorly, so this JPEG is large enough to upload in chunks.
        $photo = $this->createTaggedPhoto(1800, 1800, noise: true);
        $totalSize = \filesize($photo);
        $chunkSize = 5 * 1024 * 1024;
        $this->assertGreaterThan($chunkSize, $totalSize, 'Fixture must be large enough to chunk.');
        $this->assertLessThanOrEqual(APP_STORAGE_READ_BUFFER, $totalSize, 'Fixture must stay under the stripping size limit.');

        $bucketId = $this->createBucketForStripping(true);
        $handle = \fopen($photo, 'rb');
        $this->assertNotFalse($handle);

        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $fileId = Id::unique();
        $counter = 0;
        $id = '';
        $file = null;

        while (!\feof($handle)) {
            $chunk = \fread($handle, $chunkSize);
            if ($chunk === '' || $chunk === false) {
                break;
            }
            $start = $counter * $chunkSize;
            $headers['content-range'] = 'bytes ' . $start . '-' . ($start + \strlen($chunk) - 1) . '/' . $totalSize;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }

            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => new CURLFile('data://image/jpeg;base64,' . \base64_encode($chunk), 'image/jpeg', 'large.jpg'),
            ]);
            $counter++;
            $id = $file['body']['$id'] ?? $id;
        }
        \fclose($handle);

        $this->assertSame(201, $file['headers']['status-code']);
        $this->assertGreaterThan(1, $file['body']['chunksTotal']);
        $this->assertLessThan($totalSize, $file['body']['sizeOriginal']);

        $download = $this->downloadFile($bucketId, $file['body']['$id']);
        $this->assertSame($file['body']['sizeOriginal'], \strlen($download));
        $this->assertArrayNotHasKey('GPSLatitude', $this->readTags($download));

        \unlink($photo);
    }

    private function createBucketForStripping(bool $stripMetadata): string
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Strip Metadata ' . ($stripMetadata ? 'On' : 'Off'),
            'stripMetadata' => $stripMetadata,
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $this->assertSame($stripMetadata, $bucket['body']['stripMetadata']);

        return $bucket['body']['$id'];
    }

    private function uploadFile(string $bucketId, CURLFile $file): array
    {
        return $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => $file,
        ]);
    }

    private function downloadFile(string $bucketId, string $fileId): string
    {
        $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/download', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $download['headers']['status-code']);

        return $download['body'];
    }

    private function createTaggedPhoto(int $width, int $height, bool $noise = false): string
    {
        $path = \sys_get_temp_dir() . '/strip-photo-' . \uniqid() . '.jpg';

        $image = \imagecreatetruecolor($width, $height);
        $this->assertNotFalse($image);
        \imagefill($image, 0, 0, 0x87CEEB);
        if ($noise) {
            for ($y = 0; $y < $height; $y++) {
                for ($x = 0; $x < $width; $x++) {
                    \imagesetpixel($image, $x, $y, \mt_rand(0, 0xFFFFFF));
                }
            }
        }
        \ob_start();
        \imagejpeg($image, null, $noise ? 100 : -1);
        $photo = (string) \ob_get_clean();

        // tagged.jpg carries a location, camera, capture time, orientation, and XMP and IPTC creators.
        $metadata = '';
        foreach ($this->readSegments((string) \file_get_contents(__DIR__ . '/../../../resources/disk-a/tagged.jpg')) as [$marker, $segment]) {
            if ($marker === 0xE1 || $marker === 0xED) {
                $metadata .= "\xFF" . \chr($marker) . \pack('n', \strlen($segment) + 2) . $segment;
            }
        }
        // They go after the JFIF header, which is the first thing GD writes.
        $header = 4 + \unpack('n', $photo, 4)[1];
        \file_put_contents($path, \substr($photo, 0, $header) . $metadata . \substr($photo, $header));

        return $path;
    }

    /**
     * @return array<array{int, string}> The marker and contents of each JPEG segment before the image data
     */
    private function readSegments(string $jpeg): array
    {
        $segments = [];
        $offset = 2;
        while ($offset + 4 <= \strlen($jpeg) && $jpeg[$offset] === "\xFF" && $jpeg[$offset + 1] !== "\xDA") {
            $length = \unpack('n', $jpeg, $offset + 2)[1];
            $segments[] = [\ord($jpeg[$offset + 1]), \substr($jpeg, $offset + 4, $length - 2)];
            $offset += 2 + $length;
        }

        return $segments;
    }

    /**
     * @return array<string, string> The EXIF tags the tests look for by name, plus XMP and IPTC when those blocks are present.
     *                               A tag's value is read only when it is a number, as Orientation is.
     */
    private function readTags(string $contents): array
    {
        $tags = [];
        foreach ($this->readSegments($contents) as [$marker, $segment]) {
            if ($marker === 0xE1 && \str_starts_with($segment, 'http://ns.adobe.com/xap/1.0/')) {
                $tags['XMP'] = 'xmp';
            } elseif ($marker === 0xED && \str_contains($segment, "8BIM\x04\x04")) {
                $tags['IPTC'] = 'iptc';
            } elseif ($marker === 0xE1 && \str_starts_with($segment, "Exif\0\0")) {
                $tags += $this->readExif(\substr($segment, 6));
            }
        }

        return $tags;
    }

    /**
     * @return array<string, string>
     */
    private function readExif(string $tiff): array
    {
        [$short, $long] = $tiff[0] === 'I' ? ['v', 'V'] : ['n', 'N'];
        $names = [
            'main' => [0x010F => 'Make', 0x0110 => 'Model', 0x0112 => 'Orientation', 0x9003 => 'DateTimeOriginal'],
            'gps' => [0x0002 => 'GPSLatitude', 0x0004 => 'GPSLongitude'],
        ];

        $tags = [];
        // The first directory points to the Exif and GPS ones.
        $directories = [[\unpack($long, $tiff, 4)[1], 'main']];
        for ($i = 0; $i < \count($directories); $i++) {
            [$offset, $kind] = $directories[$i];
            $count = \unpack($short, $tiff, $offset)[1];
            for ($entry = $offset + 2; $entry < $offset + 2 + 12 * $count; $entry += 12) {
                $tag = \unpack($short, $tiff, $entry)[1];
                $isShort = \unpack($short, $tiff, $entry + 2)[1] === 3;
                $value = \unpack($isShort ? $short : $long, $tiff, $entry + 8)[1];

                if ($kind === 'main' && ($tag === 0x8769 || $tag === 0x8825)) {
                    $directories[] = [$value, $tag === 0x8825 ? 'gps' : 'main'];
                } elseif (isset($names[$kind][$tag])) {
                    $tags[$names[$kind][$tag]] = $isShort ? (string) $value : '';
                }
            }
        }

        return $tags;
    }

    public function testChunkedUploadRejectsChangedTotal(): void
    {
        $bucketId = $this->setupBucket()['bucketId'];

        $upload = function (string $range, string $body, ?string $resumeId = null) use ($bucketId): array {
            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => $range,
            ];

            if ($resumeId !== null) {
                $headers['x-appwrite-id'] = $resumeId;
            }

            return $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $resumeId ?? Id::unique(),
                'file' => new CURLFile('data://text/plain;base64,' . base64_encode($body), 'text/plain', 'chunk.txt'),
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
        };

        $chunkSize = 5 * 1024 * 1024;
        $totalSize = $chunkSize + 1024;

        $first = $upload('bytes 0-' . ($chunkSize - 1) . '/' . $totalSize, str_repeat('a', $chunkSize));
        $this->assertEquals(201, $first['headers']['status-code']);
        $fileId = $first['body']['$id'];

        /**
         * Test for FAILURE
         * The second chunk announces a different total than the first.
         */
        $second = $upload('bytes ' . $chunkSize . '-' . ($totalSize - 1) . '/' . ($totalSize + 1), str_repeat('b', 1024), $fileId);
        $this->assertEquals(400, $second['headers']['status-code']);
        $this->assertEquals('storage_invalid_content_range', $second['body']['type']);
    }

    public function testChunkedUploadRejectsShortChunk(): void
    {
        $bucketId = $this->setupBucket()['bucketId'];

        $upload = function (string $range, string $body, ?string $resumeId = null) use ($bucketId): array {
            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => $range,
            ];

            if ($resumeId !== null) {
                $headers['x-appwrite-id'] = $resumeId;
            }

            return $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $resumeId ?? Id::unique(),
                'file' => new CURLFile('data://text/plain;base64,' . base64_encode($body), 'text/plain', 'chunk.txt'),
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);
        };

        $chunkSize = 5 * 1024 * 1024;
        $totalSize = $chunkSize + 1024;

        $first = $upload('bytes 0-' . ($chunkSize - 1) . '/' . $totalSize, str_repeat('a', $chunkSize));
        $this->assertEquals(201, $first['headers']['status-code']);
        $fileId = $first['body']['$id'];

        /**
         * Test for FAILURE
         * The last chunk carries fewer bytes than its range announces.
         */
        $second = $upload('bytes ' . $chunkSize . '-' . ($totalSize - 1) . '/' . $totalSize, str_repeat('b', 10), $fileId);
        $this->assertEquals(400, $second['headers']['status-code']);
        $this->assertEquals('storage_invalid_content_range', $second['body']['type']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $file['headers']['status-code']);
    }

    public function testChunkedUploadRejectsRangePastLastChunk(): void
    {
        $bucketId = $this->setupBucket()['bucketId'];
        $fileId = Id::unique();
        $totalSize = 2 * 5 * 1024 * 1024;

        /**
         * Test for FAILURE
         * A range starting at the declared size names a third chunk of a two-chunk file.
         */
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes ' . $totalSize . '-' . $totalSize . '/' . $totalSize,
        ], $this->getHeaders()), [
            'fileId' => $fileId,
            'file' => new CURLFile('data://text/plain;base64,' . base64_encode('a'), 'text/plain', 'chunk.txt'),
        ]);
        $this->assertEquals(400, $file['headers']['status-code']);
        $this->assertEquals('storage_invalid_content_range', $file['body']['type']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $file['headers']['status-code']);

        // With a partial last chunk, the declared size still maps onto that chunk's index.
        $fileId = Id::unique();
        $totalSize = 5 * 1024 * 1024 + 1024;
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes ' . $totalSize . '-' . $totalSize . '/' . $totalSize,
        ], $this->getHeaders()), [
            'fileId' => $fileId,
            'file' => new CURLFile('data://text/plain;base64,' . base64_encode('a'), 'text/plain', 'chunk.txt'),
        ]);
        $this->assertEquals(400, $file['headers']['status-code']);
        $this->assertEquals('storage_invalid_content_range', $file['body']['type']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $file['headers']['status-code']);
    }

    public function testUpdateFileRejectsDisallowedExtension(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Extension Bucket',
            'allowedFileExtensions' => ['png'],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $fileId = $file['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'renamed.png',
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertEquals('renamed.png', $file['body']['name']);

        /**
         * Test for FAILURE
         */
        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'renamed.exe',
        ]);
        $this->assertEquals(400, $file['headers']['status-code']);
        $this->assertEquals('storage_file_type_unsupported', $file['body']['type']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals('renamed.png', $file['body']['name']);
    }

    public function testUpdateFileKeepsMetadataWrittenSinceTheFileWasRead(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Metadata Bucket',
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $fileId = $file['body']['$id'];

        // The API reads the file through the document cache. Another writer (the move of file keys onto the
        // project key, or a region whose cache purge has not arrived) changes the row underneath that copy.
        $this->withFactory(function ($factory) use ($bucketId, $fileId): void {
            $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
            $collection = 'bucket_' . $dbForProject->getDocument('buckets', $bucketId)->getSequence();

            // Warm the document cache the API reads through
            $dbForProject->getDocument($collection, $fileId);

            $raw = $dbForProject->skipFilters(fn () => $dbForProject->getDocument($collection, $fileId, forUpdate: true));
            $metadata = \json_decode((string) $raw->getAttribute('metadata'), true);
            $metadata['rewritten'] = 'elsewhere';
            $dbForProject->getAdapter()->updateDocument($dbForProject->getCollection($collection), $fileId, $raw->setAttribute('metadata', \json_encode($metadata)), true);
        });

        /**
         * Test for SUCCESS
         */
        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'renamed.png',
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertEquals('renamed.png', $file['body']['name']);

        // Assert outside the coroutine: a failure inside it crashes the test worker
        $stored = null;
        $this->withFactory(function ($factory) use ($bucketId, $fileId, &$stored): void {
            $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
            $collection = 'bucket_' . $dbForProject->getDocument('buckets', $bucketId)->getSequence();
            $stored = $dbForProject->getDocument($collection, $fileId, forUpdate: true);
        });

        $this->assertSame('renamed.png', $stored->getAttribute('name'));
        $this->assertSame('elsewhere', $stored->getAttribute('metadata')['rewritten'] ?? null, 'The update wrote back the metadata it had read');
    }

    public function testCreateFileRejectsDisallowedContent(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Content Bucket',
            'allowedFileExtensions' => ['png', 'jpg'],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/kitten-1.jpg'), 'image/png', 'kitten.png'),
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $fileId = Id::unique();
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => $fileId,
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/document.pdf'), 'image/png', 'document.png'),
        ]);
        $this->assertEquals(400, $file['headers']['status-code']);
        $this->assertEquals('storage_file_type_unsupported', $file['body']['type']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $file['headers']['status-code']);

        $binary = \tempnam(\sys_get_temp_dir(), 'binary');
        \file_put_contents($binary, \random_bytes(1024));
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile($binary, 'image/png', 'binary.png'),
        ]);
        \unlink($binary);
        $this->assertEquals(400, $file['headers']['status-code']);
        $this->assertEquals('storage_file_type_unsupported', $file['body']['type']);

        // A resent first chunk replaces the stored bytes along with the type checked against the bucket.
        $chunkSize = 5 * 1024 * 1024;
        $totalSize = $chunkSize + 1024;
        $png = \file_get_contents(realpath(__DIR__ . '/../../../resources/logo.png'));
        $pdf = \file_get_contents(realpath(__DIR__ . '/../../../resources/document.pdf'));
        $fileId = Id::unique();
        $upload = function (string $range, string $body) use ($bucketId, $fileId): array {
            $chunk = \tempnam(\sys_get_temp_dir(), 'chunk');
            \file_put_contents($chunk, $body);
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => $range,
                'x-appwrite-id' => $fileId,
            ], $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => new CURLFile($chunk, 'image/png', 'resent.png'),
            ]);
            \unlink($chunk);

            return $file;
        };

        $first = 'bytes 0-' . ($chunkSize - 1) . '/' . $totalSize;
        $file = $upload($first, \str_pad($pdf, $chunkSize, "\0"));
        $this->assertSame(201, $file['headers']['status-code']);
        $file = $upload($first, \str_pad($png, $chunkSize, "\0"));
        $this->assertSame(201, $file['headers']['status-code']);
        $file = $upload('bytes ' . $chunkSize . '-' . ($totalSize - 1) . '/' . $totalSize, \str_repeat("\0", 1024));
        $this->assertSame(201, $file['headers']['status-code']);
        $this->assertSame('image/png', $file['body']['mimeType']);

        $this->assertSame(\substr($png, 0, 8), \substr($this->downloadFile($bucketId, $fileId), 0, 8));
    }

    public function testIdleChunkedUploadDeletedByMaintenance(): void
    {
        $bucketId = $this->setupBucket()['bucketId'];
        $chunkSize = 5 * 1024 * 1024;
        $totalSize = $chunkSize + 1024;

        $upload = function (string $fileId) use ($bucketId, $chunkSize, $totalSize): array {
            return $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => 'bytes 0-' . ($chunkSize - 1) . '/' . $totalSize,
            ], $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => new CURLFile('data://text/plain;base64,' . base64_encode(str_repeat('a', $chunkSize)), 'text/plain', 'chunk.txt'),
            ]);
        };

        $idleId = Id::unique();
        $activeId = Id::unique();
        foreach ([$idleId, $activeId] as $fileId) {
            $file = $upload($fileId);
            $this->assertEquals(201, $file['headers']['status-code']);
            $this->assertEquals(1, $file['body']['chunksUploaded']);
        }

        $projectId = $this->getProject()['$id'];
        $pendingKey = 'uploads:pending:' . $projectId;
        $scannedKey = 'uploads:scanned:' . $projectId;

        $idle = function (string $fileId) use ($bucketId): void {
            $this->withFactory(function ($factory) use ($bucketId, $fileId): void {
                $dbForProject = $factory->project($factory->platform()->getDocument('projects', $this->getProject()['$id']));
                $bucket = $dbForProject->getDocument('buckets', $bucketId);

                $dbForProject->withPreserveDates(true, fn () => $dbForProject->updateDocument('bucket_' . $bucket->getSequence(), $fileId, new Document([
                    '$updatedAt' => DateTime::addSeconds(new \DateTime(), -APP_STORAGE_UPLOAD_RETENTION - 3600),
                ])));
            });
        };

        $maintain = function (string $fileId) use ($bucketId): void {
            $stdout = '';
            $stderr = '';
            $code = Console::execute((new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'), '', $stdout, $stderr);
            $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

            $this->assertEventually(function () use ($bucketId, $fileId) {
                $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()));
                $this->assertEquals(404, $file['headers']['status-code']);
            }, 30000, 1000);
        };

        // The upload tracked its bucket, and with the full scan already claimed only tracked buckets are checked.
        $this->withRedis(function (\Redis $redis) use ($bucketId, $pendingKey, $scannedKey): void {
            $this->assertContains($bucketId, $redis->sMembers($pendingKey));
            $redis->set($scannedKey, '1', ['ex' => APP_STORAGE_UPLOAD_RETENTION]);
        });
        $idle($idleId);
        $maintain($idleId);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $activeId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertEquals(1, $file['body']['chunksUploaded']);
        $this->withRedis(fn (\Redis $redis) => $this->assertContains($bucketId, $redis->sMembers($pendingKey), 'a bucket with an upload in progress stays tracked'));

        // A lost hint is caught by the full scan once its claim lapses.
        $this->withRedis(fn (\Redis $redis) => $redis->del($pendingKey, $scannedKey));
        $idle($activeId);
        $maintain($activeId);

        // The aborted upload starts over from its first chunk under the same ID.
        $file = $upload($idleId);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertEquals(1, $file['body']['chunksUploaded']);
    }

    /**
     * @param callable(\Redis): mixed $callback
     */
    private function withRedis(callable $callback): void
    {
        $run = function () use ($callback): void {
            global $register;
            $register->get('pools')->get('lock')->use($callback);
        };

        if (Coroutine::getCid() >= 0) {
            $run();
        } else {
            run($run);
        }
    }

    /**
     * @param callable(mixed): void $callback receives the server's database factory, untyped as an edition may register its own
     */
    private function withFactory(callable $callback): void
    {
        $run = function () use ($callback): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(fn () => $callback($factory));
        };

        if (Coroutine::getCid() >= 0) {
            $run();
        } else {
            run($run);
        }
    }

    public function testFilePushContentDisposition(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'bucketId' => Id::unique(),
            'name' => 'Push Filename',
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/script.svg'), 'image/svg+xml', 'café logo.svg'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);
        $fileId = $file['body']['$id'];

        $encoder = new JWT(System::getEnv('_APP_OPENSSL_KEY_V1'), 'HS256', 900, 0);
        $push = fn (array $claims): array => $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/push', [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'project' => $this->getProject()['$id'],
            'jwt' => $encoder->encode(\array_merge([
                'bucketId' => $bucketId,
                'fileId' => $fileId,
                'projectId' => $this->getProject()['$id'],
            ], $claims)),
        ]);

        /**
         * Test for SUCCESS
         */
        foreach ([[], ['disposition' => 'inline'], ['disposition' => 'other']] as $claims) {
            $response = $push($claims);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame('attachment; filename="caf_ logo.svg"; filename*=UTF-8\'\'' . \rawurlencode('café logo.svg'), $response['headers']['content-disposition']);
            $this->assertSame("script-src 'none';", $response['headers']['content-security-policy']);
        }

        /**
         * Test for FAILURE
         */
        $response = $push(['fileId' => 'other']);
        $this->assertSame(401, $response['headers']['status-code']);
    }
}
