<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Vcs\SigningKeys;
use PHPUnit\Framework\TestCase;

final class SigningKeysTest extends TestCase
{
    private int $now = 1_000_000;

    /** @var array<bool> */
    private array $fetches = [];

    /** @var array<string> */
    private array $published = ['key-1'];

    private function keys(): SigningKeys
    {
        return new SigningKeys(cooldown: 60, clock: fn (): int => $this->now);
    }

    /**
     * @return array<string>
     */
    private function fetch(bool $refresh): array
    {
        $this->fetches[] = $refresh;

        return $this->published;
    }

    public function testCachedKeysAreReused(): void
    {
        $keys = $this->keys();

        $this->assertSame(['key-1'], $keys->get($this->fetch(...)));
        $this->assertSame(['key-1'], $keys->get($this->fetch(...)));
        $this->assertSame([false], $this->fetches);
    }

    public function testRefreshesAreSpacedByTheCooldown(): void
    {
        $keys = $this->keys();
        $keys->get($this->fetch(...));
        $this->published = ['key-2'];

        // A burst of failing deliveries refetches at most once per cooldown.
        $this->now += 61;
        $this->assertSame(['key-2'], $keys->get($this->fetch(...), refresh: true));
        for ($i = 0; $i < 100; $i++) {
            $this->assertSame(['key-2'], $keys->get($this->fetch(...), refresh: true));
        }
        $this->assertSame([false, true], $this->fetches);

        $this->now += 60;
        $keys->get($this->fetch(...), refresh: true);
        $this->assertSame([false, true, true], $this->fetches);
    }

    public function testRefreshWithinCooldownOfTheFirstFetchIsSkipped(): void
    {
        $keys = $this->keys();
        $keys->get($this->fetch(...));

        $this->now += 10;
        $this->assertSame(['key-1'], $keys->get($this->fetch(...), refresh: true));
        $this->assertSame([false], $this->fetches);
    }

    public function testFailedFetchesAreNotCachedButAreSpaced(): void
    {
        $keys = $this->keys();
        $this->published = [];

        $this->assertSame([], $keys->get($this->fetch(...)));
        $this->assertSame([], $keys->get($this->fetch(...)));
        $this->assertSame([false], $this->fetches);

        $this->published = ['key-1'];
        $this->now += 60;
        $this->assertSame(['key-1'], $keys->get($this->fetch(...)));
        $this->assertSame([false, false], $this->fetches);
    }
}
