<?php

namespace Appwrite\Vcs;

use Appwrite\Extend\Exception;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;
use Utopia\VCS\Adapter\Git;

class RepositoryWebhooks
{
    public function __construct(
        protected Factory $vcsFactory,
    ) {
    }

    /**
     * Wait for the first link to finish. If it outlasts the wait, request a webhook for this
     * link too, since the first provider call may still fail.
     */
    public function link(
        Git $adapter,
        Document $installation,
        Database $dbForPlatform,
        Document $repository,
        string $owner,
        string $repositoryName,
    ): Document {
        $scopes = $adapter->getSupportedWebhookScopes();
        if (\in_array(Git::WEBHOOK_SCOPE_INSTALLATION, $scopes, true) || !\in_array(Git::WEBHOOK_SCOPE_REPOSITORY, $scopes, true)) {
            return $dbForPlatform->createDocument('repositories', $repository);
        }

        $repositoryId = $repository->getAttribute('providerRepositoryId');
        $key = 'hook-' . \substr(\hash('sha256', $installation->getSequence() . ':' . $repositoryId), 0, 30);
        $locks = new Locks($dbForPlatform);
        $holder = $locks->acquire($key, throwOnError: true);
        try {
            $needsWebhook = true;
            if ($holder !== null) {
                $existing = $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->withTransaction(fn () => $dbForPlatform->findOne('repositories', [
                    Query::equal('installationInternalId', [$installation->getSequence()]),
                    Query::equal('providerRepositoryId', [$repositoryId]),
                ])));
                $locks->assertHeld($key, $holder);
                $needsWebhook = $existing->isEmpty();
            }

            $link = $dbForPlatform->createDocument('repositories', $repository);
            if ($needsWebhook) {
                try {
                    $this->createWebhook($adapter, $installation, $owner, $repositoryName);
                } catch (\Throwable $error) {
                    $dbForPlatform->deleteDocument('repositories', $link->getId());
                    throw $error;
                }
            }

            return $link;
        } finally {
            if ($holder !== null) {
                $locks->release($key, $holder);
            }
        }
    }

    private function createWebhook(Git $adapter, Document $installation, string $owner, string $repositoryName): void
    {
        $provider = $installation->getAttribute('provider', '');
        if (empty($provider)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Missing VCS provider for installation: ' . $installation->getId());
        }

        $url = $this->buildWebhookUrl($provider);
        $secret = $this->vcsFactory->getWebhookSecret($provider);

        try {
            $adapter->createWebhook($owner, $repositoryName, $url, $secret);
        } catch (\Throwable $error) {
            throw new Exception(Exception::GENERAL_PROVIDER_FAILURE, 'Failed to create repository webhook: ' . $error->getMessage());
        }
    }

    protected function buildWebhookUrl(string $provider): string
    {
        $endpoint = System::getEnv('_APP_VCS_WEBHOOK_URL', '');
        if (empty($endpoint)) {
            $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
            $endpoint = $protocol . '://' . System::getEnv('_APP_DOMAIN', 'localhost');
        }

        $endpoint = \rtrim($endpoint, '/');
        if (\str_ends_with($endpoint, '/v1')) {
            $endpoint = \substr($endpoint, 0, -3);
        }

        return $endpoint . '/v1/vcs/' . $provider . '/events';
    }
}
