<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * One DRM system's signalling, as a packager wrote it: what a manifest needs
 * so a player can ask that system for a licence without opening the media.
 *
 * All of it is public. It names the key ID, never the key.
 */
final class Pssh
{
    /**
     * @param  string  $system  One of the Protection system names.
     * @param  string  $box  The whole PSSH box, base64.
     * @param  string  $header  PlayReady only: the PlayReady Object a DASH manifest
     *                          carries as mspr:pro, base64.
     */
    public function __construct(
        public readonly string $system,
        public readonly string $box = '',
        public readonly string $header = '',
    ) {
    }

    /**
     * The system ID, as a PSSH box and a ContentProtection element name it.
     */
    public function id(): string
    {
        return Protection::IDS[$this->system] ?? '';
    }
}
