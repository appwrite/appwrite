<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Generator;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound as NotFoundException;
use Utopia\Database\PermissionType;

final class CursorRecordingDatabase extends Database
{
    /** @var list<string> */
    public array $cursors = [];

    /**
     * @param array<string, list<Document>> $rows
     * @param list<string> $collections Collections with a metadata row
     * @param list<string>|null $tables Collections with a table, when not every metadata row has one
     */
    public function __construct(public readonly array $rows, private readonly array $collections, private readonly ?array $tables = null)
    {
    }

    #[\Override]
    public function findCollection(string $collection): ?Collection
    {
        return \in_array($collection, $this->collections, true) ? Collection::fromArray(['$id' => $collection]) : null;
    }

    #[\Override]
    public function collectionExists(string $collection, ?string $database = null): bool
    {
        return \in_array($collection, $this->tables ?? $this->collections, true);
    }

    /** @var array<string, array<string, array<string, mixed>>> */
    public array $stored = [];

    /** @var list<string> Ids deleted by another request once the task has read them */
    public array $deleted = [];

    #[\Override]
    public function updateDocument(string $collection, string $id, Document $document): Document
    {
        foreach ($this->rows[$collection] ?? [] as $row) {
            if ($row->getId() === $id && !\in_array($id, $this->deleted, true)) {
                $this->stored[$collection][$id] = \array_merge($this->stored[$collection][$id] ?? $row->getArrayCopy(), $document->getArrayCopy());

                return new Document($this->stored[$collection][$id]);
            }
        }

        return new Document();
    }

    #[\Override]
    public function cursor(string $collection, array $queries = [], int $batchSize = self::CURSOR_BATCH_SIZE, PermissionType $forPermission = PermissionType::Read): Generator
    {
        if (!\in_array($collection, $this->tables ?? $this->collections, true)) {
            throw new NotFoundException('Collection not found');
        }

        $this->cursors[] = $collection;

        yield from $this->rows[$collection] ?? [];
    }
}
