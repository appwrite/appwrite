<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

/**
 * The keys distributed locks hold, in memory: each value, the TTL it was last
 * given, and every key taken. Once `$refreshes` lease refreshes have succeeded,
 * the lease is lost to another holder. While `$down`, every command fails as an
 * unreachable server does.
 */
final class LeaseRedis extends \Redis
{
    public const string OTHER = 'another-holder';

    public ?int $refreshes = null;

    public int $calls = 0;

    public bool $down = false;

    /**
     * @var array<string, mixed>
     */
    public array $values = [];

    /**
     * @var array<string, int>
     */
    public array $ttls = [];

    /**
     * @var list<array{string, int}>
     */
    public array $sets = [];

    public function __construct()
    {
    }

    #[\Override]
    public function set(string $key, mixed $value, mixed $options = null): bool
    {
        $this->reach();

        if (\array_key_exists($key, $this->values)) {
            return false;
        }

        $this->values[$key] = $value;
        $this->ttls[$key] = \is_array($options) ? (int) ($options['EX'] ?? 0) : 0;
        $this->sets[] = [$key, $this->ttls[$key]];

        return true;
    }

    #[\Override]
    public function get(string $key): mixed
    {
        $this->reach();

        return $this->values[$key] ?? false;
    }

    /**
     * Answers the refresh and release scripts: both act only while the key
     * still holds the caller's token.
     *
     * @param array<int, string> $args
     */
    #[\Override]
    public function eval(string $script, array $args = [], int $num_keys = 0): mixed
    {
        $this->reach();

        $key = $args[0] ?? '';

        if (\str_contains($script, 'expire')) {
            $this->calls++;

            if ($this->refreshes !== null && $this->calls > $this->refreshes) {
                $this->values[$key] = self::OTHER;
            }
        }

        if (($this->values[$key] ?? null) !== ($args[1] ?? null)) {
            return 0;
        }

        if (\str_contains($script, 'expire')) {
            $this->ttls[$key] = (int) ($args[2] ?? 0);
        }

        if (\str_contains($script, 'del')) {
            unset($this->values[$key], $this->ttls[$key]);
        }

        return 1;
    }

    private function reach(): void
    {
        if ($this->down) {
            throw new \RedisException('Connection refused');
        }
    }
}
