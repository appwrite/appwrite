<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use Utopia\Video\Adapter\Observable;
use Utopia\Video\Adapter\Protector;
use Utopia\Video\Package;
use Utopia\Video\Segment;
use Utopia\Video\Variant;
use Utopia\Video\Written;

/**
 * A packager that says it encrypts, and returns whatever package it is told
 * to: encrypted with the key it was given, with another one, or in the clear.
 * Each pack() writes one segment and reports it, as a real backend would.
 */
class FakeProtector extends FakePackager implements Protector
{
    /**
     * @param  string|null  $kid  The key ID every variant claims; null for a clear package.
     * @param  string|null  $scheme  The scheme the package claims; null for a clear package.
     */
    public function __construct(
        private readonly ?string $kid = null,
        private readonly ?string $scheme = null,
    ) {
    }

    public function pack(string $dir): Package
    {
        if (! \is_dir($dir)) {
            \mkdir($dir, 0o755, true);
        }

        $path = $dir.'/stream_chunk_0_00001.m4s';
        \file_put_contents($path, 'segment');

        foreach ($this->listeners[Observable::SEGMENT] ?? [] as $listener) {
            $listener(new Written('stream_chunk_0_00001.m4s', $path, 7));
        }

        return new Package(
            variants: [new Variant(
                id: '0',
                segments: [new Segment('0', 'stream_chunk_0_00001.m4s', $path, 4.0, false, 1, 7)],
                kid: $this->kid,
            )],
            scheme: $this->scheme,
        );
    }
}
