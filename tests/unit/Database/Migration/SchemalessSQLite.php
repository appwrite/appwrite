<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Utopia\Database\Adapter\Feature\Schemaless;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Capability;
use Utopia\Database\Database;

/**
 * A SQLite connection with a schemaless mode, standing in for the Mongo pool behind a
 * documentsdb database: in that mode it reports no defined attributes, as Mongo does.
 * It still stores only declared columns, so it proves what a handle and a scope keep,
 * not what Mongo writes.
 */
final class SchemalessSQLite extends SQLite implements Schemaless
{
    private bool $schemaless = false;

    public function setSchemaless(bool $schemaless): static
    {
        $this->schemaless = $schemaless;

        return $this;
    }

    public function isSchemaless(): bool
    {
        return $this->schemaless;
    }

    #[\Override]
    public function supports(Capability $capability): bool
    {
        if ($capability === Capability::DefinedAttributes) {
            return !$this->schemaless;
        }

        return parent::supports($capability);
    }

    #[\Override]
    public function exists(string $database): bool
    {
        return $this->collectionExists($database, Database::METADATA);
    }
}
