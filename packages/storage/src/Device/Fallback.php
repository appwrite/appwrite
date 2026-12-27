<?php

declare(strict_types=1);

namespace Utopia\Storage\Device;

use Psr\Http\Message\StreamInterface;
use Utopia\Storage\Device;
use Utopia\Storage\DeviceType;
use Utopia\Storage\Exception\NotFoundException;
use Utopia\Storage\Exception\PreconditionFailedException;
use Utopia\Storage\FileInfo;
use Utopia\Storage\FileList;

/**
 * Decorator that moves files between two devices while both stay in use:
 * files are written to the first device, and looked up on the second when the
 * first has none at the path.
 *
 * Only a missing file is looked up again. Any other failure is thrown, so a
 * device that cannot be reached is never mistaken for one without the file.
 * Deleting removes the file from both devices, or the second one's copy would
 * reappear. Listing covers the first device alone.
 *
 * A file rewritten at the same path on the second device stays hidden behind
 * the first device's copy, so paths should be written once.
 *
 * @phpstan-import-type UploadMetadata from Device
 *
 * @see \Utopia\Storage\Tests\Device\FallbackTest
 */
class Fallback extends Device
{
    /**
     * @throws \InvalidArgumentException When the devices have different roots, since paths include the root
     */
    public function __construct(private readonly Device $device, private readonly Device $fallback)
    {
        if ($device->getRoot() !== $fallback->getRoot()) {
            throw new \InvalidArgumentException('Both devices must have the same root: ' . $device->getRoot() . ' is not ' . $fallback->getRoot());
        }
    }

    /**
     * The device files are written to.
     */
    public function getDevice(): Device
    {
        return $this->device;
    }

    /**
     * @template T
     *
     * @param  callable(Device): T  $operation
     * @return T
     */
    private function find(callable $operation): mixed
    {
        try {
            return $operation($this->device);
        } catch (NotFoundException) {
            return $operation($this->fallback);
        }
    }

    /**
     * Whether a removal from both devices left nothing at the path. A device
     * may report a file it never had as not removed, so when only one of them
     * removed something the path is checked.
     */
    private function removed(bool $device, bool $fallback, string $path): bool
    {
        return $device === $fallback ? $device : ! $this->exists($path);
    }

    public function getType(): DeviceType
    {
        return $this->device->getType();
    }

    public function getRoot(): string
    {
        return $this->device->getRoot();
    }

    public function getPath(string $filename): string
    {
        return $this->device->getPath($filename);
    }

    /**
     * @param  UploadMetadata  $metadata
     */
    public function prepare(string $path, string $contentType, int $chunks = 1, array &$metadata = []): void
    {
        $this->device->prepare($path, $contentType, $chunks, $metadata);
    }

    /**
     * An upload stays on the device it was started on, which may be the second one.
     *
     * @param  UploadMetadata  $metadata
     */
    protected function uploadChunk(StreamInterface $data, string $path, int $chunk, int $chunks, array &$metadata): int
    {
        return $this->find(function (Device $device) use ($data, $path, $chunk, $chunks, &$metadata): int {
            return $device->uploadChunk($data, $path, $chunk, $chunks, $metadata);
        });
    }

    /**
     * @param  UploadMetadata  $metadata
     */
    public function finalize(string $path, int $chunks = 1, array &$metadata = []): bool
    {
        try {
            if ($this->device->finalize($path, $chunks, $metadata)) {
                return true;
            }
        } catch (NotFoundException) {
            // The upload was started on the second device
        }

        return $this->fallback->finalize($path, $chunks, $metadata);
    }

    public function abort(string $path, string $uploadId = ''): bool
    {
        try {
            $aborted = $this->device->abort($path, $uploadId);
        } catch (NotFoundException) {
            return $this->fallback->abort($path, $uploadId);
        }

        try {
            return $this->fallback->abort($path, $uploadId) || $aborted;
        } catch (NotFoundException) {
            return $aborted;
        }
    }

    /**
     * @param  int<0, max>  $offset
     * @param  int<0, max>|null  $length
     */
    public function read(string $path, int $offset = 0, ?int $length = null, ?string $etag = null, ?\DateTimeInterface $modifiedSince = null): StreamInterface
    {
        return $this->find(fn (Device $device): StreamInterface => $device->read($path, $offset, $length, $etag, $modifiedSince));
    }

    #[\Override]
    public function stream(string $path, callable $sink, int $offset = 0, ?int $length = null, ?string $etag = null): void
    {
        $this->find(fn (Device $device) => $device->stream($path, $sink, $offset, $length, $etag));
    }

    /**
     * A file only the second device has is copied from there, and still lands on the first.
     */
    #[\Override]
    public function copy(string $source, string $target, ?Device $to = null, int $chunkSize = self::COPY_CHUNK_SIZE): bool
    {
        $to = $to === $this ? null : $to;

        try {
            return $this->device->copy($source, $target, $to, $chunkSize);
        } catch (NotFoundException) {
            return $this->fallback->copy($source, $target, $to ?? $this->device, $chunkSize);
        }
    }

    public function write(string $path, StreamInterface $data, string $contentType): string
    {
        return $this->device->write($path, $data, $contentType);
    }

    public function create(string $path, StreamInterface $data, string $contentType = ''): string
    {
        if ($this->fallback->exists($path)) {
            throw new PreconditionFailedException('File already exists: ' . $path);
        }

        return $this->device->create($path, $data, $contentType);
    }

    public function replace(string $path, StreamInterface $data, string $etag, string $contentType = ''): string
    {
        // A file only the second device has is replaced by creating it on the first.
        if (! $this->device->exists($path) && $this->fallback->exists($path) && $this->fallback->getFileInfo($path)->etag === $etag) {
            return $this->device->create($path, $data, $contentType);
        }

        return $this->device->replace($path, $data, $etag, $contentType);
    }

    public function delete(string $path, bool $recursive = false): bool
    {
        // The second device goes first: if it fails, the file is still in place for a retry.
        $fallback = $this->fallback->delete($path, $recursive);

        return $this->removed($this->device->delete($path, $recursive), $fallback, $path);
    }

    public function deletePath(string $path): bool
    {
        $fallback = $this->fallback->deletePath($path);

        return $this->removed($this->device->deletePath($path), $fallback, $this->getPath($path));
    }

    public function exists(string $path): bool
    {
        return $this->device->exists($path) || $this->fallback->exists($path);
    }

    /**
     * Files on the first device; what only the second one has is not listed.
     *
     * @param  int<1, max>  $max
     */
    public function listFiles(string $prefix = '', int $max = 1000, ?string $cursor = null): FileList
    {
        return $this->device->listFiles($prefix, $max, $cursor);
    }

    public function getFileInfo(string $path): FileInfo
    {
        return $this->find(fn (Device $device): FileInfo => $device->getFileInfo($path));
    }

    public function getFileSize(string $path): int
    {
        return $this->find(fn (Device $device): int => $device->getFileSize($path));
    }

    public function getFileMimeType(string $path): string
    {
        return $this->find(fn (Device $device): string => $device->getFileMimeType($path));
    }

    public function getFileHash(string $path): string
    {
        return $this->find(fn (Device $device): string => $device->getFileHash($path));
    }
}
