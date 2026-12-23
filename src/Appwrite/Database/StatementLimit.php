<?php

namespace Appwrite\Database;

use Utopia\Database\Event;
use Utopia\Database\Hook\Transform;

/**
 * Limits the time of each SELECT in the statement itself: the session and its own timeout stay as they are. MySQL reads
 * the hint and MariaDB the /*M! comment; to other engines both are comments.
 */
final readonly class StatementLimit implements Transform
{
    public function __construct(private int $milliseconds)
    {
    }

    #[\Override]
    public function transform(Event $event, string $query): string
    {
        $limit = \sprintf(
            '/*M!100100 SET STATEMENT max_statement_time=%s FOR */ SELECT /*+ MAX_EXECUTION_TIME(%d) */',
            $this->milliseconds / 1000,
            $this->milliseconds,
        );

        // The database's comments come first
        return \preg_replace('~\A(?>\s*/\*.*?\*/)*+\s*+\KSELECT\b~is', $limit, $query, 1) ?? $query;
    }
}
