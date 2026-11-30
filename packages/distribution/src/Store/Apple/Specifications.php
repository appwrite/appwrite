<?php

declare(strict_types=1);

namespace Utopia\Distribution\Store\Apple;

final readonly class Specifications
{
    /**
     * @param array<string, list<array{width: int, height: int}>> $groups
     */
    public function __construct(
        private array $groups,
    ) {
    }

    public function isEmpty(): bool
    {
        return $this->groups === [];
    }

    public function isGroup(string $group): bool
    {
        return isset($this->groups[$group]);
    }

    /**
     * @return list<array{width: int, height: int}>
     */
    public function dimensions(string $group): array
    {
        return $this->groups[$group] ?? [];
    }
}
