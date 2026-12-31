<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Document;
use Utopia\Database\PermissionType;
use Utopia\Query\CursorDirection;

/**
 * A SQLite database in memory that records which collections are queried.
 */
final class RecordingSQLite extends SQLite
{
    /** @var list<string> the collection of each query that reached the database */
    public array $finds = [];

    public function __construct()
    {
        parent::__construct(new \PDO('sqlite::memory:'));
    }

    #[\Override]
    public function find(Document $collection, array $queries = [], ?int $limit = 25, ?int $offset = null, array $orderAttributes = [], array $orderTypes = [], array $cursor = [], CursorDirection $cursorDirection = CursorDirection::After, PermissionType $forPermission = PermissionType::Read, bool $forUpdate = false): array
    {
        $this->finds[] = $collection->getId();

        return parent::find($collection, $queries, $limit, $offset, $orderAttributes, $orderTypes, $cursor, $cursorDirection, $forPermission, $forUpdate);
    }
}
