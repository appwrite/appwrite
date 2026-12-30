<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Appwrite\Platform\Workers\Deletes;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Fails between the two steps of a project's delete, as an extending worker's own cleanup there can.
 */
final class InterruptedDeletes extends Deletes
{
    #[\Override]
    protected function deleteProjectRecord(Database $dbForPlatform, Document $project): void
    {
        throw new \RuntimeException('Cleanup failed');
    }
}
