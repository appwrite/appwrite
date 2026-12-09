<?php

namespace Appwrite\Database\Migration;

use Appwrite\Execution\Store;
use Generator;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;

/**
 * Moves a relocated project's executions onto its functions' and sites' new
 * `$sequence`. `resourceInternalId` is in the store's sort key, so each live
 * execution is written again under the new id, then the old snapshots are
 * retired up to the instant read before the rewrite, so a straggler written
 * meanwhile stays live for the next run. Never {@see Store::deleteByResource()}:
 * its tombstones carry the top version rank and would hide the rewritten
 * executions from {@see Store::get()} too.
 */
readonly class ExecutionRepoint
{
    private const int PAGE = 500;

    private const int SLICE = 500_000;

    private const string DEPLOYMENTS = 'deployments';

    private const array RESOURCES = [RESOURCE_TYPE_FUNCTIONS, RESOURCE_TYPE_SITES];

    /**
     * @param int $slice Snapshots of one resource a single retire statement groups at most.
     */
    public function __construct(
        private int $slice = self::SLICE,
    ) {
    }

    /**
     * @return int executions rewritten
     */
    public function run(Store $store, Database $source, Database $destination, Document $project): int
    {
        $rewritten = 0;
        $deployments = [];

        foreach (self::RESOURCES as $type) {
            if (!$this->present($source, $type)) {
                continue;
            }

            foreach ($this->pages($source, $type) as $page) {
                $targets = $this->sequences($destination, $project, $type, \array_map(static fn (Document $resource): string => $resource->getId(), $page));

                foreach ($page as $resource) {
                    $from = (string) $resource->getSequence();
                    $to = $targets[$resource->getId()] ?? null;
                    if ($to === null || $to === $from) {
                        continue;
                    }

                    $rewritten += $this->move($store, $destination, $project, $deployments, $type, $resource->getId(), $from, $to);
                }
            }
        }

        return $rewritten;
    }

    private function present(Database $source, string $collection): bool
    {
        return $source->collectionExists($collection)
            && $source->getAuthorization()->skip(static fn (): bool => $source->findCollection($collection) !== null);
    }

    /**
     * @return Generator<int, list<Document>>
     */
    private function pages(Database $source, string $collection): Generator
    {
        $last = null;

        do {
            $queries = [Query::orderAsc('$sequence'), Query::limit(self::PAGE)];
            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $page = \array_values($source->getAuthorization()->skip(static fn (): array => $source->find($collection, $queries)));
            if ($page === []) {
                return;
            }

            yield $page;

            $last = $page[\array_key_last($page)];
        } while (\count($page) === self::PAGE);
    }

    /**
     * @param array<string, ?string> $deployments uid => destination sequence, null when the destination has none
     */
    private function move(Store $store, Database $destination, Document $project, array &$deployments, string $type, string $uid, string $from, string $to): int
    {
        $projectId = $project->getId();
        $instant = $store->instant($projectId, $from, $type, $uid);
        if ($instant === 0) {
            return 0;
        }

        $rewritten = 0;
        $last = null;

        do {
            $queries = [
                Query::equal('resourceInternalId', [$from]),
                Query::equal('resourceType', [$type]),
                Query::equal('resourceId', [$uid]),
                Query::orderAsc('$sequence'),
                Query::limit(self::PAGE),
            ];
            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $page = \array_values($store->find($projectId, $queries));
            if ($page === []) {
                break;
            }

            $this->resolve($destination, $project, $deployments, $page);

            foreach ($page as $execution) {
                $execution->setAttribute('resourceInternalId', $to);

                $deployment = $deployments[(string) $execution->getAttribute('deploymentId', '')] ?? null;
                if ($deployment !== null) {
                    $execution->setAttribute('deploymentInternalId', $deployment);
                }
            }

            $store->upsertMany($projectId, $page);
            $rewritten += \count($page);
            $last = $page[\array_key_last($page)];
        } while (\count($page) === self::PAGE);

        $this->retire($store, $projectId, $type, $uid, $from, $instant);

        return $rewritten;
    }

    /**
     * @param array<string, ?string> $deployments
     * @param list<Document> $executions
     */
    private function resolve(Database $destination, Document $project, array &$deployments, array $executions): void
    {
        $unresolved = [];
        foreach ($executions as $execution) {
            $uid = (string) $execution->getAttribute('deploymentId', '');
            if ($uid !== '' && !\array_key_exists($uid, $deployments)) {
                $unresolved[$uid] = $uid;
            }
        }

        if ($unresolved === []) {
            return;
        }

        $sequences = $this->sequences($destination, $project, self::DEPLOYMENTS, \array_values($unresolved));
        foreach ($unresolved as $uid) {
            $deployments[$uid] = $sequences[$uid] ?? null;
        }
    }

    private function retire(Store $store, string $projectId, string $type, string $uid, string $from, int $instant): void
    {
        $after = '';

        while (true) {
            $upto = $store->boundary($projectId, $from, $type, $uid, $after, $this->slice);
            $store->retire($projectId, $from, $type, $uid, $instant, $after, $upto);

            if ($upto === null) {
                return;
            }

            $after = $upto;
        }
    }

    /**
     * @param list<string> $uids
     * @return array<string, string> uid => destination sequence
     */
    private function sequences(Database $destination, Document $project, string $collection, array $uids): array
    {
        if ($uids === []) {
            return [];
        }

        $documents = $destination->withTenant(
            $project->getSequence(),
            static fn (): array => $destination->getAuthorization()->skip(static fn (): array => $destination->find($collection, [
                Query::equal('$id', $uids),
                Query::limit(\count($uids)),
            ])),
        );

        $sequences = [];
        foreach ($documents as $document) {
            $sequences[$document->getId()] = (string) $document->getSequence();
        }

        return $sequences;
    }
}
