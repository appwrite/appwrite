<?php

// Registered by the utopia PHP extension (crates/extension in appwrite/appwrite). This file only
// declares the class for static analysis and editors; it is never loaded.

namespace Utopia\Balancer;

class Balancer
{
    private Algorithm $algo;

    /**
     * @var callable[]
     */
    private array $filters = [];

    /**
     * @var Option[]
     */
    private array $options = [];

    public function __construct(Algorithm $algo)
    {
    }

    public function getAlgo(): Algorithm
    {
    }

    public function addOption(Option $option): self
    {
    }

    /**
     * @return Option[]
     */
    public function getOptions(): array
    {
    }

    public function addFilter(callable $filter): self
    {
    }

    /**
     * Every option that passed all filters, in the order they were added.
     *
     * `run()` narrows this to one option through the algorithm. Callers that
     * have to act on all of them — fanning a request out to every option that
     * qualifies, rather than balancing between them — read them here.
     *
     * @return Option[]
     */
    public function getFilteredOptions(): array
    {
    }

    /**
     * The option the algorithm picks from the filtered options, or null when none passed.
     */
    public function run(): ?Option
    {
    }
}
