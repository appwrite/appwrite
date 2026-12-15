<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * One selectable rendition of a package: an HLS variant or a DASH adaptation set.
 */
final readonly class Variant
{
    /**
     * @param  list<Segment>  $segments
     */
    public function __construct(
        public string $id,
        public string $type = Track::VIDEO,
        public ?string $mimeType = null,
        public ?string $codecs = null,
        public int $bandwidth = 0,
        public ?int $width = null,
        public ?int $height = null,
        public ?string $sar = null,
        public ?int $sampleRate = null,
        public ?string $language = null,
        public int $timescale = 0,
        public int $startNumber = 0,
        public float $target = 0.0,
        public array $segments = [],
        public ?string $playlist = null,
    ) {
    }

    public function resolution(): ?string
    {
        if (! $this->width || ! $this->height) {
            return null;
        }

        return $this->width.'x'.$this->height;
    }
}
