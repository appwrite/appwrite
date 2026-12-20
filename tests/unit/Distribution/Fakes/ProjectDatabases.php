<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Resolves every project to one database, recording which projects were resolved.
 */
final class ProjectDatabases
{
    /** @var list<string> */
    public array $resolved = [];

    public function __construct(private readonly Database $database)
    {
    }

    public function __invoke(Document $project): Database
    {
        $this->resolved[] = $project->getId();

        return $this->database;
    }
}
