<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Balancer;

class Option
{
    /**
     * @var array<string, mixed>
     */
    private array $state;

    /**
     * @param array<string, mixed> $state
     */
    public function __construct(array $state)
    {
    }

    public function setState(string $key, mixed $value): self
    {
    }

    /**
     * The value stored under $key, or $default when there is none or it is null.
     */
    public function getState(string $key, mixed $default = null): mixed
    {
    }

    public function deleteState(string $key): self
    {
    }

    /**
     * @return array<string, mixed>
     */
    public function getStates(): array
    {
    }
}
