<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Scope;
use Appwrite\Database\Migration\Vanished;
use Utopia\Database\Document;

final class FakeScope implements Scope
{
    /**
     * @var array<string, list<string>>
     */
    private array $skips = [];

    /**
     * @var array<string, array<string, string>>
     */
    private array $reasons = [];

    /**
     * @param array<string, ?string>|null $collections source => destination collection; null keeps every name, and a null or unlisted destination vanishes
     * @param array<string, string> $ids source uid => destination uid
     * @param list<string> $vanished source uids whose translation vanishes
     * @param list<string> $discrepancies
     */
    public function __construct(
        private readonly ?array $collections = null,
        private readonly array $ids = [],
        private readonly array $vanished = [],
        private readonly bool $preserve = false,
        private readonly array $discrepancies = [],
    ) {
    }

    #[\Override]
    public function translate(string $collection): string
    {
        if ($this->collections === null) {
            return $collection;
        }

        return $this->collections[$collection] ?? throw new Vanished("{$collection} has no destination");
    }

    #[\Override]
    public function translateId(string $collection, string $documentId): string
    {
        $this->vanish($collection, $documentId);

        return $this->ids[$documentId] ?? $documentId;
    }

    #[\Override]
    public function translateDocument(string $collection, Document $document): Document
    {
        $this->vanish($collection, $document->getId());

        return $document;
    }

    #[\Override]
    public function preservesSequence(string $collection): bool
    {
        return $this->preserve;
    }

    #[\Override]
    public function skipped(string $collection, string $documentId, string $reason): void
    {
        $this->skips[$collection][] = $documentId;
        $this->reasons[$collection][$documentId] = $reason;
    }

    #[\Override]
    public function skips(): array
    {
        return $this->skips;
    }

    #[\Override]
    public function discrepancies(): array
    {
        return $this->discrepancies;
    }

    /**
     * @return array<string, array<string, string>> source collection => uid => why it was left behind
     */
    public function reasons(): array
    {
        return $this->reasons;
    }

    private function vanish(string $collection, string $documentId): void
    {
        if (\in_array($documentId, $this->vanished, true)) {
            throw new Vanished("{$collection}/{$documentId} lost its parent");
        }
    }
}
