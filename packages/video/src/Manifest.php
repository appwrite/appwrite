<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * A playlist or manifest file written next to the segments it describes.
 */
final readonly class Manifest
{
    public const string HLS = 'hls';

    public const string DASH = 'dash';

    public function __construct(
        public string $type,
        public string $path,
        public bool $main = false,
    ) {
    }

    public function file(): string
    {
        return \basename($this->path);
    }
}
