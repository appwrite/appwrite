<?php

namespace Appwrite\Vcs;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

/**
 * Untracks a closed/merged pull request from every repository connected to
 * it, scoped to a single provider (a GitHub and a GitLab repository can
 * share the same numeric providerRepositoryId, since each is scoped to its
 * own server).
 */
class RepositoryPullRequestCleanup
{
    /**
     * @return array<Document>
     */
    public function repositories(
        Database $dbForPlatform,
        Authorization $authorization,
        string $provider,
        string $providerRepositoryId,
    ): array {
        $repositories = $authorization->skip(fn () => $dbForPlatform->find('repositories', [
            Query::equal('providerRepositoryId', [$providerRepositoryId]),
            Query::orderDesc('$createdAt'),
            Query::limit(100),
        ]));

        return \array_values(\array_filter($repositories, function (Document $repository) use ($dbForPlatform, $authorization, $provider) {
            $installation = $authorization->skip(fn () => $dbForPlatform->getDocument('installations', $repository->getAttribute('installationId', '')));

            return !$installation->isEmpty() && $installation->getAttribute('provider', 'github') === $provider;
        }));
    }

    /**
     * @param array<Document> $repositories
     */
    public function untrack(
        Database $dbForPlatform,
        Authorization $authorization,
        array $repositories,
        int|string $providerPullRequestId,
    ): void {
        foreach ($repositories as $repository) {
            $providerPullRequestIds = $repository->getAttribute('providerPullRequestIds', []);

            if (\in_array($providerPullRequestId, $providerPullRequestIds)) {
                $providerPullRequestIds = \array_values(\array_diff($providerPullRequestIds, [$providerPullRequestId]));
                $authorization->skip(fn () => $dbForPlatform->updateDocument('repositories', $repository->getId(), new Document(['providerPullRequestIds' => $providerPullRequestIds])));
            }
        }
    }
}
