<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * One media segment, or the initialisation segment that precedes them.
 */
final readonly class Segment
{
    public function __construct(
        public string $variant,
        public string $file,
        public string $path,
        public float $duration = 0.0,
        public bool $init = false,
        public int $number = 0,
        public int $size = 0,
    ) {
    }
}
