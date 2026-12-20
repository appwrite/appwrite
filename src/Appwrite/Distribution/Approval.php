<?php

namespace Appwrite\Distribution;

use Appwrite\Extend\Exception;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Distribution\Release;

final class Approval
{
    public const string SCOPE = 'distribution.submissions.write';

    public static function isApproved(bool $automatic, string $track): bool
    {
        return $automatic && $track === Release::TRACK_PRODUCTION;
    }

    public static function isTargetApproved(Document $target): bool
    {
        return self::isApproved((bool) $target->getAttribute('automatic', false), (string) $target->getAttribute('track', ''));
    }

    public static function hasApprovedTarget(Database $dbForProject, Document $app): bool
    {
        return !$dbForProject->findOne('distributionTargets', [
            Query::equal('appInternalId', [$app->getSequence()]),
            Query::equal('automatic', [true]),
            Query::equal('track', [Release::TRACK_PRODUCTION]),
        ])->isEmpty();
    }

    /**
     * @param array<string> $scopes
     */
    public static function assert(array $scopes, string $change): void
    {
        if (\in_array(self::SCOPE, $scopes, true)) {
            return;
        }

        throw new Exception(Exception::GENERAL_UNAUTHORIZED_SCOPE, $change . ' needs the ' . self::SCOPE . ' scope.');
    }
}
