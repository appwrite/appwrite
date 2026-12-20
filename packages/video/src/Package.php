<?php

declare(strict_types=1);

namespace Utopia\Video;

/**
 * The result of packaging: what was produced, described well enough that a
 * consumer can serve it without ever reading the manifests back.
 * @see \Utopia\Video\Tests\PackageTest
 */
final readonly class Package
{
    /**
     * @param  list<Variant>  $variants
     * @param  list<Manifest>  $manifests
     * @param  array<string, mixed>  $metadata
     * @param  string|null  $scheme  The protection scheme the packager wrote, null in the clear.
     * @param  list<Pssh>  $pssh  Each DRM system's signalling, as the packager wrote it.
     */
    public function __construct(
        private array $variants = [],
        private array $manifests = [],
        private array $metadata = [],
        private float $duration = 0.0,
        private ?string $scheme = null,
        private array $pssh = [],
    ) {
    }

    /**
     * The protection scheme the package is encrypted with, or null in the clear.
     */
    public function scheme(): ?string
    {
        return $this->scheme;
    }

    /**
     * Each DRM system's signalling, ready to be written into a manifest.
     *
     * @return list<Pssh>
     */
    public function pssh(): array
    {
        return $this->pssh;
    }

    /**
     * The signalling one system was given, if the packager wrote any for it.
     */
    public function system(string $name): ?Pssh
    {
        foreach ($this->pssh as $pssh) {
            if ($pssh->system === $name) {
                return $pssh;
            }
        }

        return null;
    }

    /**
     * Whether every variant is encrypted, and with the one key ID named.
     *
     * This is what was read back from the packager's own description of its
     * work, not what it was asked for, which is the point: it is the check that
     * a protected job really wrote nothing in the clear.
     */
    public function encrypted(?string $kid = null): bool
    {
        if ($this->scheme === null || $this->variants === []) {
            return false;
        }

        foreach ($this->variants as $variant) {
            if ($variant->kid === null || ($kid !== null && $variant->kid !== \strtolower($kid))) {
                return false;
            }
        }

        return true;
    }

    /**
     * @return list<Variant>
     */
    public function variants(): array
    {
        return $this->variants;
    }

    /**
     * Every segment across every variant, or just one variant's when named.
     *
     * @return list<Segment>
     */
    public function segments(?string $variant = null): array
    {
        $segments = [];

        foreach ($this->variants as $candidate) {
            if ($variant !== null && $candidate->id !== $variant) {
                continue;
            }

            foreach ($candidate->segments as $segment) {
                $segments[] = $segment;
            }
        }

        return $segments;
    }

    /**
     * Playlists written to disk. Empty when manifests were not kept.
     *
     * @return list<Manifest>
     */
    public function manifests(): array
    {
        return $this->manifests;
    }

    /**
     * Every artifact produced, ready to be handed to a storage layer.
     *
     * @return list<string>
     */
    public function files(): array
    {
        $files = [];

        foreach ($this->manifests as $manifest) {
            $files[] = $manifest->path;
        }

        foreach ($this->segments() as $segment) {
            $files[] = $segment->path;
        }

        return \array_values(\array_unique($files));
    }

    /**
     * Container level attributes, keyed by the manifest they came from.
     *
     * @return array<string, mixed>
     */
    public function metadata(): array
    {
        return $this->metadata;
    }

    public function duration(): float
    {
        return $this->duration;
    }

    public function variant(string $id): ?Variant
    {
        foreach ($this->variants as $variant) {
            if ($variant->id === $id) {
                return $variant;
            }
        }

        return null;
    }

    public function size(): int
    {
        $size = 0;

        foreach ($this->segments() as $segment) {
            $size += $segment->size;
        }

        return $size;
    }
}
