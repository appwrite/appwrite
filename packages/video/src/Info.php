<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * Everything a probe could learn about a source, in backend neutral form.
 *
 * The technical fields describe the container and its primary video and audio
 * stream. Descriptive metadata lives alongside them, and `raw` always holds the
 * untouched backend payload for anything this class does not model.
 */
final readonly class Info
{
    /**
     * @param  list<array{codec: string, language: string}>  $audioTracks
     * @param  array<string, string>  $tags
     * @param  list<Track>  $tracks
     * @param  list<Chapter>  $chapters
     * @param  array<string, mixed>  $raw
     */
    public function __construct(
        public float $duration = 0.0,
        public string $format = '',
        public bool $hasVideo = false,
        public bool $hasAudio = false,
        public ?int $width = null,
        public ?int $height = null,
        public ?string $aspect = null,
        public ?float $fps = null,
        public ?string $fpsMode = null,
        public ?string $videoCodec = null,
        public ?string $videoFormat = null,
        public ?string $videoProfile = null,
        public ?int $videoBitrate = null,
        public ?string $audioCodec = null,
        public ?string $audioFormat = null,
        public ?int $audioBitrate = null,
        public ?int $sampleRate = null,
        public array $audioTracks = [],
        public array $tags = [],
        public array $tracks = [],
        public array $chapters = [],
        public ?int $rotation = null,
        /**
         * Stream index of an embedded cover image, when the source carries one.
         *
         * A sound file with artwork reports no video, but there is still a
         * picture to be had; this is where it is.
         */
        public ?int $cover = null,
        public array $raw = [],
    ) {
    }

    /**
     * Duration in milliseconds, which is how most catalogues store it.
     */
    public function milliseconds(): int
    {
        return (int) \round($this->duration * 1000);
    }

    /**
     * Display aspect ratio derived from the frame size when the container does
     * not carry one of its own.
     */
    public function ratio(): ?string
    {
        if ($this->aspect !== null) {
            return $this->aspect;
        }

        if (! $this->width || ! $this->height) {
            return null;
        }

        $divisor = $this->gcd($this->width, $this->height);

        return ($this->width / $divisor).':'.($this->height / $divisor);
    }

    /**
     * @return list<Track>
     */
    public function tracks(string $type): array
    {
        return \array_values(\array_filter(
            $this->tracks,
            static fn (Track $track): bool => $track->type === $type,
        ));
    }

    private function gcd(int $a, int $b): int
    {
        while ($b !== 0) {
            [$a, $b] = [$b, $a % $b];
        }

        return $a === 0 ? 1 : $a;
    }
}
