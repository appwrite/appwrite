<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Document;

/**
 * The source collections one project move carries, and how each maps onto the
 * destination.
 *
 * A destination that shares tables across tenants assigns its own sequences, so any
 * name or id derived from a source sequence (`database_{D}`, `database_{D}_collection_{C}`,
 * `bucket_{B}`, junctions `_{A}_{B}`, attribute and index ids
 * `{databaseSequence}_{collectionSequence}_{key}`) is rewritten rather than copied,
 * or every project would land on the same destination name.
 */
interface Scope
{
    /**
     * @throws Vanished when the source parent row that names the collection is gone
     */
    public function translate(string $collection): string;

    /**
     * Rewrite a document id whose value embeds source sequences into its destination
     * form; identity for every other id.
     *
     * @throws Vanished when a sequence the id embeds no longer resolves
     */
    public function translateId(string $collection, string $documentId): string;

    /**
     * Rewrite the sequence-derived attributes of a source row for its destination.
     *
     * @throws Vanished when a parent the row names by sequence no longer resolves
     */
    public function translateDocument(string $collection, Document $document): Document;

    /**
     * Whether the destination keeps the source `$sequence` of a row of the collection
     * rather than assigning its own.
     */
    public function preservesSequence(string $collection): bool;

    /**
     * A source row the move left behind, and why.
     */
    public function skipped(string $collection, string $documentId, string $reason): void;

    /**
     * @return array<string, list<string>> source collection => uids of the rows left behind
     */
    public function skips(): array;

    /**
     * What the move could not carry across faithfully, human-readable.
     *
     * @return list<string>
     */
    public function discrepancies(): array;
}
