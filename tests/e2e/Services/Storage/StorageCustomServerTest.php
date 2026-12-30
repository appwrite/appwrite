<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Storage;

use Appwrite\Event\Event;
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
     * ≤20MB (Storage's scan limit) so the last chunk triggers a scan.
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
        $this->assertLessThanOrEqual(20_000_000, $totalSize, 'Fixture must stay under the antivirus scan limit.');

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

    private const PART_SIZE = 5 * 1024 * 1024;

    // Past APP_STORAGE_READ_BUFFER (20MB) so downloads stream, within the 30MB default bucket limit and Cloud's 50MB Free plan limit.
    private const STREAMED_FILE_SIZE = 25 * 1024 * 1024;

    #[Group('s3')]
    public function testCreateMultipartUpload(): void
    {
        $bucketId = $this->setupS3Bucket();
        $key = 'multipart/' . Id::unique() . '.txt';
        // One part below the 5 MiB minimum S3 sets for every part but the last.
        $body = \str_repeat('appwrite', 128);

        /**
         * Test for SUCCESS
         */
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $body);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertSame('"' . \md5(\hex2bin($etag)) . '-1"', (string) \simplexml_load_string($complete['body'])->ETag);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame($body, $object['body']);

        /**
         * Test for FAILURE
         */
        // A completed upload is gone.
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);

        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $body);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => \md5('other')]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [2 => $etag]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);
    }

    #[Group('s3')]
    public function testCreateMultipartUploadWithPartSubset(): void
    {
        $bucketId = $this->setupS3Bucket();
        $key = 'multipart/' . Id::unique() . '.txt';
        $parts = [
            1 => \str_repeat('a', self::PART_SIZE),
            2 => \str_repeat('b', 1024),
            3 => \str_repeat('c', 1024),
        ];

        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etags = [];
        foreach ($parts as $partNumber => $part) {
            $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, $part);
        }

        // S3 completes with the parts the request names, not every part uploaded.
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etags[1], 2 => $etags[2]]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertSame('"' . \md5(\hex2bin($etags[1]) . \hex2bin($etags[2])) . '-2"', (string) \simplexml_load_string($complete['body'])->ETag);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame(self::PART_SIZE + 1024, \strlen($object['body']));
        $this->assertSame($parts[1] . $parts[2], $object['body']);
    }

    #[Group('s3')]
    public function testGetObjectContentHeaders(): void
    {
        $bucketId = $this->setupS3Bucket();

        foreach ([
            ['source' => 'script.svg', 'mimeType' => 'image/svg+xml', 'name' => Id::unique() . '.svg'],
            ['source' => 'page.html', 'mimeType' => 'text/html', 'name' => Id::unique() . '.html'],
        ] as $case) {
            $this->uploadS3File($bucketId, $case['source'], $case['mimeType'], $case['name']);
            $path = '/' . $bucketId . '/' . $case['name'];

            /**
             * Test for SUCCESS
             */
            $object = $this->call(Client::METHOD_GET, $path);
            $this->assertSame(200, $object['headers']['status-code'], $case['name']);
            $this->assertSame($case['mimeType'], $object['headers']['content-type'], $case['name']);
            $this->assertSame("script-src 'none';", $object['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $object['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $object['headers']['content-disposition'], $case['name']);
            $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/' . $case['source'])), $object['body'], $case['name']);

            $cached = $this->call(Client::METHOD_GET, $path, headers: [
                'if-none-match' => $object['headers']['etag'],
            ]);
            $this->assertSame(304, $cached['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $cached['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $cached['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $cached['headers']['content-disposition'], $case['name']);
            $this->assertSame($object['headers']['etag'], $cached['headers']['etag'], $case['name']);

            $range = $this->call(Client::METHOD_GET, $path, headers: ['range' => 'bytes=0-10']);
            $this->assertSame(206, $range['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $range['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $range['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $range['headers']['content-disposition'], $case['name']);
            $this->assertArrayHasKey('etag', $range['headers'], $case['name']);

            $head = $this->call(Client::METHOD_HEAD, $path);
            $this->assertSame(200, $head['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $head['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $head['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $head['headers']['content-disposition'], $case['name']);
            $size = (string) \strlen($object['body']);
            $this->assertSame($size, $head['headers']['content-length'], $case['name']);

            // A proxy may forward HeadObject as a GET: the response has no body, so it
            // must not declare the object's length, and completes instead of stalling.
            $headOverGet = $this->call(Client::METHOD_GET, $path, ['x-id' => 'HeadObject']);
            $this->assertSame(200, $headOverGet['headers']['status-code'], $case['name']);
            $this->assertSame('', $headOverGet['body'], $case['name']);
            $this->assertSame('0', $headOverGet['headers']['content-length'] ?? '0', $case['name']);
            $this->assertSame($size, $headOverGet['headers']['x-amz-meta-content-length'], $case['name']);
            $this->assertSame($object['headers']['etag'], $headOverGet['headers']['etag'], $case['name']);
            $this->assertStringContainsStringIgnoringCase('x-amz-meta-content-length', $headOverGet['headers']['access-control-expose-headers'] ?? '', $case['name']);

            $override = $this->call(Client::METHOD_GET, $path, [
                'response-content-type' => 'text/html',
                'response-content-disposition' => 'inline',
            ]);
            $this->assertSame(200, $override['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $override['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $override['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $override['headers']['content-disposition'], $case['name']);
        }

        $svgName = Id::unique() . '.svg';
        $this->uploadS3File($bucketId, 'script.svg', 'image/svg+xml', $svgName);
        $copied = Id::unique() . '.svg';
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $copied, headers: [
            'x-amz-copy-source' => $bucketId . '/' . $svgName,
            'x-amz-metadata-directive' => 'REPLACE',
            'content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copiedObject = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $copied);
        $this->assertSame(200, $copiedObject['headers']['status-code']);
        $this->assertStringStartsWith('attachment;', $copiedObject['headers']['content-disposition']);

        $pngName = Id::unique() . '.png';
        $this->uploadS3File($bucketId, 'logo.png', 'image/png', $pngName);
        $png = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $pngName, [
            'response-content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $png['headers']['status-code']);
        $this->assertSame('image/png', $png['headers']['content-type']);
        $this->assertSame("script-src 'none';", $png['headers']['content-security-policy']);
        $this->assertSame('nosniff', $png['headers']['x-content-type-options']);
        $this->assertStringStartsWith('inline', $png['headers']['content-disposition']);

        $pngOverride = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $pngName, [
            'response-content-type' => 'application/xhtml+xml',
            'response-content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $pngOverride['headers']['status-code']);
        $this->assertSame("script-src 'none';", $pngOverride['headers']['content-security-policy']);
        $this->assertSame('nosniff', $pngOverride['headers']['x-content-type-options']);
        $this->assertStringStartsWith('attachment;', $pngOverride['headers']['content-disposition']);

        $quotedKey = Id::unique() . '.svg';
        $quotedName = 'café;"name.svg';
        $uploaded = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/script.svg'), 'image/svg+xml', $quotedKey),
        ]);
        $this->assertSame(201, $uploaded['headers']['status-code'], \json_encode($uploaded['body']));

        $renamed = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['body']['$id'], \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => $quotedName,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame($quotedName, $renamed['body']['name']);

        $quoted = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['body']['$id'] . '/view', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $quoted['headers']['status-code']);
        $disposition = (string) $quoted['headers']['content-disposition'];
        $this->assertStringStartsWith('attachment;', $disposition);
        $this->assertStringContainsString('filename="caf_name.svg"', $disposition);
        $this->assertStringContainsString("filename*=UTF-8''" . \rawurlencode($quotedName), $disposition);
    }

    public function testPutObjectServerSideEncryptionNotReported(): void
    {
        $bucketId = $this->setupS3Bucket();
        $encryption = ['x-amz-server-side-encryption' => 'AES256'];

        /**
         * Test for SUCCESS
         */
        $key = Id::unique() . '.txt';
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'appwrite', headers: $encryption);
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $put['headers']);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame('appwrite', $object['body']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $object['headers']);

        $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $head['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $head['headers']);

        $copied = Id::unique() . '.txt';
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $copied, headers: \array_merge($encryption, [
            'x-amz-copy-source' => $bucketId . '/' . $key,
            'x-amz-metadata-directive' => 'REPLACE',
        ]));
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copiedObject = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $copied);
        $this->assertSame(200, $copiedObject['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $copiedObject['headers']);

        $multipartKey = 'multipart/' . Id::unique() . '.txt';
        $uploadId = $this->createMultipartUpload($bucketId, $multipartKey, $encryption);
        $etag = $this->uploadPart($bucketId, $multipartKey, $uploadId, 1, 'appwrite');
        $complete = $this->completeMultipartUpload($bucketId, $multipartKey, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

        $multipartObject = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $multipartKey);
        $this->assertSame(200, $multipartObject['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $multipartObject['headers']);
    }

    public function testPutObjectControlCharacterKey(): void
    {
        $bucketId = $this->setupS3Bucket();

        /**
         * Test for SUCCESS
         */
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . Id::unique() . '%20%22name%22.txt', body: 'appwrite');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        /**
         * Test for FAILURE
         */
        foreach (['%0A', '%0D%0A', '%00', '%7F'] as $control) {
            $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . Id::unique() . $control . '.txt', body: 'appwrite');
            $this->assertSame(400, $put['headers']['status-code'], $control);
        }
    }

    #[Group('s3')]
    public function testCreateBucketRefusesPathSegments(): void
    {
        // The bucket ID is a segment of every object's storage path, so these would write outside the project's directory.
        foreach (['..', '....', '..\\..\\builds'] as $bucketId) {
            $encoded = \rawurlencode($bucketId);

            $create = $this->call(Client::METHOD_PUT, '/' . $encoded . '%2F');
            $this->assertSame(400, $create['headers']['status-code'], $bucketId . ': ' . $create['body']);

            $put = $this->call(Client::METHOD_PUT, '/' . $encoded . '%2Fescaped.bin', body: 'appwrite');
            $this->assertSame(404, $put['headers']['status-code'], $bucketId . ': ' . $put['body']);

            $buckets = $this->call(Client::METHOD_GET, '');
            $this->assertSame(200, $buckets['headers']['status-code'], $buckets['body']);
            $this->assertStringNotContainsString('<Name>' . $bucketId . '</Name>', (string) $buckets['body']);
        }
    }

    #[Group('s3')]
    public function testCreateBucketGetsTheSamePerFileLimitAsREST(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        // The REST endpoint's default is the plan's per-file limit, or the platform's without a plan
        $rest = $this->setupS3Bucket();
        $restBucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $rest, $headers);
        $this->assertSame(200, $restBucket['headers']['status-code']);

        $bucketId = Id::unique();
        $create = $this->call(Client::METHOD_PUT, '/' . $bucketId);
        $this->assertSame(200, $create['headers']['status-code'], (string) $create['body']);

        $s3Bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, $headers);
        $this->assertSame(200, $s3Bucket['headers']['status-code']);
        $this->assertSame($restBucket['body']['maximumFileSize'], $s3Bucket['body']['maximumFileSize']);
    }

    #[Group('s3')]
    public function testXmlFile(): void
    {
        $bucketId = $this->setupS3Bucket();
        $content = \file_get_contents(\realpath(__DIR__ . '/../../../resources/feed.xml'));
        $uploaded = '/' . $bucketId . '/' . Id::unique() . '.xml';
        $copied = '/' . $bucketId . '/' . Id::unique() . '.xml';

        /**
         * Test for SUCCESS
         */
        $this->uploadS3File($bucketId, 'feed.xml', 'text/xml', \basename($uploaded));

        $copy = $this->call(Client::METHOD_PUT, $copied, headers: ['x-amz-copy-source' => \ltrim($uploaded, '/')]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $files['headers']['status-code']);
        $this->assertCount(2, $files['body']['files']);

        foreach ($files['body']['files'] as $file) {
            $this->assertSame(\strlen($content), $file['sizeOriginal'], $file['name']);

            foreach (['view', 'download'] as $action) {
                $read = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['$id'] . '/' . $action, \array_merge([
                    'x-appwrite-project' => $this->getProject()['$id'],
                ], $this->getHeaders()), decode: false);
                $this->assertSame(200, $read['headers']['status-code'], $file['name'] . ' ' . $action);
                $this->assertSame($content, $read['body'], $file['name'] . ' ' . $action);
            }
        }

        foreach ([$uploaded, $copied] as $path) {
            $delete = $this->call(Client::METHOD_DELETE, $path);
            $this->assertSame(204, $delete['headers']['status-code'], $delete['body']);

            $missing = $this->call(Client::METHOD_HEAD, $path);
            $this->assertSame(404, $missing['headers']['status-code'], $path);
        }
    }

    #[Group('s3')]
    public function testCopyObjectRequiresSignedCopySource(): void
    {
        $bucketId = $this->setupS3Bucket();
        $source = Id::unique() . '.png';
        $this->uploadS3File($bucketId, 'logo.png', 'image/png', $source);
        $destination = '/' . $bucketId . '/' . Id::unique() . '.png';

        /**
         * Test for FAILURE
         */
        $unsigned = $this->call(Client::METHOD_PUT, $destination, unsignedHeaders: [
            'x-amz-copy-source' => $bucketId . '/' . $source,
        ]);
        $this->assertSame(403, $unsigned['headers']['status-code'], $unsigned['body']);
        $this->assertStringContainsString('<Code>AccessDenied</Code>', (string) $unsigned['body']);

        $missing = $this->call(Client::METHOD_GET, $destination);
        $this->assertSame(404, $missing['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $copy = $this->call(Client::METHOD_PUT, $destination, headers: [
            'x-amz-copy-source' => $bucketId . '/' . $source,
        ]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copied = $this->call(Client::METHOD_GET, $destination);
        $this->assertSame(200, $copied['headers']['status-code']);
        $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/logo.png')), $copied['body']);
    }

    #[Group('s3')]
    public function testUploadPartLimits(): void
    {
        $bucketId = $this->setupS3Bucket(['maximumFileSize' => 1024]);
        $key = 'limits/' . Id::unique() . '.txt';
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $part = \str_repeat('a', 600);

        /**
         * Test for SUCCESS
         */
        $this->uploadPart($bucketId, $key, $uploadId, 1, $part);
        // Retrying a part does not count its earlier size twice.
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $part);

        /**
         * Test for FAILURE
         */
        $tooLarge = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '3', 'uploadId' => $uploadId], \str_repeat('a', 1025));
        $this->assertSame(400, $tooLarge['headers']['status-code'], $tooLarge['body']);

        $replaced = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '1', 'uploadId' => $uploadId], \str_repeat('b', 600));
        $this->assertSame(400, $replaced['headers']['status-code'], $replaced['body']);

        $cumulative = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '2', 'uploadId' => $uploadId], $part);
        $this->assertSame(400, $cumulative['headers']['status-code'], $cumulative['body']);

        foreach (['0', '10001'] as $partNumber) {
            $outOfRange = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => $partNumber, 'uploadId' => $uploadId], 'a');
            $this->assertSame(400, $outOfRange['headers']['status-code'], $partNumber);
        }

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame($part, $object['body']);
    }

    #[Group('s3')]
    public function testUploadPartInheritedLimit(): void
    {
        // A bucket set to 0 inherits the server's per-file limit instead of taking writes of any size
        $bucketId = $this->setupS3Bucket(['maximumFileSize' => 0]);
        $key = 'limits/' . Id::unique() . '.bin';
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $part = \str_repeat('a', self::PART_SIZE);
        $parts = \intdiv((int) System::getEnv('_APP_STORAGE_LIMIT', '0'), self::PART_SIZE);

        try {
            /**
             * Test for SUCCESS
             */
            for ($partNumber = 1; $partNumber <= $parts; $partNumber++) {
                $this->uploadPart($bucketId, $key, $uploadId, $partNumber, $part);
            }

            /**
             * Test for FAILURE
             */
            $tooLarge = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => (string) ($parts + 1), 'uploadId' => $uploadId], $part);
            $this->assertSame(400, $tooLarge['headers']['status-code'], $tooLarge['body']);
        } finally {
            // The parts fill the server limit, so drop them instead of leaving them to expire
            $abort = $this->call(Client::METHOD_DELETE, '/' . $bucketId . '/' . $key, ['uploadId' => $uploadId]);
            $this->assertSame(204, $abort['headers']['status-code'], $abort['body']);
        }
    }

    public function testPutObjectRejectsDisallowedContent(): void
    {
        $bucketId = $this->setupS3Bucket(['allowedFileExtensions' => ['png']]);
        $png = \file_get_contents(__DIR__ . '/../../../resources/logo.png');
        $pdf = \file_get_contents(__DIR__ . '/../../../resources/document.pdf');

        /**
         * Test for SUCCESS
         */
        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/logo.png', body: $png, headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $object['headers']['status-code'], $object['body']);

        /**
         * Test for FAILURE
         */
        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/document.png', body: $pdf, headers: ['content-type' => 'image/png']);
        $this->assertSame(400, $object['headers']['status-code'], $object['body']);

        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/binary.png', body: \random_bytes(1024), headers: ['content-type' => 'image/png']);
        $this->assertSame(400, $object['headers']['status-code'], $object['body']);

        // Part 1 decides the type, even when it arrives after another part.
        $uploadId = $this->createMultipartUpload($bucketId, 'multipart.png', ['content-type' => 'image/png']);
        $this->uploadPart($bucketId, 'multipart.png', $uploadId, 2, $png);
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/multipart.png', ['partNumber' => '1', 'uploadId' => $uploadId], \str_pad($pdf, self::PART_SIZE));
        $this->assertSame(400, $part['headers']['status-code'], $part['body']);
    }

    public function testObjectKeysAreExact(): void
    {
        $bucketId = $this->setupS3Bucket();
        $folder = Id::unique();
        $lower = '/' . $bucketId . '/' . $folder . '/report.txt';
        $upper = '/' . $bucketId . '/' . $folder . '/REPORT.txt';
        $accented = '/' . $bucketId . '/' . $folder . '/r%C3%A9port.txt';

        $put = $this->call(Client::METHOD_PUT, $lower, body: 'lower');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        // A key differing only by case or accent is another object, not the stored one
        foreach ([$upper, $accented] as $variant) {
            $get = $this->call(Client::METHOD_GET, $variant);
            $this->assertSame(404, $get['headers']['status-code'], $variant);
        }

        $put = $this->call(Client::METHOD_PUT, $upper, body: 'upper');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        $get = $this->call(Client::METHOD_GET, $lower);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('lower', $get['body']);

        $get = $this->call(Client::METHOD_GET, $upper);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('upper', $get['body']);

        $delete = $this->call(Client::METHOD_DELETE, $upper);
        $this->assertSame(204, $delete['headers']['status-code'], $delete['body']);

        $get = $this->call(Client::METHOD_GET, $lower);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('lower', $get['body']);

        $get = $this->call(Client::METHOD_GET, $upper);
        $this->assertSame(404, $get['headers']['status-code']);
    }

    public function testListObjectsWithDuplicateNames(): void
    {
        $bucketId = $this->setupS3Bucket();
        $name = Id::unique() . '.png';
        $other = Id::unique() . '.png';
        $this->uploadS3File($bucketId, 'logo.png', 'image/png', $name);
        $this->uploadS3File($bucketId, 'logo.png', 'image/png', $name);
        $this->uploadS3File($bucketId, 'logo.png', 'image/png', $other);

        foreach ([['list-type' => '2'], []] as $query) {
            $list = $this->call(Client::METHOD_GET, '/' . $bucketId, $query);
            $this->assertSame(200, $list['headers']['status-code'], $list['body']);

            $keys = [];
            foreach (\simplexml_load_string($list['body'])->Contents as $contents) {
                $keys[] = (string) $contents->Key;
            }
            \sort($keys);
            $expected = [$name, $other];
            \sort($expected);
            $this->assertSame($expected, $keys);
        }

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $name);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/logo.png')), $object['body']);

        $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $name);
        $this->assertSame(200, $head['headers']['status-code']);
    }

    public function testS3OverwritePathsInvalidatePreviewCache(): void
    {
        $bucketId = $this->setupS3Bucket();

        // Create through the Storage API so the test holds the file id; the S3 gateway addresses
        // the object by name, so a later write to the same key overwrites this same file.
        $key = Id::unique() . '.png';
        $created = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', $key),
        ]);
        $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']));
        $fileId = $created['body']['$id'];

        $baseline = $this->fetchPreview($bucketId, $fileId);
        $this->assertSame(200, $baseline['headers']['status-code']);
        $this->assertNotEmpty($baseline['body']);

        // Each overwrite path keeps the file id but changes the bytes, so /preview must stop serving
        // the cached rendering. A fresh preview is re-primed as the baseline before the next path.

        // 1) Plain PutObject overwrite.
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/logo-after.png')), headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $baseline = $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline['body']);

        // 2) CopyObject overwrite (copies a different image onto the same key).
        $sourceKey = Id::unique() . '.png';
        $source = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $sourceKey, body: (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/initials.png')), headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $source['headers']['status-code'], $source['body']);
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, headers: ['x-amz-copy-source' => '/' . $bucketId . '/' . $sourceKey]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);
        $baseline = $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline);

        // 3) Multipart-complete overwrite. The part is sent as image/png so the client passes the
        // bytes through unmodified (otherwise it would mangle them and break the per-part ETag).
        $partBody = (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/file.png'));
        $uploadId = $this->createMultipartUpload($bucketId, $key, ['content-type' => 'image/png']);
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '1', 'uploadId' => $uploadId], $partBody, ['content-type' => 'image/png']);
        $this->assertSame(200, $part['headers']['status-code'], $part['body']);
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => \md5($partBody)]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline);
    }

    /**
     * @return array<string, mixed>
     */
    private function fetchPreview(string $bucketId, string $fileId): array
    {
        return $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['width' => 64]);
    }

    /**
     * Assert the preview stops matching $previousBody once the overwrite's cache purge runs
     * (it runs on the deletes worker, hence eventually), and return the new rendering.
     */
    private function assertPreviewEventuallyChanges(string $bucketId, string $fileId, string $previousBody): string
    {
        $current = $previousBody;
        $this->assertEventually(function () use ($bucketId, $fileId, $previousBody, &$current): void {
            $preview = $this->fetchPreview($bucketId, $fileId);
            $this->assertSame(200, $preview['headers']['status-code']);
            $this->assertNotSame($previousBody, $preview['body']);
            $current = $preview['body'];
        }, 20000, 500);

        return $current;
    }

    #[Group('antivirus')]
    #[Group('s3')]
    public function testWriteAntivirusBucket(): void
    {
        $bucketId = $this->setupS3Bucket(['antivirus' => true]);
        $key = Id::unique() . '.txt';
        $scanned = System::getEnv('_APP_STORAGE_ANTIVIRUS', 'disabled') === 'enabled'
            && \strtolower(System::getEnv('_APP_STORAGE_DEVICE', 'local')) === 'local';

        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'appwrite');
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [
            1 => $this->uploadPart($bucketId, $key, $uploadId, 1, 'appwrite'),
        ]);

        if ($scanned) {
            /**
             * Test for FAILURE
             */
            $this->assertSame(400, $put['headers']['status-code'], $put['body']);
            $this->assertSame(400, $complete['headers']['status-code'], $complete['body']);

            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame(404, $object['headers']['status-code']);

            /**
             * Test for SUCCESS - files above the scan limit are not scanned by the REST upload either
             */
            $key = Id::unique() . '.bin';
            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etags = [];
            for ($partNumber = 1; $partNumber * self::PART_SIZE <= self::STREAMED_FILE_SIZE; $partNumber++) {
                $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, \str_repeat('a', self::PART_SIZE));
            }
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, $etags);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

            $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $key);
            $this->assertSame(200, $head['headers']['status-code']);
            return;
        }

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
    }

    #[Group('s3')]
    public function testNativeReadDuringOverwrite(): void
    {
        $bucketId = $this->setupS3Bucket();
        $key = 'native-stream.bin';
        $body = \str_repeat('a', self::STREAMED_FILE_SIZE);
        $replacement = 'replacement';

        foreach (['view', 'download'] as $endpoint) {
            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etags = [];
            for ($offset = 0; $offset < \strlen($body); $offset += self::PART_SIZE) {
                $partNumber = \count($etags) + 1;
                $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, \substr($body, $offset, self::PART_SIZE));
            }
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, $etags);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
            $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files', \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertSame(200, $files['headers']['status-code']);
            $this->assertCount(1, $files['body']['files']);
            $fileId = $files['body']['files'][0]['$id'];
            $path = '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/' . $endpoint;

            $hash = \hash_init('sha256');
            $bytes = 0;
            $overwrite = null;
            $download = \curl_init($this->client->getEndpoint() . $path);
            \curl_setopt_array($download, [
                CURLOPT_HTTPHEADER => [
                    'X-Appwrite-Project: ' . $this->getProject()['$id'],
                    'X-Appwrite-Key: ' . $this->getProject()['apiKey'],
                    'Accept-Encoding: identity',
                ],
                CURLOPT_TIMEOUT => 60,
                CURLOPT_WRITEFUNCTION => function ($handle, string $chunk) use ($bucketId, $key, $replacement, $hash, &$bytes, &$overwrite): int {
                    \hash_update($hash, $chunk);
                    $bytes += \strlen($chunk);
                    if ($overwrite === null) {
                        // Stop consuming the response while the writer commits. A range-per-chunk
                        // reader loses its old path here; one backend GET retains the original bytes.
                        $overwrite = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: $replacement);
                    }
                    return \strlen($chunk);
                },
            ]);
            try {
                $result = \curl_exec($download);
                $error = \curl_error($download);
                $status = \curl_getinfo($download, CURLINFO_RESPONSE_CODE);
            } finally {
                \curl_close($download);
            }
            $this->assertNotNull($overwrite);
            $this->assertSame(200, $overwrite['headers']['status-code'], $overwrite['body']);
            $this->assertNotFalse($result, $error);
            $this->assertSame(200, $status);
            $this->assertSame(\strlen($body), $bytes);
            $this->assertSame(\hash('sha256', $body), \hash_final($hash));
            $next = $this->client->call(Client::METHOD_GET, $path, \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), decode: false);
            $this->assertSame(200, $next['headers']['status-code']);
            $this->assertSame($replacement, $next['body']);
        }
    }

    /**
     * Breaks the deletes queue for the whole stack, so it runs in the queue lane where no other test's jobs are in flight.
     */
    #[Group('queueRetry')]
    public function testOverwriteWithoutDeletesQueue(): void
    {
        $bucketId = $this->setupS3Bucket();
        $key = 'outage/' . Id::unique() . '.txt';
        $uploads = getDevice(APP_STORAGE_UPLOADS . '/app-' . $this->getProject()['$id']);
        $stored = fn (): array => \array_map(
            fn ($file): string => $file->path,
            $uploads->listFiles($uploads->getRoot() . '/' . $bucketId . '/', 10)->files
        );

        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'original');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertCount(1, $stored());

        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));
        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $user = System::getEnv('_APP_REDIS_USER', '');
            $redis->auth($user !== '' ? [$user, $password] : $password);
        }
        $queue = 'utopia-queue.queue.' . System::getEnv('_APP_DELETE_QUEUE_NAME', Event::DELETE_QUEUE_NAME);
        $backup = $queue . '.outage.' . Id::unique();
        $moved = $redis->exists($queue) && $redis->rename($queue, $backup);
        // A string at the list key fails every push to the queue with WRONGTYPE.
        $redis->set($queue, 'outage');

        try {
            /**
             * Test for SUCCESS
             */
            $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'replacement');
            $this->assertSame(200, $put['headers']['status-code'], $put['body']);
            $this->assertCount(1, $stored(), 'PutObject left the replaced version in storage: ' . \implode(', ', $stored()));
            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame('replacement', $object['body']);

            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, 'multipart');
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
            $this->assertCount(1, $stored(), 'CompleteMultipartUpload left the replaced version in storage: ' . \implode(', ', $stored()));
            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame('multipart', $object['body']);
        } finally {
            $redis->del($queue);
            if ($moved) {
                $redis->rename($backup, $queue);
            }
            $redis->close();
        }
    }

    #[Group('s3')]
    public function testDeleteObjects(): void
    {
        $bucketId = $this->setupS3Bucket();
        $id = Id::unique();
        $plainKey = 'report-' . $id . '.txt';
        $spacedKey = ' ' . $plainKey;
        $aposKey = "user's-" . $id . '.txt';
        $namespacedKey = 'notes-' . $id . '.txt';

        $plainPath = '/' . $bucketId . '/' . $plainKey;
        $spacedPath = '/' . $bucketId . '/' . \rawurlencode($spacedKey);
        $aposPath = '/' . $bucketId . '/' . \rawurlencode($aposKey);
        $namespacedPath = '/' . $bucketId . '/' . $namespacedKey;

        foreach ([
            [$plainPath, 'plain'],
            [$spacedPath, 'spaced'],
            [$aposPath, 'apos'],
            [$namespacedPath, 'namespaced'],
        ] as [$path, $content]) {
            $put = $this->call(Client::METHOD_PUT, $path, body: $content);
            $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        }

        /**
         * Test for SUCCESS
         */
        $body = '<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<Object><Key>' . $spacedKey . '</Key></Object>'
            . '<Object><Key>user&apos;s-' . $id . '.txt</Key></Object>'
            . '</Delete>';
        $delete = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], $body);
        $this->assertSame(200, $delete['headers']['status-code'], $delete['body']);

        $xml = \simplexml_load_string($delete['body']);
        $this->assertNotFalse($xml);
        $deletedKeys = [];
        foreach ($xml->Deleted as $entry) {
            $deletedKeys[] = (string) $entry->Key;
        }
        $this->assertSame([$spacedKey, $aposKey], $deletedKeys);

        $spacedAfter = $this->call(Client::METHOD_GET, $spacedPath);
        $this->assertSame(404, $spacedAfter['headers']['status-code']);

        $aposAfter = $this->call(Client::METHOD_GET, $aposPath);
        $this->assertSame(404, $aposAfter['headers']['status-code']);

        // Deleting the leading-space key must leave the unspaced sibling intact.
        $plainAfter = $this->call(Client::METHOD_GET, $plainPath);
        $this->assertSame(200, $plainAfter['headers']['status-code']);
        $this->assertSame('plain', $plainAfter['body']);

        $quietBody = '<s3:Delete xmlns:s3="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<s3:Quiet>true</s3:Quiet>'
            . '<s3:Object><s3:Key>' . $namespacedKey . '</s3:Key></s3:Object>'
            . '</s3:Delete>';
        $quietDelete = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], $quietBody);
        $this->assertSame(200, $quietDelete['headers']['status-code'], $quietDelete['body']);
        $this->assertStringNotContainsString('<Deleted>', (string) $quietDelete['body']);

        $namespacedAfter = $this->call(Client::METHOD_GET, $namespacedPath);
        $this->assertSame(404, $namespacedAfter['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $malformed = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], '<Delete><Object><Key>' . $plainKey);
        $this->assertSame(400, $malformed['headers']['status-code'], $malformed['body']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($malformed['body'])->Code);

        $stillThere = $this->call(Client::METHOD_GET, $plainPath);
        $this->assertSame(200, $stillThere['headers']['status-code']);
        $this->assertSame('plain', $stillThere['body']);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    private function setupS3Bucket(array $attributes = []): string
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), \array_merge([
            'bucketId' => Id::unique(),
            'name' => 'S3 Bucket',
            'fileSecurity' => false,
            // The S3 gateway writes only to buckets that store objects as is and are not scanned.
            'encryption' => false,
            'compression' => 'none',
            'antivirus' => false,
        ], $attributes));
        $this->assertSame(201, $bucket['headers']['status-code'], \json_encode($bucket['body']));

        return $bucket['body']['$id'];
    }

    /**
     * @param array<string, string> $headers
     */
    private function createMultipartUpload(string $bucketId, string $key, array $headers = []): string
    {
        $upload = $this->call(Client::METHOD_POST, '/' . $bucketId . '/' . $key, ['uploads' => ''], headers: $headers);
        $this->assertSame(200, $upload['headers']['status-code'], $upload['body']);

        return (string) \simplexml_load_string($upload['body'])->UploadId;
    }

    private function uploadPart(string $bucketId, string $key, string $uploadId, int $partNumber, string $body): string
    {
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, [
            'partNumber' => (string) $partNumber,
            'uploadId' => $uploadId,
        ], $body);
        $this->assertSame(200, $part['headers']['status-code'], $part['body']);
        $this->assertSame('"' . \md5($body) . '"', $part['headers']['etag']);

        return \md5($body);
    }

    /**
     * @param array<int, string> $etags ETags keyed by part number
     */
    private function completeMultipartUpload(string $bucketId, string $key, string $uploadId, array $etags): array
    {
        $body = '<CompleteMultipartUpload>';
        foreach ($etags as $partNumber => $etag) {
            $body .= '<Part><PartNumber>' . $partNumber . '</PartNumber><ETag>"' . $etag . '"</ETag></Part>';
        }
        $body .= '</CompleteMultipartUpload>';

        return $this->call(Client::METHOD_POST, '/' . $bucketId . '/' . $key, ['uploadId' => $uploadId], $body);
    }

    private function uploadS3File(string $bucketId, string $source, string $mimeType, string $name): void
    {
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/' . $source), $mimeType, $name),
        ]);
        $this->assertSame(201, $file['headers']['status-code'], \json_encode($file['body']));
        $this->assertSame($mimeType, $file['body']['mimeType']);
    }

    /**
     * Send an AWS Signature V4 request to the gateway. The access key is the
     * project ID and the secret is the project's API key secret. x-amz-* headers
     * are signed; $unsignedHeaders are sent without being signed.
     *
     * @param array<string, string> $query
     * @param array<string, string> $headers
     * @param array<string, string> $unsignedHeaders
     */
    private function call(string $method, string $path, array $query = [], string $body = '', array $headers = [], array $unsignedHeaders = []): array
    {
        $endpoint = \parse_url($this->client->getEndpoint());
        $host = $endpoint['host'] . (isset($endpoint['port']) ? ':' . $endpoint['port'] : '');
        $uri = ($endpoint['path'] ?? '') . '/s3' . $path;

        \ksort($query);
        $canonicalQuery = \implode('&', \array_map(
            fn (string $name, string $value): string => \rawurlencode($name) . '=' . \rawurlencode($value),
            \array_keys($query),
            $query
        ));

        $date = \gmdate('Ymd\THis\Z');
        $day = \substr($date, 0, 8);
        $payloadHash = \hash('sha256', $body);
        $scope = $day . '/us-east-1/s3/aws4_request';
        $signed = [
            'host' => $host,
            'x-amz-content-sha256' => $payloadHash,
            'x-amz-date' => $date,
        ];
        foreach ($headers as $name => $value) {
            $name = \strtolower($name);
            if (\str_starts_with($name, 'x-amz-')) {
                $signed[$name] = $value;
            }
        }
        \ksort($signed);
        $signedHeaders = \implode(';', \array_keys($signed));
        $canonicalHeaders = \array_map(
            fn (string $name, string $value): string => $name . ':' . \trim($value),
            \array_keys($signed),
            $signed
        );
        $canonicalRequest = \implode("\n", [
            $method,
            $uri,
            $canonicalQuery,
            ...$canonicalHeaders,
            '',
            $signedHeaders,
            $payloadHash,
        ]);
        $stringToSign = "AWS4-HMAC-SHA256\n{$date}\n{$scope}\n" . \hash('sha256', $canonicalRequest);

        $signingKey = 'AWS4' . $this->getProject()['apiKey'];
        foreach ([$day, 'us-east-1', 's3', 'aws4_request'] as $segment) {
            $signingKey = \hash_hmac('sha256', $segment, $signingKey, true);
        }
        $signature = \hash_hmac('sha256', $stringToSign, $signingKey);

        return $this->client->call($method, '/s3' . $path . ($canonicalQuery === '' ? '' : '?' . $canonicalQuery), \array_merge([
            // text/plain makes the client send the body as is.
            'content-type' => 'text/plain',
            'x-amz-content-sha256' => $payloadHash,
            'x-amz-date' => $date,
            'authorization' => 'AWS4-HMAC-SHA256 Credential=' . $this->getProject()['$id'] . '/' . $scope . ', SignedHeaders=' . $signedHeaders . ', Signature=' . $signature,
        ], $headers, $unsignedHeaders), $body, decode: false);
    }
}
