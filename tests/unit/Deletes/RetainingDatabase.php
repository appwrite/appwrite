<?php

declare(strict_types=1);

namespace Tests\Unit\Deletes;

use Utopia\Database\Database;

/**
 * Drops a collection's table and keeps its `_metadata` definition, as an edition's shared tables can.
 */
final class RetainingDatabase extends Database
{
    #[\Override]
    public function deleteCollection(string $collection): void
    {
        $this->getAdapter()->deleteCollection($collection);
        $this->purgeCachedCollection($collection);
    }
}
