<?php

namespace Appwrite\Platform\Modules\VCS\Http\Callback;

use Appwrite\Utopia\Database\Documents\User;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * Completing a Git authorization writes an installation that acts with the user's Git account. The state
 * it completes was signed for whoever could reach the project when the authorization started, and the
 * project may have moved since: a claimed transfer removes its installations (see Transfers\Status\Update).
 */
trait Ownership
{
    /**
     * Write the installation only while the user is a member of the organization that owns the project.
     *
     * Runs the write in a transaction that holds the project row, as a claim does, so a claim either
     * commits first, and the user is no longer a member, or waits and then removes what this wrote.
     *
     * @param callable(Document): Document $write writes the installation for the locked project
     * @return Document|null the installation, or null when the user no longer belongs to the project's organization
     */
    protected function writeInstallationAsMember(Database $dbForPlatform, Authorization $authorization, User $user, string $projectId, callable $write): ?Document
    {
        return $dbForPlatform->withTransaction(function () use ($dbForPlatform, $authorization, $user, $projectId, $write): ?Document {
            $project = $authorization->skip(fn () => $dbForPlatform->getDocument('projects', $projectId, forUpdate: true));

            if ($project->isEmpty() || !$authorization->skip(fn () => $user->isMember($dbForPlatform, (string) $project->getAttribute('teamInternalId', '')))) {
                return null;
            }

            return $write($project);
        });
    }
}
