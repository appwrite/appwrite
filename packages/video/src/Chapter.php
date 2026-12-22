<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * A named span of a timeline, as carried by containers such as MP4 and Matroska.
 */
final readonly class Chapter
{
    public function __construct(
        public float $start,
        public float $end,
        public ?string $title = null,
    ) {
    }
}
