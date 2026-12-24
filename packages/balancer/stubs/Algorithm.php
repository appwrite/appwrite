<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Balancer;

abstract class Algorithm
{
    /**
     * @param Option[] $options
     */
    abstract public function run(array $options): ?Option;

    abstract public function getName(): string;
}
