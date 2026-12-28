<?php

namespace Appwrite\Vcs;

/**
 * A provider's webhook signing keys, kept for the worker's lifetime.
 *
 * A delivery that fails against the cached keys may mean the provider rotated
 * them, so callers ask for a refresh. Anyone can send a delivery that fails,
 * so refetches are spaced at least `$cooldown` seconds apart: otherwise every
 * forged request would make the worker call the provider's key endpoint.
 * A genuine delivery signed with a key published inside that window is
 * rejected once and accepted on the provider's retry.
 */
final class SigningKeys
{
    /** @var array<string>|null */
    private ?array $keys = null;

    private ?int $fetchedAt = null;

    /** @var \Closure(): int */
    private \Closure $clock;

    /**
     * @param int $cooldown Minimum seconds between two fetches.
     * @param (\Closure(): int)|null $clock Current Unix time, replaceable in tests.
     */
    public function __construct(
        private readonly int $cooldown = 60,
        ?\Closure $clock = null,
    ) {
        $this->clock = $clock ?? static fn (): int => \time();
    }

    /**
     * @param callable(bool): array<string> $fetch Fetches the keys; the argument asks it to bypass its own cache.
     * @return array<string>
     *
     * @phpstan-impure
     */
    public function get(callable $fetch, bool $refresh = false): array
    {
        if ($this->keys !== null && !$refresh) {
            return $this->keys;
        }

        $now = ($this->clock)();
        if ($this->fetchedAt !== null && $now - $this->fetchedAt < $this->cooldown) {
            return $this->keys ?? [];
        }

        $this->fetchedAt = $now;
        $keys = $fetch($refresh);

        // Never cache an empty set - a fetch hiccup would reject deliveries
        // until the worker restarts.
        if (!empty($keys)) {
            $this->keys = $keys;
        }

        return $this->keys ?? [];
    }
}
