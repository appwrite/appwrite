<?php

namespace Appwrite\Database\Migration;

use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;

/**
 * Points platform rows at the relocated project rows.
 *
 * Every {@see PlatformReference} of the project is resolved through its uid sibling
 * against the destination row of the same tenant, and only a pointer whose value
 * differs is written. It never throws on data it does not understand: an unknown
 * type is skipped with a warning and a uid with no destination row keeps its value.
 * Pure over (uid, destination), so a re-run changes nothing.
 */
final readonly class Repoint
{
    private const int PAGE = 100;

    /**
     * @return int platform rows changed
     */
    public function run(Database $dbForPlatform, Database $destination, Document $project): int
    {
        $changed = 0;

        foreach (PlatformReference::all() as $reference) {
            [$count, $unknown] = $this->walk($dbForPlatform, $destination, $project, $reference, true);
            $changed += $count;

            foreach ($unknown as $type) {
                Console::warning("Repoint left {$reference->collection}.{$reference->column} rows of type '{$type}' untouched for project {$project->getId()}: the type has no target");
            }
        }

        return $changed;
    }

    /**
     * What a run would still change, without changing it: pointers naming a destination
     * row by a sequence that row does not have, and rows of a type no pointer is
     * classified for, which a run leaves holding their source sequences.
     *
     * @return list<string>
     */
    public function verify(Database $dbForPlatform, Database $destination, Document $project): array
    {
        $issues = [];

        foreach (PlatformReference::all() as $reference) {
            [$stale, $unknown] = $this->walk($dbForPlatform, $destination, $project, $reference, false);
            $label = "platform {$reference->collection}.{$reference->column}";

            if ($stale > 0) {
                $issues[] = "{$label}: {$stale} pointer(s) name the wrong destination row";
            }
            foreach ($unknown as $type) {
                $issues[] = "{$label}: rows of type '{$type}' name no classified collection, so they keep their source sequences";
            }
        }

        return $issues;
    }

    /**
     * @return array{0: int, 1: list<string>} pointers that differ (rewritten when
     *         $write), and the types no target is classified for
     */
    private function walk(Database $dbForPlatform, Database $destination, Document $project, PlatformReference $reference, bool $write): array
    {
        $changed = 0;
        $last = null;
        $unknown = [];

        do {
            $queries = [
                Query::equal($reference->project, [$reference->scope($project)]),
                Query::limit(self::PAGE),
            ];
            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $rows = $dbForPlatform->getAuthorization()->skip(fn (): array => $dbForPlatform->find($reference->collection, $queries));
            $last = $rows === [] ? null : $rows[\array_key_last($rows)];

            $pointers = [];
            foreach ($rows as $row) {
                if ((string) $row->getAttribute($reference->column, '') === '') {
                    continue;
                }

                $type = $reference->isPolymorphic() ? (string) $row->getAttribute((string) $reference->typeColumn, '') : '';

                if ($reference->isPolymorphic() && !$reference->knows($type)) {
                    $unknown[$type] = true;
                    continue;
                }

                $target = $reference->resolve($type);
                $uid = (string) $row->getAttribute($reference->idColumn, '');
                if ($target === null || $uid === '') {
                    continue;
                }

                $pointers[] = [$row, $target, $uid];
            }

            $sequences = $this->sequences($destination, $project, $pointers);

            foreach ($pointers as [$row, $target, $uid]) {
                $sequence = $sequences[$target][$uid] ?? null;
                if ($sequence === null || $sequence === (string) $row->getAttribute($reference->column)) {
                    continue;
                }

                if ($write) {
                    $dbForPlatform->getAuthorization()->skip(fn (): Document => $dbForPlatform->updateDocument(
                        $reference->collection,
                        $row->getId(),
                        new Document([$reference->column => $sequence]),
                    ));
                }
                $changed++;
            }
        } while (\count($rows) === self::PAGE);

        return [$changed, \array_map(\strval(...), \array_keys($unknown))];
    }

    /**
     * Destination sequences of the rows a page points at, one query per target.
     *
     * @param list<array{0: Document, 1: string, 2: string}> $pointers
     * @return array<string, array<string, string>> target => uid => sequence
     */
    private function sequences(Database $destination, Document $project, array $pointers): array
    {
        $uids = [];
        foreach ($pointers as [, $target, $uid]) {
            $uids[$target][$uid] = true;
        }

        $sequences = [];
        foreach ($uids as $target => $set) {
            $ids = \array_map(\strval(...), \array_keys($set));

            try {
                $documents = $destination->withTenant(
                    $project->getSequence(),
                    fn (): array => $destination->getAuthorization()->skip(fn (): array => $destination->find($target, [
                        Query::equal('$id', $ids),
                        Query::limit(\count($ids)),
                    ])),
                );
            } catch (NotFound) {
                Console::warning("Repoint left pointers at {$target} untouched for project {$project->getId()}: the destination has no {$target} collection");
                continue;
            }

            foreach ($documents as $document) {
                $sequences[$target][$document->getId()] = (string) $document->getSequence();
            }
        }

        return $sequences;
    }
}
