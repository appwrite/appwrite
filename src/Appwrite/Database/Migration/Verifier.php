<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;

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
     * @param array<string> $system
     */
    public function __construct(
        private array $system,
        private int $page = self::PAGE,
    ) {
        if ($page < 1) {
            throw new \InvalidArgumentException('A page must hold at least one row');
        }
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @return list<string>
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
        $collisions = [];
        $last = null;

        do {
            $page = $this->page($source, $sourceCollection, [Document::ID, Document::SEQUENCE], $last);
            $sourceCount += \count($page);
            $translated = [];

            foreach ($page as $row) {
                $documentId = $row->getId();

                try {
                    $destinationId = $scope->translateId($sourceCollection, $documentId);
                } catch (Vanished) {
                    if (!isset($excused[$documentId])) {
                        $missing[] = $documentId;
                    }
                    continue;
                }

                $holder = $translated[$destinationId] ?? null;

                if ($holder !== null && !isset($excused[$holder])) {
                    if (!isset($excused[$documentId])) {
                        $collisions[] = $documentId;
                    }
                    continue;
                }

                $translated[$destinationId] = $documentId;
            }

            $present = $this->sequences($destination, $destinationCollection, \array_map(\strval(...), \array_keys($translated)));
            $carried += \count($present);

            foreach ($translated as $destinationId => $documentId) {
                if (!isset($present[(string) $destinationId]) && !isset($excused[$documentId])) {
                    $missing[] = $documentId;
                }
            }

            $last = $page[\count($page) - 1] ?? null;
        } while (\count($page) === $this->page);

        $issues = [];

        if ($missing !== []) {
            $issues[] = "{$destinationCollection}: " . \count($missing) . ' source row(s) missing from the destination (' . $this->sample($missing) . ')';
        }

        if ($collisions !== []) {
            $issues[] = "{$destinationCollection}: " . \count($collisions) . ' source row(s) translate to a destination uid another source row already takes (' . $this->sample($collisions) . ')';
        }

        if ($destinationCount !== $carried) {
            $issues[] = "{$destinationCollection}: count mismatch (source {$sourceCount}, carried {$carried}, destination {$destinationCount})";
        }

        return $issues;
    }

    /**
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

            /** @var array<string, array<string, list<array{label: string, internal: string}>>> $pending */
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
        } while (\count($page) === $this->page);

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
            Query::limit($this->page),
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
     * @return array<string, string>
     */
    private function sequences(Database $database, string $collection, array $uids): array
    {
        $sequences = [];

        foreach (\array_chunk($uids, \max(1, \min($this->page, $database->getMaxQueryValues()))) as $chunk) {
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

    /**
     * @param list<string> $documentIds
     */
    private function sample(array $documentIds): string
    {
        return \implode(', ', \array_slice($documentIds, 0, self::SAMPLE));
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
