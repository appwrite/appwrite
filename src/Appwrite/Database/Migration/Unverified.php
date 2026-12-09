<?php

namespace Appwrite\Database\Migration;

final class Unverified extends \RuntimeException
{
    /**
     * @param list<string> $issues
     */
    public function __construct(
        public readonly string $project,
        public readonly array $issues,
    ) {
        parent::__construct("Project {$project} did not verify on the shared tables: " . \implode('; ', $issues));
    }
}
