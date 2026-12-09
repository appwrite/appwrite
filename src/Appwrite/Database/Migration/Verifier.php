<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;

/**
 * The gate before a project is flipped onto the shared tables: confirms the destination
 * holds every source row the move carried, and nothing else, and that every reference
 * the sweep rewrites names the row its uid names.
 *
 * Both handles are scoped to the project, so every count and lookup on the destination
 * matches on the tenant as well as the uid.
 */
final readonly class Verifier
{
    private const int PAGE = 1000;

    private const int SAMPLE = 5;

    private const array CHECKED = [
        CollectionKind::System,
        CollectionKind::Database,
        CollectionKind::Bucket,
    ];

    /**
     * @param array<string> $system the project's system collection ids
     */
    public function __construct(private array $system)
    {
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @param bool $references whether to check the references of the system, database
     *        and bucket collections as well as the rows
     * @return list<string> what does not match, human-readable; empty when verified
     */
    public function verify(Database $source, Database $destination, array $pairs, Scope $scope, bool $references): array
    {
        $issues = [];
        $skips = $scope->skips();

        foreach ($pairs as $pair) {
            \array_push($issues, ...$this->rows($source, $destination, $pair['source'], $pair['destination'], $scope, $skips[$pair['source']] ?? []));

            if ($references && \in_array(CollectionKind::of($pair['destination'], $this->system), self::CHECKED, true)) {
                \array_push($issues, ...$this->references($destination, $pair['destination']));
            }
        }

        return $issues;
    }

    /**
     * Every source row is on the destination under its translated uid unless the move
     * recorded it as left behind, and the destination holds exactly the rows found
     * there, so it carries nothing the source does not hold.
     *
     * @param list<string> $skipped
     * @return list<string>
     */
    private function rows(Database $source, Database $destination, string $sourceCollection, string $destinationCollection, Scope $scope, array $skipped): array
    {
        try {
            $destinationCount = $this->count($destination, $destinationCollection);
        } catch (NotFound) {
            return ["{$destinationCollection}: missing from the destination"];
        }

        $excused = \array_flip($skipped);
        $sourceCount = 0;
        $carried = 0;
        $missing = [];
        $last = null;

        do {
            $page = $this->page($source, $sourceCollection, [Document::ID, Document::SEQUENCE], $last);
            $sourceCount += \count($page);
            $translated = [];

            foreach ($page as $row) {
                $documentId = $row->getId();

                try {
                    $translated[$scope->translateId($sourceCollection, $documentId)] = $documentId;
                } catch (Vanished) {
                    if (!isset($excused[$documentId])) {
                        $missing[] = $documentId;
                    }
                }
            }

            $present = $this->sequences($destination, $destinationCollection, \array_map(\strval(...), \array_keys($translated)));
            $carried += \count($present);

            foreach ($translated as $destinationId => $documentId) {
                if (!isset($present[(string) $destinationId]) && !isset($excused[$documentId])) {
                    $missing[] = $documentId;
                }
            }

            $last = $page[\count($page) - 1] ?? null;
        } while (\count($page) === self::PAGE);

        $issues = [];

        if ($missing !== []) {
            $issues[] = "{$destinationCollection}: " . \count($missing) . ' source row(s) missing from the destination (' . \implode(', ', \array_slice($missing, 0, self::SAMPLE)) . ')';
        }

        if ($destinationCount !== $carried) {
            $issues[] = "{$destinationCollection}: count mismatch (source {$sourceCount}, carried {$carried}, destination {$destinationCount})";
        }

        return $issues;
    }

    /**
     * Every classified reference whose uid names a row the destination holds must hold
     * that row's destination sequence, and every `*InternalId` and polymorphic type must
     * be one the sweep knows, or it would leave the source sequence in place.
     *
     * @return list<string>
     */
    private function references(Database $destination, string $collection): array
    {
        $definition = $destination->getAuthorization()->skip(
            static fn () => $destination->findCollection($collection),
        );
        if ($definition === null) {
            return [];
        }

        $attributes = \array_map(
            static fn (Attribute $attribute): string => $attribute->key,
            $definition->attributes(),
        );

        $issues = \array_map(
            static fn (string $attribute): string => "{$collection}.{$attribute}: no classification covers this internal id, so the sweep leaves its source sequences in place",
            Reference::unclassified($collection, $attributes, $this->system),
        );

        $derived = Reference::derive($collection, $attributes, $this->system);
        if ($derived === []) {
            return $issues;
        }

        $columns = [Document::ID, Document::SEQUENCE];
        foreach ($derived as $reference) {
            \array_push($columns, $reference->internalIdColumn, $reference->idColumn);
            if ($reference->typeColumn !== null) {
                $columns[] = $reference->typeColumn;
            }
        }
        $columns = \array_values(\array_unique($columns));

        $exists = [];
        $unknown = [];
        $wrong = [];
        $last = null;

        do {
            $page = $this->page($destination, $collection, $columns, $last);

            /** @var array<string, array<string, list<array{label: string, internal: string}>>> $pending target => parent uid => naming references */
            $pending = [];

            foreach ($page as $row) {
                foreach ($derived as $reference) {
                    $parent = (string) $row->getAttribute($reference->idColumn, '');
                    if ($parent === '') {
                        continue;
                    }

                    $label = "{$collection}.{$reference->internalIdColumn}";
                    $target = $reference->targetCollection;

                    if ($reference->isPolymorphic()) {
                        $type = (string) $row->getAttribute((string) $reference->typeColumn, '');
                        if ($type === '') {
                            continue;
                        }

                        if (!$reference->knows($type)) {
                            $unknown[$label][$type] = true;
                            continue;
                        }

                        $label .= " ({$type})";
                        $target = $reference->target($type);
                    }

                    if ($target === null || !($exists[$target] ??= $this->exists($destination, $target))) {
                        continue;
                    }

                    $pending[$target][$parent][] = [
                        'label' => $label,
                        'internal' => (string) $row->getAttribute($reference->internalIdColumn, ''),
                    ];
                }
            }

            foreach ($pending as $target => $parents) {
                $sequences = $this->sequences($destination, $target, \array_map(\strval(...), \array_keys($parents)));

                foreach ($parents as $parent => $naming) {
                    $sequence = $sequences[(string) $parent] ?? null;
                    if ($sequence === null) {
                        continue;
                    }

                    foreach ($naming as ['label' => $label, 'internal' => $internal]) {
                        if ($internal !== $sequence) {
                            $wrong[$label][$target] = ($wrong[$label][$target] ?? 0) + 1;
                        }
                    }
                }
            }

            $last = $page[\count($page) - 1] ?? null;
        } while (\count($page) === self::PAGE);

        foreach ($unknown as $label => $types) {
            foreach (\array_keys($types) as $type) {
                $issues[] = "{$label}: rows of type '{$type}' name no classified collection, so the sweep leaves their source sequences in place";
            }
        }

        foreach ($wrong as $label => $targets) {
            foreach ($targets as $target => $count) {
                $issues[] = "{$label}: {$count} row(s) point at the wrong {$target} row";
            }
        }

        return $issues;
    }

    /**
     * @param list<string> $columns
     * @return list<Document>
     */
    private function page(Database $database, string $collection, array $columns, ?Document $after): array
    {
        $queries = [
            Query::select($columns),
            Query::orderAsc(Document::SEQUENCE),
            Query::limit(self::PAGE),
        ];

        if ($after !== null) {
            $queries[] = Query::cursorAfter($after);
        }

        return \array_values($database->getAuthorization()->skip(
            static fn (): array => $database->find($collection, $queries),
        ));
    }

    /**
     * @param list<string> $uids
     * @return array<string, string> uid => sequence, for the uids $collection holds
     */
    private function sequences(Database $database, string $collection, array $uids): array
    {
        $sequences = [];

        foreach (\array_chunk($uids, \max(1, \min(self::PAGE, $database->getMaxQueryValues()))) as $chunk) {
            $rows = $database->getAuthorization()->skip(
                static fn (): array => $database->find($collection, [
                    Query::select([Document::ID, Document::SEQUENCE]),
                    Query::equal(Document::ID, $chunk),
                    Query::limit(\count($chunk)),
                ]),
            );

            foreach ($rows as $row) {
                $sequences[$row->getId()] = (string) $row->getSequence();
            }
        }

        return $sequences;
    }

    private function count(Database $database, string $collection): int
    {
        return $database->getAuthorization()->skip(
            static fn (): int => $database->count($collection),
        );
    }

    private function exists(Database $database, string $collection): bool
    {
        return $database->getAuthorization()->skip(
            static fn (): bool => $database->findCollection($collection) !== null,
        );
    }
}
