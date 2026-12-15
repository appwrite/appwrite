<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * One stream inside a container, whether or not it is the primary video or audio.
 */
final readonly class Track
{
    public const string VIDEO = 'video';

    public const string AUDIO = 'audio';

    public const string SUBTITLE = 'subtitle';

    public const string DATA = 'data';

    /**
     * @param  array<string, string>  $tags
     */
    public function __construct(
        public int $index,
        public string $type,
        public ?string $codec = null,
        public ?string $language = null,
        public ?string $title = null,
        public bool $default = false,
        public bool $forced = false,
        public array $tags = [],
    ) {
    }
}
