<?php

declare(strict_types=1);

namespace Tests\E2E\Support\Databases\Oracle;

final readonly class Customer
{
    public function __construct(
        public string $id,
        public string $name,
        public bool $hidden,
    ) {
    }
}
