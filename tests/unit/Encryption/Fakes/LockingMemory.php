<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Tests\Unit\Utopia\Database\Adapter\ConnectedMemory;
use Utopia\Database\Document;

/**
 * A database another client writes to just before a row is locked.
 */
final class LockingMemory extends ConnectedMemory
{
    /** @var array<string, callable(Document): Document> What the other client stores, by row id */
    public array $beforeLock = [];

    #[\Override]
    public function getDocument(Document $collection, string $id, array $queries = [], bool $forUpdate = false): Document
    {
        $write = $this->beforeLock[$id] ?? null;
        if ($forUpdate && $write !== null) {
            unset($this->beforeLock[$id]);
            parent::updateDocument($collection, $id, $write(parent::getDocument($collection, $id)), true);
        }

        return parent::getDocument($collection, $id, $queries, $forUpdate);
    }
}
