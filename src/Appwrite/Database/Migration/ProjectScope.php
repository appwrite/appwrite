<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Attribute;
use Utopia\Database\Capability;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Index;
use Utopia\Database\Query;
use Utopia\Query\Schema\ColumnType;

final class ProjectScope implements Scope
{
    /**
     * Sequences start at 1, so no bucket or file ever holds it.
     */
    public const string UNRESOLVED = '0';

    private const string DATABASES = 'databases';
    private const string BUCKETS = 'buckets';
    private const string ATTRIBUTES = 'attributes';
    private const string INDEXES = 'indexes';
    private const string TOKENS = 'resourceTokens';
    private const string TRANSACTIONS = 'transactions';
    private const string TRANSACTION_LOGS = 'transactionLogs';
    private const string TOPICS = 'topics';
    private const string PUSH_LEDGER = 'pushLedger';

    private const string DATABASE_INTERNAL_ID = 'databaseInternalId';
    private const string TRANSACTION_INTERNAL_ID = 'transactionInternalId';
    private const string TOPIC_INTERNAL_ID = 'topicInternalId';
    private const string RESOURCE_INTERNAL_ID = 'resourceInternalId';
    private const string RESOURCE_TYPE = 'resourceType';

    private const string DATABASE_PREFIX = 'database_';
    private const string BUCKET_PREFIX = 'bucket_';
    private const string COLLECTION_INFIX = '_collection_';

    private const string SEQUENCE = '/^' . CollectionKind::SEQUENCE . '$/';
    private const string SCHEMA_ID = '/^(' . CollectionKind::SEQUENCE . ')_(' . CollectionKind::SEQUENCE . ')_(.+)$/';
    private const string FILE_RESOURCE = '/^(' . CollectionKind::SEQUENCE . '):(' . CollectionKind::SEQUENCE . ')$/';

    private const array INTEGERS = [
        ColumnType::TinyInteger,
        ColumnType::SmallInteger,
        ColumnType::Integer,
        ColumnType::BigInteger,
        ColumnType::SmallSerial,
        ColumnType::Serial,
        ColumnType::BigSerial,
    ];

    private const array STRUCTURAL = [
        CollectionKind::Database,
        CollectionKind::Collection,
        CollectionKind::Bucket,
        CollectionKind::Junction,
    ];

    private const int PAGE = 500;

    private readonly Resolver $resolver;

    /**
     * UUIDv7 sequences are unique across tenants, so every row keeps its own.
     */
    private readonly bool $preserves;

    /**
     * @var array<string, CollectionKind>
     */
    private array $kinds = [];

    /**
     * @var array<string, string> source collection => destination collection
     */
    private array $names = [];

    /**
     * @var array<string, string> source `_metadata` sequence => source collection id
     */
    private array $metadata = [];

    /**
     * @var array<string, true>
     */
    private array $defined = [];

    /**
     * @var array<string, ?Collection> source collection => its definition on this pool
     */
    private array $definitions = [];

    /**
     * @var array<string, array<string, true>> destination collection => attribute keys
     */
    private array $columns = [];

    /**
     * @var array<string, list<string>> source collection => relationship keys no engine stores a column for
     */
    private array $columnless = [];

    /**
     * @var array<string, array{rows: int, example: string}> "collection.attribute" => rows whose value was dropped
     */
    private array $dropped = [];

    /**
     * @var array<string, array<string, string>> source collection => uid => why the row was left behind
     */
    private array $skips = [];

    /**
     * @var array<string, string> source junction => why it has no destination name yet
     */
    private array $unnamed = [];

    /**
     * @param array<string> $system
     * @param ?Resolver $parents the main pool scope's resolver, for a product pool scope
     */
    public function __construct(
        private readonly Database $source,
        private readonly Verbatim $destination,
        private readonly array $system,
        ?Resolver $parents = null,
    ) {
        $this->preserves = !\in_array($destination->getIdAttributeType(), self::INTEGERS, true);
        $this->resolver = $parents ?? new Resolver($source, $destination, $this->translateDocument(...), $this->preserves);
    }

    public function resolver(): Resolver
    {
        return $this->resolver;
    }

    /**
     * @param list<CollectionKind> $kinds every kind when empty
     * @return list<array{source: string, destination: string}>
     */
    public function pairs(array $kinds = []): array
    {
        $metadata = $this->rows($this->source, Database::METADATA);
        $ids = [];

        foreach ($metadata as $row) {
            $this->metadata[(string) $row->getSequence()] = $row->getId();
            $ids[] = $row->getId();
        }

        $collections = \array_values(\array_filter(
            $ids,
            fn (string $collection): bool => $this->matches($collection)
                && ($kinds === [] || \in_array($this->kind($collection), $kinds, true)),
        ));
        $collections = $this->owned($collections, $ids);

        $this->resolver->preload(self::DATABASES, $this->named($collections, [CollectionKind::Database, CollectionKind::Collection]));
        $this->resolver->preload(self::BUCKETS, $this->named($collections, [CollectionKind::Bucket]));
        $this->defined = \array_fill_keys($collections, true);

        $pairs = [];

        try {
            foreach ($collections as $collection) {
                try {
                    $pairs[] = ['source' => $collection, 'destination' => $this->translate($collection)];
                } catch (Vanished) {
                    continue;
                }
            }
        } finally {
            $this->defined = [];
        }

        return $pairs;
    }

    public function translate(string $collection): string
    {
        if (isset($this->names[$collection])) {
            return $this->names[$collection];
        }

        $name = $this->derive($collection);
        unset($this->unnamed[$collection]);

        return $this->names[$collection] = $name;
    }

    public function translateId(string $collection, string $documentId): string
    {
        if (!$this->isSchema($collection) || \preg_match(self::SCHEMA_ID, $documentId, $match) !== 1) {
            return $documentId;
        }

        [, $database, $table, $key] = $match;
        $destination = $this->resolver->destination(self::DATABASES, $database);

        $this->carried($collection, $documentId, $database, $destination, $table, $key);

        return $destination . '_' . $table . '_' . $key;
    }

    public function translateDocument(string $collection, Document $document): Document
    {
        $translated = clone $document;

        return match ($this->kind($collection)) {
            CollectionKind::System => $this->fit($collection, $collection, $this->translateSystem($collection, $translated)),
            CollectionKind::Database => $this->translateSequence($translated, self::DATABASE_INTERNAL_ID, self::DATABASES),
            CollectionKind::Collection => $this->unlink($collection, $translated),
            CollectionKind::Bucket,
            CollectionKind::Junction,
            CollectionKind::Legacy,
            CollectionKind::Retired => $translated,
        };
    }

    public function preservesSequence(string $collection): bool
    {
        return $this->preserves || \in_array($this->kind($collection), self::STRUCTURAL, true);
    }

    public function skipped(string $collection, string $documentId, string $reason): void
    {
        $this->skips[$collection][$documentId] ??= $reason;
    }

    public function skips(): array
    {
        return \array_map(
            static fn (array $rows): array => \array_map(\strval(...), \array_keys($rows)),
            $this->skips,
        );
    }

    public function discrepancies(): array
    {
        $discrepancies = [];

        foreach ($this->skips as $collection => $rows) {
            foreach ($rows as $documentId => $reason) {
                $discrepancies[] = "{$collection}/{$documentId} was not carried: {$reason}";
            }
        }

        foreach ($this->dropped as $column => ['rows' => $rows, 'example' => $example]) {
            $discrepancies[] = "{$column}: a value was dropped from {$rows} translated row(s), e.g. {$example}, because the destination schema has no such attribute";
        }

        foreach ($this->unnamed as $junction => $reason) {
            $discrepancies[] = "{$junction} was not carried: {$reason}";
        }

        return $discrepancies;
    }

    private function matches(string $collection): bool
    {
        return !\in_array($this->kind($collection), [CollectionKind::Legacy, CollectionKind::Retired], true);
    }

    private function kind(string $collection): CollectionKind
    {
        return $this->kinds[$collection] ??= CollectionKind::of($collection, $this->system);
    }

    /**
     * The API deletes a table's row before the databases worker drops its definition, so a
     * table whose row is gone is being deleted.
     *
     * @param list<string> $collections
     * @param list<string> $ids every collection of this pool
     * @return list<string>
     */
    private function owned(array $collections, array $ids): array
    {
        $local = \array_fill_keys($ids, true);
        $tables = [];

        foreach ($collections as $collection) {
            if ($this->kind($collection) !== CollectionKind::Collection) {
                continue;
            }

            [$database, $table] = CollectionKind::sequences($collection);

            if (isset($local[self::DATABASE_PREFIX . $database])) {
                $tables[$database][] = $table;
            }
        }

        $held = [];
        foreach ($tables as $database => $sequences) {
            $held[$database] = \array_fill_keys(
                $this->resolver->existing($this->source, self::DATABASE_PREFIX . $database, $sequences),
                true,
            );
        }

        return \array_values(\array_filter($collections, function (string $collection) use ($held): bool {
            if ($this->kind($collection) !== CollectionKind::Collection) {
                return true;
            }

            [$database, $table] = CollectionKind::sequences($collection);

            return !isset($held[$database]) || isset($held[$database][$table]);
        }));
    }

    /**
     * @param list<string> $collections
     * @param list<CollectionKind> $kinds
     * @return list<string>
     */
    private function named(array $collections, array $kinds): array
    {
        $sequences = [];

        foreach ($collections as $collection) {
            if (\in_array($this->kind($collection), $kinds, true)) {
                $sequences[] = CollectionKind::sequences($collection)[0];
            }
        }

        return $sequences;
    }

    private function derive(string $collection): string
    {
        $sequences = CollectionKind::sequences($collection);

        return match ($this->kind($collection)) {
            CollectionKind::System => $collection,
            CollectionKind::Database => self::DATABASE_PREFIX . $this->resolver->destination(self::DATABASES, $sequences[0]),
            CollectionKind::Collection => $this->table($collection, $sequences[0], $sequences[1]),
            CollectionKind::Bucket => self::BUCKET_PREFIX . $this->resolver->destination(self::BUCKETS, $sequences[0]),
            CollectionKind::Junction => '_' . $this->side($collection, $sequences[0]) . '_' . $this->side($collection, $sequences[1]),
            CollectionKind::Legacy,
            CollectionKind::Retired => throw new \LogicException("Collection \"{$collection}\" embeds no sequence and cannot be translated"),
        };
    }

    /**
     * @throws Vanished
     */
    private function table(string $collection, string $database, string $table): string
    {
        if (!isset($this->defined[$collection]) && !$this->held($collection, $database, $table)) {
            throw new Vanished("source collection {$collection} no longer exists");
        }

        return self::DATABASE_PREFIX . $this->resolver->destination(self::DATABASES, $database) . self::COLLECTION_INFIX . $table;
    }

    private function held(string $collection, string $database, string $table): bool
    {
        if ($this->sourceCollection($collection) === null) {
            return false;
        }

        $parent = self::DATABASE_PREFIX . $database;

        return $this->sourceCollection($parent) === null
            || $this->resolver->exists($this->source, $parent, $table);
    }

    /**
     * @throws Vanished
     */
    private function side(string $junction, string $sequence): string
    {
        $collection = $this->metadataId($sequence);
        $translated = $this->translate($collection);
        $definition = $this->destinationCollection($translated);

        if ($definition === null) {
            $reason = "its side {$collection} has no destination collection {$translated}";
            $this->unnamed[$junction] = $reason;

            throw new Vanished("junction {$junction} cannot be named: {$reason}");
        }

        return (string) $definition->getSequence();
    }

    /**
     * @throws Vanished when no source collection holds the `_metadata` sequence
     */
    private function metadataId(string $sequence): string
    {
        if (isset($this->metadata[$sequence])) {
            return $this->metadata[$sequence];
        }

        $rows = $this->source->getAuthorization()->skip(
            fn (): array => $this->source->find(Database::METADATA, [
                Query::equal(Document::SEQUENCE, [$sequence]),
                Query::limit(1),
            ]),
        );

        if ($rows === []) {
            throw new Vanished("source collection {$sequence} no longer exists");
        }

        return $this->metadata[$sequence] = $rows[0]->getId();
    }

    private function isSchema(string $collection): bool
    {
        return $collection === self::ATTRIBUTES || $collection === self::INDEXES;
    }

    /**
     * @throws Vanished
     */
    private function carried(string $collection, string $documentId, string $database, string $destination, string $table, string $key): void
    {
        $source = $this->sourceCollection(self::DATABASE_PREFIX . $database . self::COLLECTION_INFIX . $table);
        $key = \strtolower($key);

        if ($source === null || !isset($this->keys($source, $collection)[$key])) {
            return;
        }

        $name = self::DATABASE_PREFIX . $destination . self::COLLECTION_INFIX . $table;
        $definition = $this->destinationCollection($name);

        if ($definition !== null && isset($this->keys($definition, $collection)[$key])) {
            return;
        }

        $reason = "the destination collection {$name} has no " . ($collection === self::INDEXES ? 'index' : 'attribute') . " {$key}";
        $this->skipped($collection, $documentId, $reason);

        throw new Vanished("{$collection}/{$documentId} is not carried: {$reason}");
    }

    /**
     * @return array<string, true>
     */
    private function keys(Collection $definition, string $collection): array
    {
        $keys = $collection === self::INDEXES
            ? \array_map(static fn (Index $index): string => $index->key, $definition->indexes())
            : \array_map(static fn (Attribute $attribute): string => $attribute->key, $definition->attributes());

        return \array_fill_keys(\array_map(\strtolower(...), $keys), true);
    }

    private function translateSystem(string $collection, Document $document): Document
    {
        switch ($collection) {
            case self::ATTRIBUTES:
            case self::INDEXES:
                $document->setAttribute(Document::ID, $this->translateId($collection, $document->getId()));
                $this->translateSequence($document, self::DATABASE_INTERNAL_ID, self::DATABASES);
                break;
            case self::TRANSACTION_LOGS:
                $this->translateSequence($document, self::DATABASE_INTERNAL_ID, self::DATABASES);
                $this->translateSequence($document, self::TRANSACTION_INTERNAL_ID, self::TRANSACTIONS);
                break;
            case self::TOKENS:
                $this->translateFileResource($document);
                break;
            case self::PUSH_LEDGER:
                $this->translateTopicSequence($document);
                break;
        }

        return $document;
    }

    /**
     * @throws Vanished when the row $attribute names is gone from the source
     */
    private function translateSequence(Document $document, string $attribute, string $parent): Document
    {
        $sequence = (string) $document->getAttribute($attribute, '');

        if (\preg_match(self::SEQUENCE, $sequence) === 1) {
            $document->setAttribute($attribute, $this->resolver->destination($parent, $sequence));
        }

        return $document;
    }

    /**
     * A topic recreated under the same uid is a different instance, so a row of a gone
     * instance must stay unbound rather than replay against the new one.
     */
    private function translateTopicSequence(Document $document): void
    {
        try {
            $this->translateSequence($document, self::TOPIC_INTERNAL_ID, self::TOPICS);
        } catch (Vanished) {
            $document->setAttribute(self::TOPIC_INTERNAL_ID, null);
        }
    }

    /**
     * A file token grants access by `{bucketSequence}:{fileSequence}` alone, so a half whose
     * row is gone must never become a sequence the destination can hand to another file.
     */
    private function translateFileResource(Document $document): void
    {
        if ($document->getAttribute(self::RESOURCE_TYPE) !== TOKENS_RESOURCE_TYPE_FILES) {
            return;
        }

        if (\preg_match(self::FILE_RESOURCE, (string) $document->getAttribute(self::RESOURCE_INTERNAL_ID, ''), $match) !== 1) {
            return;
        }

        [, $bucket, $file] = $match;

        try {
            $destination = $this->resolver->destination(self::BUCKETS, $bucket);
        } catch (Vanished) {
            $document->setAttribute(self::RESOURCE_INTERNAL_ID, self::UNRESOLVED . ':' . self::UNRESOLVED);

            return;
        }

        if (!$this->resolver->exists($this->source, self::BUCKET_PREFIX . $bucket, $file)) {
            $file = self::UNRESOLVED;
        }

        $document->setAttribute(self::RESOURCE_INTERNAL_ID, $destination . ':' . $file);
    }

    /**
     * @throws Vanished when the table is being deleted
     */
    private function unlink(string $collection, Document $document): Document
    {
        $destination = $this->translate($collection);

        if ($this->schemaless()) {
            return $document;
        }

        foreach ($this->columnless($collection) as $key) {
            $this->drop($collection, $document, $key);
        }

        return $this->fit($collection, $destination, $document);
    }

    private function fit(string $collection, string $destination, Document $document): Document
    {
        if ($this->schemaless()) {
            return $document;
        }

        $columns = $this->columns($destination);

        if ($columns === []) {
            return $document;
        }

        foreach (\array_keys($document->getAttributes()) as $key) {
            if (!isset($columns[$key])) {
                $this->drop($collection, $document, (string) $key);
            }
        }

        return $document;
    }

    private function schemaless(): bool
    {
        return !$this->destination->getAdapter()->supports(Capability::DefinedAttributes);
    }

    private function drop(string $collection, Document $document, string $key): void
    {
        if (!$document->offsetExists($key)) {
            return;
        }

        if (!\in_array($document->getAttribute($key), [null, '', []], true)) {
            $column = "{$collection}.{$key}";
            $this->dropped[$column] ??= ['rows' => 0, 'example' => $document->getId()];
            $this->dropped[$column]['rows']++;
        }

        $document->removeAttribute($key);
    }

    /**
     * @return list<string>
     */
    private function columnless(string $collection): array
    {
        if (isset($this->columnless[$collection])) {
            return $this->columnless[$collection];
        }

        $keys = [];

        foreach ($this->sourceCollection($collection)?->attributes() ?? [] as $attribute) {
            if ($attribute->relationship !== null && $attribute->side !== null && !$attribute->relationship->hasColumn($attribute->side)) {
                $keys[] = $attribute->key;
            }
        }

        return $this->columnless[$collection] = $keys;
    }

    /**
     * @return array<string, true>
     */
    private function columns(string $collection): array
    {
        if (isset($this->columns[$collection])) {
            return $this->columns[$collection];
        }

        $definition = $this->destinationCollection($collection);

        if ($definition === null) {
            return [];
        }

        return $this->columns[$collection] = \array_fill_keys(
            \array_map(static fn (Attribute $attribute): string => $attribute->key, $definition->attributes()),
            true,
        );
    }

    private function sourceCollection(string $collection): ?Collection
    {
        if (\array_key_exists($collection, $this->definitions)) {
            return $this->definitions[$collection];
        }

        return $this->definitions[$collection] = $this->source->getAuthorization()->skip(
            fn (): ?Collection => $this->source->findCollection($collection),
        );
    }

    private function destinationCollection(string $collection): ?Collection
    {
        return $this->destination->getAuthorization()->skip(
            fn (): ?Collection => $this->destination->findCollection($collection),
        );
    }

    /**
     * @return list<Document>
     */
    private function rows(Database $database, string $collection): array
    {
        $rows = [];
        $last = null;

        do {
            $queries = [Query::orderAsc(Document::SEQUENCE), Query::limit(self::PAGE)];

            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $found = $database->getAuthorization()->skip(
                fn (): array => $database->find($collection, $queries),
            );

            \array_push($rows, ...\array_values($found));
            $last = $found === [] ? null : $found[\array_key_last($found)];
        } while (\count($found) === self::PAGE);

        return $rows;
    }
}
