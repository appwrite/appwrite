<?php

namespace Appwrite\Vcs;

use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\RepositoryNotFound;

/**
 * Decides whether the commit a webhook delivery names can be trusted.
 *
 * A provider without installation-scoped webhooks signs every delivery with
 * the one instance-wide secret Appwrite registers on each connected
 * repository, so anyone holding it can name any repository, branch, pull
 * request and commit. Such a commit is only trusted once the provider itself
 * reports it as the head of the pull request, or of the branch for a push.
 * Deliveries from a provider with installation-scoped webhooks, signed per
 * installation like a GitHub App's, are trusted as they come.
 */
class DeliveredCommit
{
    /** @var array<string, string|null> Branch heads already looked up, by owner/repository/branch */
    private array $heads = [];

    public function __construct(
        private readonly Git $vcs,
    ) {
    }

    public function isTrusted(string $owner, string $repositoryName, string $branch, string $pullRequestId, string $commitHash): bool
    {
        if (\in_array(Git::WEBHOOK_SCOPE_INSTALLATION, $this->vcs->getSupportedWebhookScopes(), true)) {
            return true;
        }

        if ($commitHash === '') {
            return false;
        }

        if ($pullRequestId !== '') {
            $pullRequest = $this->vcs->getPullRequest($owner, $repositoryName, (int) $pullRequestId);
            $head = \is_array($pullRequest['head'] ?? null) ? $pullRequest['head'] : [];

            return ($head['sha'] ?? '') === $commitHash;
        }

        $key = "{$owner}/{$repositoryName}/{$branch}";
        if (!\array_key_exists($key, $this->heads)) {
            try {
                $this->heads[$key] = $this->vcs->getLatestCommit($owner, $repositoryName, $branch)['commitHash'] ?? '';
            } catch (RepositoryNotFound) {
                $this->heads[$key] = null;
            }
        }

        return $this->heads[$key] === $commitHash;
    }
}
