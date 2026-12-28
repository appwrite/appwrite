<?php

namespace Appwrite\Vcs;

use Psr\Http\Client\ClientExceptionInterface;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\RepositoryNotFound;

/**
 * Decides whether the commit a webhook delivery names can be trusted.
 *
 * A provider without installation-scoped webhooks signs every delivery with
 * the one instance-wide secret Appwrite registers on each connected
 * repository, so anyone holding it can name any repository, branch, pull
 * request and commit. Such a commit is only trusted once the provider itself
 * reports it as the head of the named pull request and its branch, or of the
 * branch for a push.
 * Deliveries from a provider with installation-scoped webhooks, signed per
 * installation like a GitHub App's, are trusted as they come.
 */
class DeliveredCommit
{
    /** @var array<string, string|null> Branch heads already looked up, by owner/repository/branch */
    private array $heads = [];

    /** @var array<string, array{ref: string, sha: string, external: ?bool}> Pull request heads already looked up, by owner/repository#number */
    private array $pullRequestHeads = [];

    public function __construct(
        private readonly Git $vcs,
    ) {
    }

    /**
     * Whether deliveries are signed per installation, so their body can be taken as it comes.
     */
    public function isInstallationScoped(): bool
    {
        return \in_array(Git::WEBHOOK_SCOPE_INSTALLATION, $this->vcs->getSupportedWebhookScopes(), true);
    }

    public function isTrusted(string $owner, string $repositoryName, string $branch, string $pullRequestId, string $commitHash): bool
    {
        if ($this->isInstallationScoped()) {
            return true;
        }

        if ($commitHash === '') {
            return false;
        }

        if ($pullRequestId !== '') {
            if (!\ctype_digit($pullRequestId)) {
                return false;
            }

            $key = "{$owner}/{$repositoryName}#{$pullRequestId}";
            if (!\array_key_exists($key, $this->pullRequestHeads)) {
                $pullRequest = $this->vcs->getPullRequest($owner, $repositoryName, (int) $pullRequestId);
                $head = \is_array($pullRequest['head'] ?? null) ? $pullRequest['head'] : [];
                $this->pullRequestHeads[$key] = [
                    'ref' => \strval($head['ref'] ?? ''),
                    'sha' => \strval($head['sha'] ?? ''),
                    'external' => self::external($pullRequest),
                ];
            }

            $head = $this->pullRequestHeads[$key];

            return $head['sha'] === $commitHash && $head['ref'] === $branch;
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

    /**
     * Whether the provider reports the pull request as coming from another repository (a fork),
     * once isTrusted() has read it; null when the provider does not say. A delivery signed with
     * the instance-wide secret can claim any source repository, so this replaces its claim.
     */
    public function isExternal(string $owner, string $repositoryName, string $pullRequestId): ?bool
    {
        return $this->pullRequestHeads["{$owner}/{$repositoryName}#{$pullRequestId}"]['external'] ?? null;
    }

    /**
     * Whether a failed provider lookup may succeed if the delivery is retried: the provider was
     * unreachable, timed out, rate limited or failed. A pull request it reports missing or
     * unreadable, or an API it does not offer, refuses the delivery instead.
     */
    public static function isTransient(\Throwable $error): bool
    {
        $code = (int) $error->getCode();

        return $code === 408
            || $code === 429
            || $code >= 500
            || ($code === 0 && $error->getPrevious() instanceof ClientExceptionInterface);
    }

    /**
     * @param array<mixed> $pullRequest
     */
    private static function external(array $pullRequest): ?bool
    {
        if (\is_bool($pullRequest['external'] ?? null)) {
            return $pullRequest['external'];
        }

        // Gitea, Forgejo and GitHub name the head and base repositories
        $head = $pullRequest['head']['repo']['full_name'] ?? null;
        $base = $pullRequest['base']['repo']['full_name'] ?? null;
        if (\is_string($head) && $head !== '' && \is_string($base) && $base !== '') {
            return \strtolower($head) !== \strtolower($base);
        }

        return null;
    }

    /**
     * The commit's message as the provider stores it, not as a delivery quotes it.
     */
    public function message(string $owner, string $repositoryName, string $commitHash): string
    {
        $message = $this->vcs->getCommit($owner, $repositoryName, $commitHash)['commitMessage'] ?? '';

        return \is_string($message) ? $message : '';
    }
}
