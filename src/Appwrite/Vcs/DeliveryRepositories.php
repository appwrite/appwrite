<?php

namespace Appwrite\Vcs;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;

/**
 * The repositories a provider's webhook delivery deploys. A delivery is
 * signed for the installation that sent it, so it reaches only repositories
 * connected through that installation, never ones connected through another
 * installation of the same provider.
 */
readonly class DeliveryRepositories
{
    private const int LIMIT = 100;

    public function __construct(
        private Database $dbForPlatform,
        private Authorization $authorization,
        private string $provider,
    ) {
    }

    /**
     * Repositories with this provider repository id connected through the installation that sent the delivery.
     *
     * @param array<Query> $queries
     * @return array<Document>
     */
    public function connected(string $providerRepositoryId, string $providerInstallationId, array $queries = []): array
    {
        return $this->find($providerRepositoryId, $providerInstallationId, $queries, false);
    }

    /**
     * Repositories with this provider repository id connected through the installation that sent the delivery,
     * and those connected through another installation whose project has the delivering installation too,
     * which can move to it.
     *
     * @param array<Query> $queries
     * @return array<Document>
     */
    public function movable(string $providerRepositoryId, string $providerInstallationId, array $queries = []): array
    {
        return $this->find($providerRepositoryId, $providerInstallationId, $queries, true);
    }

    /**
     * The installation a repository deploys the delivery through: the one it is connected through when that sent
     * the delivery, or else its project's installation that did. Empty when its project does not have the
     * delivering installation, which then deploys nothing.
     */
    public function receiving(Document $repository, Document $project, string $providerInstallationId): Document
    {
        if ($providerInstallationId === '') {
            return new Document();
        }

        $current = $this->authorization->skip(fn () => $this->dbForPlatform->getDocument('installations', $repository->getAttribute('installationId', '')));
        if ($current->getAttribute('providerInstallationId', '') === $providerInstallationId) {
            return $current;
        }

        return $this->authorization->skip(fn () => $this->dbForPlatform->findOne('installations', [
            Query::equal('provider', [$this->provider]),
            Query::equal('providerInstallationId', [$providerInstallationId]),
            Query::equal('projectInternalId', [$project->getSequence()]),
        ]));
    }

    /**
     * @param array<Query> $queries
     * @return array<Document>
     */
    private function find(string $providerRepositoryId, string $providerInstallationId, array $queries, bool $movable): array
    {
        if ($providerInstallationId === '') {
            return [];
        }

        $found = [];
        $cursor = null;

        do {
            $page = $this->authorization->skip(fn () => $this->dbForPlatform->find('repositories', [
                Query::equal('providerRepositoryId', [$providerRepositoryId]),
                ...$queries,
                Query::limit(self::LIMIT),
                ...($cursor === null ? [] : [Query::cursorAfter($cursor)]),
            ]));

            $installationIds = \array_values(\array_unique(\array_filter(\array_map(fn (Document $repository) => $repository->getAttribute('installationId', ''), $page))));
            $installations = empty($installationIds) ? [] : $this->authorization->skip(fn () => $this->dbForPlatform->find('installations', [
                Query::equal('$id', $installationIds),
                Query::equal('provider', [$this->provider]),
                Query::limit(\count($installationIds)),
            ]));

            $connectedIds = [];
            $otherIds = [];
            foreach ($installations as $installation) {
                if ($installation->getAttribute('providerInstallationId', '') === $providerInstallationId) {
                    $connectedIds[] = $installation->getId();
                } else {
                    $otherIds[] = $installation->getId();
                }
            }

            $receivingProjectInternalIds = $movable ? $this->receivingProjectInternalIds($page, $otherIds, $providerInstallationId) : [];

            foreach ($page as $repository) {
                $installationId = $repository->getAttribute('installationId', '');
                if (\in_array($installationId, $connectedIds, true)
                    || (\in_array($installationId, $otherIds, true) && \in_array($repository->getAttribute('projectInternalId', ''), $receivingProjectInternalIds, true))) {
                    $found[] = $repository;
                }
            }

            $cursor = \count($page) === self::LIMIT ? $page[\array_key_last($page)] : null;
        } while ($cursor !== null && \count($found) < self::LIMIT);

        return \array_slice($found, 0, self::LIMIT);
    }

    /**
     * Internal ids of the projects, among those of repositories connected through the given installations,
     * that have the delivering installation.
     *
     * @param array<Document> $repositories
     * @param array<string> $installationIds
     * @return array<string>
     */
    private function receivingProjectInternalIds(array $repositories, array $installationIds, string $providerInstallationId): array
    {
        $projectInternalIds = \array_values(\array_unique(\array_map(
            fn (Document $repository) => $repository->getAttribute('projectInternalId', ''),
            \array_filter($repositories, fn (Document $repository) => \in_array($repository->getAttribute('installationId', ''), $installationIds, true)),
        )));
        if (empty($projectInternalIds)) {
            return [];
        }

        $installations = $this->authorization->skip(fn () => $this->dbForPlatform->find('installations', [
            Query::equal('provider', [$this->provider]),
            Query::equal('providerInstallationId', [$providerInstallationId]),
            Query::equal('projectInternalId', $projectInternalIds),
            Query::limit(\count($projectInternalIds)),
        ]));

        return \array_map(fn (Document $installation) => $installation->getAttribute('projectInternalId', ''), $installations);
    }
}
