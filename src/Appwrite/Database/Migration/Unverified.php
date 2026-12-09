<?php

namespace Appwrite\Database\Migration;

/**
 * A project's copy on the shared tables does not match its dedicated tables, so the
 * project was left on them, unflipped. The next run purges the copy and starts over.
 */
final class Unverified extends \RuntimeException
{
    /**
     * @param list<string> $issues what does not match, human-readable
     */
    public function __construct(
        public readonly string $project,
        public readonly array $issues,
    ) {
        parent::__construct("Project {$project} did not verify on the shared tables: " . \implode('; ', $issues));
    }
}
