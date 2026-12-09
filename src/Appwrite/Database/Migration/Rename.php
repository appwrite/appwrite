<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Document;

final class Rename implements Scope
{
    /**
     * @var array<string, array<string, string>> source collection => uid => why the row was left behind
     */
    private array $skips = [];

    /**
     * @param array<string, string> $names source collection => destination collection
     */
    public function __construct(private readonly array $names)
    {
    }

    public function translate(string $collection): string
    {
        return $this->names[$collection] ?? throw new Vanished("{$collection} is not renamed");
    }

    public function translateId(string $collection, string $documentId): string
    {
        return $documentId;
    }

    public function translateDocument(string $collection, Document $document): Document
    {
        return clone $document;
    }

    public function preservesSequence(string $collection): bool
    {
        return true;
    }

    public function skipped(string $collection, string $documentId, string $reason): void
    {
        $this->skips[$collection][$documentId] ??= $reason;
    }

    public function skips(): array
    {
        return \array_map(
            static fn (array $rows): array => \array_map(\strval(...), \array_keys($rows)),
            $this->skips,
        );
    }

    public function discrepancies(): array
    {
        $discrepancies = [];

        foreach ($this->skips as $collection => $rows) {
            foreach ($rows as $documentId => $reason) {
                $discrepancies[] = "{$collection}/{$documentId} was not carried: {$reason}";
            }
        }

        return $discrepancies;
    }
}
