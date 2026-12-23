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
        // The database's comments come first
        $statement = \ltrim($query);
        while (\str_starts_with($statement, '/*') && ($end = \strpos($statement, '*/', 2)) !== false) {
            $statement = \ltrim(\substr($statement, $end + 2));
        }

        if (\strcasecmp(\substr($statement, 0, 6), 'SELECT') !== 0) {
            return $query;
        }

        return \sprintf(
            '%s/*M!100100 SET STATEMENT max_statement_time=%s FOR */ SELECT /*+ MAX_EXECUTION_TIME(%d) */%s',
            \substr($query, 0, \strlen($query) - \strlen($statement)),
            $this->milliseconds / 1000,
            $this->milliseconds,
            \substr($statement, 6),
        );
    }
}
