<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Workers;

use Utopia\Database\Database;

/**
 * Fails deleting project key rows, as an engine timeout would, and serves every other call.
 */
final class KeyDeleteFailingDatabase extends Database
{
    #[\Override]
    public function deleteDocuments(
        string $collection,
        array $queries = [],
        int $batchSize = self::BATCH_SIZE,
        ?callable $onNext = null,
    ): int {
        if ($collection === 'projectKeys') {
            throw new \RuntimeException('Project key delete timed out');
        }

        return parent::deleteDocuments($collection, $queries, $batchSize, $onNext);
    }
}
