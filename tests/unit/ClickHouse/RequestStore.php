<?php

declare(strict_types=1);

namespace Tests\Unit\ClickHouse;

use Appwrite\ClickHouse\Store;
use Utopia\Database\Document;

/**
 * A store with one column of each kind its queries compile differently, a
 * Nullable one among them, and no partitions, to test the parts {@see Store}
 * leaves to a subclass.
 */
final class RequestStore extends Store
{
    /** @param int|null $retention Seconds to keep the snapshot instead of the store's retention. */
    public function append(string $projectId, Document $request, bool $async = false, ?int $retention = null): void
    {
        $this->writeSnapshots($projectId, [$request], $async, $retention);
    }

    protected function name(): string
    {
        return 'requests';
    }

    protected function noun(): string
    {
        return 'request';
    }

    protected function schema(): array
    {
        return [
            'method' => 'LowCardinality(String)',
            'tags' => 'Array(String)',
            'cached' => 'UInt8',
            'size' => 'Nullable(UInt64)',
        ];
    }

    protected function key(): array
    {
        return ['projectId', 'id'];
    }

    protected function attributes(): array
    {
        return [
            'method' => ['method', 'String'],
            'tags' => ['tags', 'Array(String)'],
            'cached' => ['cached', 'UInt8'],
            'size' => ['size', 'UInt64'],
        ];
    }

    protected function row(Document $document): array
    {
        return [
            'method' => (string) $document->getAttribute('method', ''),
            'tags' => \array_values($document->getAttribute('tags', [])),
            'cached' => $document->getAttribute('cached', false) ? 1 : 0,
            'size' => $document->getAttribute('size'),
        ];
    }

    protected function rank(Document $document): int
    {
        return 1;
    }
}
