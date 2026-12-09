<?php

namespace Appwrite\Database;

use Utopia\Audit\Adapter\Database as AuditDatabase;
use Utopia\Console\Console;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Index;

/**
 * Brings a shared-tables host up to the project schema: its database and the global
 * collections every tenant on it writes into. Run it on a tenant-null handle; it is
 * safe to run again, since whatever exists is left alone.
 */
final readonly class Bootstrap
{
    /**
     * @param array<string, array<string, mixed>> $projectCollections the `projects` collections from config
     */
    public function __construct(
        private array $projectCollections,
        private int $attempts = 15,
        private int $sleepSeconds = 2,
    ) {
    }

    /**
     * What the host lacks: a whole collection by its key, a table whose definition
     * outlived it as `{key} table`, or an attribute or index of an existing collection
     * as `{key}.{attribute}`.
     *
     * @return list<string>
     */
    public function missing(Database $database, bool $audit = true): array
    {
        $definitions = $this->definitions($database, $audit);

        if (!$database->collectionExists(Database::METADATA)) {
            return \array_keys($definitions);
        }

        $missing = [];
        foreach ($definitions as $key => $definition) {
            $existing = $database->findCollection($key);
            if ($existing === null) {
                $missing[] = $key;
                continue;
            }

            if (!$database->collectionExists($key)) {
                $missing[] = self::table($key);
            }

            foreach ([...self::absentAttributes($existing, $definition), ...self::absentIndexes($existing, $definition)] as $absent) {
                $missing[] = "{$key}.{$absent->key}";
            }
        }

        return $missing;
    }

    /**
     * Creates the database, retrying while the host comes up, then everything
     * {@see missing()} lists, attributes before the indexes over them.
     *
     * @return list<string> what was created, named as {@see missing()} names it
     */
    public function run(Database $database, bool $audit = true): array
    {
        $this->create($database);

        $created = [];
        foreach ($this->definitions($database, $audit) as $key => $definition) {
            $existing = $database->findCollection($key);
            if ($existing === null) {
                try {
                    $database->createCollection($definition);
                    $created[] = $key;
                } catch (Duplicate) {
                }
                continue;
            }

            if (!$database->collectionExists($key) && self::restore($database, $key, $existing)) {
                $created[] = self::table($key);
            }

            foreach (self::absentAttributes($existing, $definition) as $attribute) {
                try {
                    $database->createAttribute($key, $attribute);
                    $created[] = "{$key}.{$attribute->key}";
                } catch (Duplicate) {
                }
            }

            foreach (self::absentIndexes($existing, $definition) as $index) {
                try {
                    $database->createIndex($key, $index);
                    $created[] = "{$key}.{$index->key}";
                } catch (Duplicate) {
                }
            }
        }

        return $created;
    }

    /**
     * @return array<string, Collection>
     */
    private function definitions(Database $database, bool $audit): array
    {
        $definitions = [];
        foreach ($this->projectCollections as $key => $collection) {
            if (($collection['$collection'] ?? '') !== Database::METADATA) {
                continue;
            }

            $definitions[$key] = Collection::create(
                id: $key,
                attributes: $collection['attributes'],
                indexes: $collection['indexes'],
            );
        }

        if ($audit) {
            $schema = new AuditDatabase($database);
            $definitions[$schema->getCollectionName()] = Collection::create(
                id: $schema->getCollectionName(),
                attributes: $schema->getAttributes(),
                indexes: $schema->getIndexes(),
            );
        }

        return $definitions;
    }

    private function create(Database $database): void
    {
        for ($attempt = 1; ; $attempt++) {
            try {
                $database->create();
                return;
            } catch (\Throwable $error) {
                if ($attempt >= $this->attempts) {
                    throw new \RuntimeException('Failed to create project database: ' . $error->getMessage(), previous: $error);
                }

                Console::warning("  └── Project database create failed. Retrying ({$attempt})...");
                \sleep($this->sleepSeconds);
            }
        }
    }

    private static function table(string $collection): string
    {
        return "{$collection} table";
    }

    /**
     * @return bool false when the table was there after all
     */
    private static function restore(Database $database, string $collection, Collection $existing): bool
    {
        try {
            return $database->getAdapter()->createCollection($collection, $existing->attributes(), $existing->indexes());
        } catch (Duplicate) {
            return false;
        }
    }

    /**
     * @return list<Attribute>
     */
    private static function absentAttributes(Collection $existing, Collection $definition): array
    {
        $present = \array_map(static fn (Attribute $attribute): string => $attribute->key, $existing->attributes());

        return \array_values(\array_filter(
            $definition->attributes(),
            static fn (Attribute $attribute): bool => !\in_array($attribute->key, $present, true),
        ));
    }

    /**
     * @return list<Index>
     */
    private static function absentIndexes(Collection $existing, Collection $definition): array
    {
        $present = \array_map(static fn (Index $index): string => $index->key, $existing->indexes());

        return \array_values(\array_filter(
            $definition->indexes(),
            static fn (Index $index): bool => !\in_array($index->key, $present, true),
        ));
    }
}
