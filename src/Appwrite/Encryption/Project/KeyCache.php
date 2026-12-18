<?php

namespace Appwrite\Encryption\Project;

/**
 * What the `encrypt` filter reads about project keys, kept for the process so
 * that a write does not borrow a second platform connection while its own
 * transaction holds one: each project's current key version, for a short
 * while, and each key version's row, wrapped. An unwrapped key is never kept.
 *
 * A key row never changes once written (a version is never replaced), so rows
 * are kept until the cache is full. A version is kept for VERSION_TTL seconds:
 * after a rotation elsewhere, this process may write with the previous version
 * for that long, which stays readable.
 */
final class KeyCache
{
    public const int VERSION_TTL = 60;

    private const int LIMIT = 4096;

    /** @var array<string, array{wrappedKey: string, wrapper: string, wrapperVersion: string}> */
    private array $rows = [];

    /** @var array<string, array{0: int, 1: float}> version and when it was read */
    private array $versions = [];

    /**
     * @return array{wrappedKey: string, wrapper: string, wrapperVersion: string}|null
     */
    public function row(string $id): ?array
    {
        return $this->rows[$id] ?? null;
    }

    /**
     * @param array{wrappedKey: string, wrapper: string, wrapperVersion: string} $row
     */
    public function keepRow(string $id, array $row): void
    {
        if (\count($this->rows) >= self::LIMIT) {
            $this->rows = [];
        }

        $this->rows[$id] = $row;
    }

    public function version(string $projectInternalId): ?int
    {
        [$version, $readAt] = $this->versions[$projectInternalId] ?? [0, 0.0];

        return $version > 0 && \microtime(true) - $readAt < self::VERSION_TTL ? $version : null;
    }

    public function keepVersion(string $projectInternalId, int $version): void
    {
        if (\count($this->versions) >= self::LIMIT) {
            $this->versions = [];
        }

        $this->versions[$projectInternalId] = [$version, \microtime(true)];
    }

    /**
     * Drop what is kept for a project, when its key rows change or are deleted.
     */
    public function forget(string $projectInternalId): void
    {
        unset($this->versions[$projectInternalId]);

        foreach (\array_keys($this->rows) as $id) {
            if (\str_starts_with($id, $projectInternalId . '-')) {
                unset($this->rows[$id]);
            }
        }
    }
}
