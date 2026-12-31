<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Utopia\Database\Adapter\Feature\Timeouts;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Document;
use Utopia\Database\Event;

/**
 * An in-memory adapter that records which documents reach storage, so a test
 * can tell a read served by the document cache from one that went to storage. It
 * takes the statement timeouts of a request's handles, and ignores them.
 */
final class RecordingMemory extends Memory implements Timeouts
{
    /** @var list<string> "collection/id" of each document read from storage */
    public array $reads = [];

    #[\Override]
    public function getDocument(Document $collection, string $id, array $queries = [], bool $forUpdate = false): Document
    {
        $this->reads[] = $collection->getId() . '/' . $id;

        return parent::getDocument($collection, $id, $queries, $forUpdate);
    }

    #[\Override]
    public function setTimeout(int $milliseconds, Event $event = Event::All): void
    {
    }

    #[\Override]
    public function clearTimeout(Event $event = Event::All): void
    {
    }

    #[\Override]
    public function getTimeout(Event $event = Event::All): int
    {
        return 0;
    }
}
