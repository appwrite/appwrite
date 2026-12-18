<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Document;

interface Scope
{
    /**
     * @throws Vanished when the source parent row that names the collection is gone
     */
    public function translate(string $collection): string;

    /**
     * @throws Vanished when a sequence the id embeds no longer resolves
     */
    public function translateId(string $collection, string $documentId): string;

    /**
     * @throws Vanished when a parent the row names by sequence no longer resolves
     */
    public function translateDocument(string $collection, Document $document): Document;

    public function preservesSequence(string $collection): bool;

    public function skipped(string $collection, string $documentId, string $reason): void;

    /**
     * @return array<string, list<string>> source collection => uids of the rows left behind
     */
    public function skips(): array;

    /**
     * @return list<string>
     */
    public function discrepancies(): array;
}
