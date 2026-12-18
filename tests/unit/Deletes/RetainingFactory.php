<?php

declare(strict_types=1);

namespace Tests\Unit\Deletes;

use Appwrite\Database\Factory;
use Utopia\Database\Adapter;
use Utopia\Database\Database;

final class RetainingFactory extends Factory
{
    #[\Override]
    protected function newDatabase(Adapter $adapter, ?Database $destination = null): Database
    {
        return new RetainingDatabase($adapter, $this->cache);
    }
}
