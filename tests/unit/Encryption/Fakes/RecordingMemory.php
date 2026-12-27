<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Utopia\Database\Adapter\Memory;
use Utopia\Database\Document;

/**
 * An in-memory adapter that records which documents reach storage, so a test
 * can tell a read served by the document cache from one that went to storage.
 */
final class RecordingMemory extends Memory
{
    /** @var list<string> "collection/id" of each document read from storage */
    public array $reads = [];

    #[\Override]
    public function getDocument(Document $collection, string $id, array $queries = [], bool $forUpdate = false): Document
    {
        $this->reads[] = $collection->getId() . '/' . $id;

        return parent::getDocument($collection, $id, $queries, $forUpdate);
    }
}
