<?php

declare(strict_types=1);

namespace Utopia\Storage\Tests\Device;

use PHPUnit\Framework\TestCase;
use Utopia\Psr7\Stream;
use Utopia\Storage\Device\DOSpaces;
use Utopia\Storage\Device\Fallback;
use Utopia\Storage\Exception\NotFoundException;
use Utopia\Storage\Exception\PreconditionFailedException;
use Utopia\Storage\Exception\RemoteException;

final class FallbackTest extends TestCase
{
    private const string FILE = '/root/file.txt';

    private Bucket $new;

    private Bucket $old;

    private Fallback $device;

    #[\Override]
    protected function setUp(): void
    {
        $this->new = new Bucket();
        $this->old = new Bucket();
        $this->device = $this->fallback($this->new, $this->old);
    }

    private function device(Bucket $bucket, string $root = '/root'): DOSpaces
    {
        return new DOSpaces($root, 'key', 'secret', $bucket === $this->new ? 'new' : 'old', client: $bucket);
    }

    private function fallback(Bucket $device, Bucket $fallback): Fallback
    {
        return new Fallback($this->device($device), $this->device($fallback));
    }

    public function testFileOnlyTheSecondDeviceHasIsFound(): void
    {
        $this->old->objects[self::FILE] = 'old';

        $streamed = '';
        $this->device->stream(self::FILE, function (string $chunk) use (&$streamed): void {
            $streamed .= $chunk;
        });

        $this->assertSame('old', $streamed);
        $this->assertSame('old', (string) $this->device->read(self::FILE));
        $this->assertTrue($this->device->exists(self::FILE));
        $this->assertSame(3, $this->device->getFileSize(self::FILE));
        $this->assertSame(3, $this->device->getFileInfo(self::FILE)->size);
        $this->assertSame(md5('old'), $this->device->getFileHash(self::FILE));
        $this->assertSame('text/plain', $this->device->getFileMimeType(self::FILE));
    }

    public function testFirstDeviceWinsWithoutAskingTheSecond(): void
    {
        $this->new->objects[self::FILE] = 'new';
        $this->old->objects[self::FILE] = 'old';

        $this->assertSame('new', (string) $this->device->read(self::FILE));
        $this->assertTrue($this->device->exists(self::FILE));
        $this->assertSame([], $this->old->requests);
    }

    public function testFileNeitherDeviceHasIsMissing(): void
    {
        $this->assertFalse($this->device->exists(self::FILE));

        $this->expectException(NotFoundException::class);
        $this->device->read(self::FILE);
    }

    public function testUnreachableDeviceIsNotAMissingFile(): void
    {
        $this->old->objects[self::FILE] = 'old';
        $this->new->down = true;

        $this->expectException(RemoteException::class);
        $this->device->exists(self::FILE);
    }

    public function testWritesLandOnTheFirstDevice(): void
    {
        $this->device->write(self::FILE, new Stream('one'), 'text/plain');
        $this->device->upload(new Stream('two'), '/root/upload.txt', 'text/plain');

        $this->assertSame([self::FILE => 'one', '/root/upload.txt' => 'two'], $this->new->objects);
        $this->assertSame([], $this->old->objects);
    }

    public function testUploadFinishesOnTheDeviceItWasStartedOn(): void
    {
        $metadata = [];
        $before = $this->device($this->old);
        $before->upload(new Stream('one,'), self::FILE, 'text/plain', 1, 3, $metadata);

        $this->device->upload(new Stream('two,'), self::FILE, 'text/plain', 2, 3, $metadata);
        $this->device->upload(new Stream('three'), self::FILE, 'text/plain', 3, 3, $metadata);

        $this->assertSame([self::FILE => 'one,two,three'], $this->old->objects);
        $this->assertSame([], $this->new->objects);
        $this->assertTrue($this->device->finalize(self::FILE, 3, $metadata), 'Finalizing twice is not an error');
    }

    public function testUploadStartedHereStaysOnTheFirstDevice(): void
    {
        $metadata = [];
        $this->device->upload(new Stream('one,'), self::FILE, 'text/plain', 1, 2, $metadata);
        $this->device->upload(new Stream('two'), self::FILE, 'text/plain', 2, 2, $metadata);

        $this->assertSame([self::FILE => 'one,two'], $this->new->objects);
        $this->assertSame([], $this->old->uploads);
    }

    public function testAbortReachesTheDeviceHoldingTheUpload(): void
    {
        foreach ([$this->new, $this->old] as $bucket) {
            $metadata = [];
            $this->device($bucket)->prepare(self::FILE, 'text/plain', 2, $metadata);

            $this->assertTrue($this->device->abort(self::FILE, $metadata['uploadId'] ?? ''));
            $this->assertSame([], $bucket->uploads);
        }

        $this->expectException(NotFoundException::class);
        $this->device->abort(self::FILE, 'unknown');
    }

    public function testDeletedFileDoesNotReappear(): void
    {
        foreach ([$this->new, $this->old] as $bucket) {
            $bucket->objects = [self::FILE => 'x', '/root/dir/a' => 'x', '/root/dir/b' => 'x', '/root/directory' => 'x'];
        }

        $this->assertTrue($this->device->delete(self::FILE));
        $this->assertTrue($this->device->deletePath('dir'));

        $this->assertFalse($this->device->exists(self::FILE));
        $this->assertSame(['/root/directory' => 'x'], $this->new->objects);
        $this->assertSame(['/root/directory' => 'x'], $this->old->objects);
    }

    public function testFailedDeleteLeavesTheFileForARetry(): void
    {
        $this->new->objects[self::FILE] = 'x';
        $this->old->objects[self::FILE] = 'x';
        $this->old->down = true;

        $refused = null;
        try {
            $this->device->delete(self::FILE);
        } catch (\Throwable $e) {
            $refused = $e;
        }

        $this->assertInstanceOf(RemoteException::class, $refused);
        $this->assertTrue($this->device->exists(self::FILE));
    }

    public function testCopyLandsOnTheFirstDevice(): void
    {
        $this->new->objects['/root/new.txt'] = 'new';
        $this->old->objects['/root/old.txt'] = 'old';

        $this->device->copy('/root/new.txt', '/root/new-copy.txt');
        $this->device->copy('/root/old.txt', '/root/old-copy.txt');

        $this->assertSame('new', $this->new->objects['/root/new-copy.txt']);
        $this->assertSame('old', $this->new->objects['/root/old-copy.txt']);
        $this->assertSame(['/root/old.txt' => 'old'], $this->old->objects);
    }

    public function testConditionalWritesSeeBothDevices(): void
    {
        $this->old->objects[self::FILE] = 'old';

        try {
            $this->device->create(self::FILE, new Stream('new'));
            $this->fail('The file is already there');
        } catch (PreconditionFailedException) {
            $this->assertSame([], $this->new->objects);
        }

        $this->device->replace(self::FILE, new Stream('new'), md5('old'));
        $this->assertSame('new', (string) $this->device->read(self::FILE));
    }

    /**
     * The order the devices are swapped in: each process finds what the other writes.
     */
    public function testSwappedDevicesFindEachOthersFiles(): void
    {
        $swapped = $this->fallback($this->old, $this->new);

        $this->device->write('/root/a', new Stream('a'), 'text/plain');
        $swapped->write('/root/b', new Stream('b'), 'text/plain');

        $this->assertSame('a', (string) $swapped->read('/root/a'));
        $this->assertSame('b', (string) $this->device->read('/root/b'));
    }

    public function testDevicesWithDifferentRootsAreRefused(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        new Fallback($this->device($this->new), $this->device($this->old, '/other'));
    }
}
