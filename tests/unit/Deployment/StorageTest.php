<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Deployments;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Storage\Device;
use Utopia\Storage\Device\DOSpaces;
use Utopia\Storage\Device\Fallback;

final class StorageTest extends TestCase
{
    /**
     * @param  array<string, string>  $environment
     * @param  \Closure(): void  $test
     */
    private function withEnvironment(array $environment, \Closure $test): void
    {
        $previous = [];
        foreach ($environment as $name => $value) {
            $previous[$name] = getenv($name);
            putenv($name . '=' . $value);
        }

        try {
            $test();
        } finally {
            foreach ($previous as $name => $value) {
                putenv($value === false ? $name : $name . '=' . $value);
            }
        }
    }

    /**
     * @return array<string, string>
     */
    private function environment(string $device, string $endpoint, string $bucket = 'compatibility', string $pathStyle = ''): array
    {
        return [
            '_APP_STORAGE_DEVICE' => $device,
            '_APP_STORAGE_S3_ENDPOINT' => $endpoint,
            '_APP_STORAGE_S3_ACCESS_KEY' => 'compatibility-access',
            '_APP_STORAGE_S3_SECRET' => 'compatibility-secret',
            '_APP_STORAGE_S3_BUCKET' => $bucket,
            '_APP_STORAGE_S3_REGION' => 'us-east-1',
            '_APP_STORAGE_S3_PATH_STYLE' => $pathStyle,
            '_APP_CONNECTIONS_STORAGE' => '',
            '_APP_COMPUTE_BUILD_COMPRESSION' => 'gzip',
        ];
    }

    /**
     * Whether the device turns the listing down itself; the endpoints are unresolvable, so anything else is a failed request.
     */
    private function refuses(Device $device, string $prefix): bool
    {
        try {
            $device->listFiles($prefix);
        } catch (\InvalidArgumentException) {
            return true;
        } catch (\Throwable) {
        }

        return false;
    }

    #[DataProvider('devices')]
    public function testBuildAndCachePathsUseTheConfiguredDevice(string $device, string $endpoint, string $prefix): void
    {
        $this->withEnvironment($this->environment($device, $endpoint), function () use ($device, $prefix): void {
            $this->assertSame($prefix . '/storage/builds/app-project/deployment/code.tar.gz', Deployments::buildPath('project', 'deployment'));
            $this->assertSame($prefix . '/storage/builds/app-project/cache/cache-key.sqfs', Deployments::cachePath('project', 'cache-key'));
            if ($device === 's3') {
                $this->assertSame('s3://compatibility/storage/builds/app-project/deployment/code.tar.gz', Storage::output('project', 'deployment'));
            }
        });
    }

    public static function devices(): iterable
    {
        yield 'local' => ['local', '', ''];
        yield 'virtual-host S3' => ['s3', '', ''];
        yield 'path-style S3' => ['s3', 'http://storage.invalid', 'compatibility'];
    }

    /**
     * Deletes reclaim the cache by this path, so it has to be the one builds
     * write, and a runtime change has to move it.
     */
    public function testResourceCacheIsTheOneItsBuildsWrite(): void
    {
        $runtimes = Config::getParam('runtimes', []);
        Config::setParam('runtimes', [
            'node-22' => ['image' => 'openruntimes/node:v5-22'],
            'node-20' => ['image' => 'openruntimes/node:v5-20'],
        ]);

        try {
            $this->withEnvironment($this->environment('local', ''), function (): void {
                $project = new Document(['$id' => 'project']);
                $function = new Document(['$id' => 'function', '$collection' => 'functions', 'runtime' => 'node-22', 'version' => 'v5']);
                $site = new Document(['$id' => 'site', '$collection' => 'sites', 'buildRuntime' => 'node-22']);

                $this->assertSame(Storage::cache($project, $function), Deployments::resourceCachePath('project', $function));
                $this->assertSame(Storage::cache($project, $site), Deployments::resourceCachePath('project', $site));

                $moved = new Document(['runtime' => 'node-20'] + $function->getArrayCopy());
                $this->assertSame(Storage::cache($project, $moved), Deployments::resourceCachePath('project', $moved));
                $this->assertNotSame(Deployments::resourceCachePath('project', $function), Deployments::resourceCachePath('project', $moved));

                $sibling = new Document(['$id' => 'sibling'] + $function->getArrayCopy());
                $this->assertNotSame(Deployments::resourceCachePath('project', $function), Deployments::resourceCachePath('project', $sibling));
            });
        } finally {
            Config::setParam('runtimes', $runtimes);
        }
    }

    public function testPathStyleDeviceKnowsItsBucket(): void
    {
        $this->withEnvironment($this->environment('s3', 'http://storage.invalid'), function (): void {
            $device = getDevice('/storage/uploads/app-project');

            $this->assertSame('compatibility/storage/uploads/app-project', $device->getRoot());
            $this->assertTrue($this->refuses($device, 'outside/x'));
            $this->assertTrue($this->refuses($device, 'compatibility/../x'));
        });
    }

    public function testPathStyleSettingReachesTheDevice(): void
    {
        // Inferred, a host beginning with the bucket name addresses the bucket.
        $this->withEnvironment($this->environment('s3', 'http://compatibility.storage.invalid', pathStyle: 'enabled'), function (): void {
            $this->assertTrue($this->refuses(getDevice('/storage/uploads/app-project'), 'outside/x'));
        });
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function bucketsWithSlashes(): iterable
    {
        yield 'bucket with a key prefix' => ['compatibility/prefix', 'compatibility/prefix/storage/uploads/app-project'];
        yield 'bucket from a DSN path' => ['compatibility/', 'compatibility//storage/uploads/app-project'];
    }

    #[DataProvider('bucketsWithSlashes')]
    public function testBucketHoldingSlashesKeepsItsRoot(string $bucket, string $root): void
    {
        $this->withEnvironment($this->environment('s3', 'http://storage.invalid', $bucket), function () use ($root): void {
            $device = getDevice('/storage/uploads/app-project');

            $this->assertSame($root, $device->getRoot());
            $this->assertTrue($this->refuses($device, 'outside/x'));
        });
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function roots(): iterable
    {
        yield 'functions' => ['/storage/functions/app-project', 'code'];
        yield 'sites' => ['/storage/sites/app-project', 'code'];
        yield 'builds' => ['/storage/builds/app-project', 'code'];
        yield 'every build' => ['/storage/builds', 'code'];
        yield 'uploads' => ['/storage/uploads/app-project', 'files'];
        yield 'imports' => ['/storage/imports/app-project', 'files'];
        yield 'videos' => ['/storage/videos/app-project', 'files'];
        yield 'a folder that starts like builds' => ['/storage/builds-old/app-project', 'files'];
    }

    #[DataProvider('roots')]
    public function testCodeConnectionHoldsCodeOnly(string $root, string $bucket): void
    {
        $environment = [
            ...$this->environment('s3', 'http://storage.invalid', 'files'),
            '_APP_CONNECTIONS_STORAGE_CODE' => 's3://key:secret@host/code?region=us-east-1',
        ];

        $this->withEnvironment($environment, function () use ($root, $bucket): void {
            $this->assertSame($bucket . $root, getDevice($root)->getRoot());
        });

        // Without a connection of its own, code stays with every other file.
        $this->withEnvironment([...$environment, '_APP_CONNECTIONS_STORAGE_CODE' => ''], function () use ($root): void {
            $this->assertSame('files' . $root, getDevice($root)->getRoot());
        });
    }

    public function testExplicitConnectionWinsOverTheCodeConnection(): void
    {
        $environment = [
            ...$this->environment('s3', 'http://storage.invalid', 'files'),
            '_APP_CONNECTIONS_STORAGE_CODE' => 's3://key:secret@host/code?region=us-east-1',
        ];

        $this->withEnvironment($environment, function (): void {
            $device = getDevice('/storage/builds/app-project', 's3://key:secret@host/other?region=us-east-1');

            $this->assertSame('other/storage/builds/app-project', $device->getRoot());
        });
    }

    public function testCodeFallbackCoversCodeOnly(): void
    {
        $environment = [
            ...$this->environment('local', ''),
            '_APP_CONNECTIONS_STORAGE' => 'dospaces://key:secret@host/files?region=fra1',
            '_APP_CONNECTIONS_STORAGE_CODE' => '',
            '_APP_CONNECTIONS_STORAGE_CODE_FALLBACK' => 'dospaces://key:secret@host/code?region=fra1',
        ];

        $this->withEnvironment($environment, function (): void {
            foreach (['functions', 'sites', 'builds'] as $folder) {
                $device = getDevice("/storage/{$folder}/app-project");

                $this->assertInstanceOf(Fallback::class, $device);
                $this->assertInstanceOf(DOSpaces::class, $device->getDevice());
                $this->assertSame("/storage/{$folder}/app-project", $device->getRoot());
            }

            $this->assertInstanceOf(DOSpaces::class, getDevice('/storage/uploads/app-project'));
            $this->assertInstanceOf(DOSpaces::class, getDevice('/storage/builds/app-project', 'dospaces://key:secret@host/other?region=fra1'));
        });
    }

    public function testCodeFallbackRefusesLocalStorage(): void
    {
        $environment = [
            ...$this->environment('local', ''),
            '_APP_CONNECTIONS_STORAGE_CODE' => '',
            '_APP_CONNECTIONS_STORAGE_CODE_FALLBACK' => 'dospaces://key:secret@host/code?region=fra1',
        ];

        $this->withEnvironment($environment, function (): void {
            $this->expectExceptionMessage('_APP_CONNECTIONS_STORAGE_CODE_FALLBACK');
            getDevice('/storage/builds/app-project');
        });
    }

    /**
     * @return iterable<string, array{array<string, string>, string}>
     */
    public static function buildOutputs(): iterable
    {
        $files = 'dospaces://key:secret@host/files?region=fra1';

        yield 'shared connection' => [['_APP_CONNECTIONS_STORAGE' => $files, '_APP_CONNECTIONS_STORAGE_CODE' => ''], 'files'];
        yield 'path-style shared connection' => [['_APP_STORAGE_S3_ENDPOINT' => 'http://storage.invalid', '_APP_CONNECTIONS_STORAGE' => 's3://key:secret@host/files?region=us-east-1', '_APP_CONNECTIONS_STORAGE_CODE' => ''], 'files'];
        yield 'code connection' => [['_APP_CONNECTIONS_STORAGE' => $files, '_APP_CONNECTIONS_STORAGE_CODE' => 'dospaces://key:secret@host/code?region=fra1'], 'code'];
        yield 'code connection beside S3 settings' => [['_APP_STORAGE_DEVICE' => 's3', '_APP_CONNECTIONS_STORAGE_CODE' => 'dospaces://key:secret@host/code?region=fra1'], 'code'];
        yield 'code connection with a fallback' => [['_APP_CONNECTIONS_STORAGE' => $files, '_APP_CONNECTIONS_STORAGE_CODE' => 'dospaces://key:secret@host/code?region=fra1', '_APP_CONNECTIONS_STORAGE_CODE_FALLBACK' => $files], 'code'];
        yield 'path-style code connection' => [['_APP_STORAGE_DEVICE' => 's3', '_APP_STORAGE_S3_ENDPOINT' => 'http://storage.invalid', '_APP_CONNECTIONS_STORAGE_CODE' => 's3://key:secret@host/code?region=us-east-1'], 'code'];
    }

    /**
     * The sidecar uploads a build by this URL and Appwrite reads it back through the builds device.
     *
     * @param  array<string, string>  $environment
     */
    #[DataProvider('buildOutputs')]
    public function testBuildsUploadToTheBucketTheirDeviceReads(array $environment, string $bucket): void
    {
        $this->withEnvironment([...$this->environment('local', ''), ...$environment], function () use ($bucket): void {
            $this->assertSame("s3://{$bucket}/storage/builds/app-project/deployment/code.tar.gz", Storage::output('project', 'deployment'));
        });
    }
}
