<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Balancer\Algorithm;

use Utopia\Balancer\Algorithm;
use Utopia\Balancer\Option;

class RoundRobin extends Algorithm
{
    public function getName(): string
    {
    }

    private int $index;

    /**
     * @param int $lastIndex  the index of the option picked last; -1 starts at the first
     */
    public function __construct(int $lastIndex)
    {
    }

    public function getIndex(): int
    {
    }

    public function setIndex(int $lastIndex): self
    {
    }

    /**
     * The option after the last one picked, or the first when that was the last.
     *
     * @param Option[] $options
     */
    public function run(array $options): ?Option
    {
    }
}
