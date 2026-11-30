<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * A Database that finds nothing and refuses every write.
 */
final class UnavailableDatabase extends Database
{
    private Authorization $skipping;

    public function __construct()
    {
        $this->skipping = new Authorization();
    }

    #[\Override]
    public function getAuthorization(): Authorization
    {
        return $this->skipping;
    }

    #[\Override]
    public function findOne(string $collection, array $queries = []): Document
    {
        return new Document();
    }

    #[\Override]
    public function createDocument(string $collection, Document $document): Document
    {
        throw new \RuntimeException('Database unavailable.');
    }

    #[\Override]
    public function updateDocument(string $collection, string $id, Document $document): Document
    {
        throw new \RuntimeException('Database unavailable.');
    }
}
