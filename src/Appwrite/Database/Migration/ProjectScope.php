<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Index;
use Utopia\Database\Query;
use Utopia\Query\Schema\ColumnType;

/**
 * Scopes a project's collections on one pool for a move from its legacy dedicated
 * `_{sequence}` tables onto the shared tables, translating every sequence-derived name
 * and id through the uid of the row that owns the sequence.
 *
 * It only names and rewrites. The destination tables a pair names are created by
 * {@see Structure} before their rows are copied, and junction pairs are only named once
 * both of their sides exist on the destination.
 */
final class ProjectScope implements Scope
{
    /**
     * The half of a file token's `resourceInternalId` whose row is gone. Sequences start
     * at 1, so a bucket's or file's sequence never matches it.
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
     * Whether the destination keeps every source sequence: true where sequences are
     * UUIDv7, which no two rows of any tenant share.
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
     * @var array<string, true> source collections the `_metadata` read of {@see pairs()}
     * holds, so their definitions are not read again one at a time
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
     * @param array<string> $system the project's system collection ids
     * @param ?Resolver $parents the main pool scope's resolver, for a product pool scope
     * whose `database_{D}` names resolve through the main pool's `databases` rows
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
     * Every source collection of this pool the move carries, with its destination name,
     * in the order the source created them. A collection whose owning row the source no
     * longer holds is being deleted and is left out, as is a junction a side of which
     * has no destination collection yet.
     *
     * @param list<CollectionKind> $kinds only collections of these kinds; every kind when empty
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

    /**
     * Every non-system name embeds a destination sequence no other tenant's table
     * shares, so its rows keep their sequences: a table and a file token name rows by
     * them. A system table is shared by every tenant and numbers its rows itself,
     * unless its sequences are UUIDv7.
     */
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
     * Of $collections, all but the tables whose row in `database_{D}` the source no
     * longer holds: the API deletes a table's row before the databases worker drops its
     * definition, so such a table is being deleted. A table on a product pool has its
     * `database_{D}` on the main pool and is checked there by its definition alone. One
     * read per database.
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
     * The sequence of the parent row each of $collections of $kinds is named by.
     *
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
     * A table keeps its source sequence: it only has to be unique inside its database,
     * whose destination name is the tenant's own.
     *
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
     * A junction is named by the destination `_metadata` sequences of its two
     * collections, which exist only once {@see Structure} has created them.
     *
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
     * A schema row of an attribute or index the source table declares names one the
     * destination table must have too; one {@see Structure} could not create there is
     * left behind rather than listed for an attribute or index that does not exist. A
     * row of a table on another pool, or of one being created or deleted, is carried as
     * it is.
     *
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
     * @return array<string, true> lower-cased attribute or index keys of $definition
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
     * A ledger row is bound to the topic instance by sequence, not by its `topic` uid:
     * a topic deleted and recreated under the same id is a different instance. A row
     * whose instance is gone is left unbound, so it never replays against the topic
     * that reuses the id.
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
     * A file token names its file `{bucketSequence}:{fileSequence}` and grants access by
     * that alone, so a half whose row the source no longer holds becomes
     * {@see UNRESOLVED} rather than a sequence the destination can hand to another file.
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
     * A many-to-many side, and the far side of the other kinds, has no column: the link
     * lives on the related row or in the junction. Tables created before that rule still
     * have one, always empty, which a shared table never had. Any other value the
     * destination table has no attribute for, such as a relationship {@see Structure}
     * did not carry, is dropped and recorded.
     *
     * @throws Vanished when the table is being deleted
     */
    private function unlink(string $collection, Document $document): Document
    {
        foreach ($this->columnless($collection) as $key) {
            $this->drop($collection, $document, $key);
        }

        return $this->fit($collection, $this->translate($collection), $document);
    }

    /**
     * A system table is upgraded once for every tenant, so a dedicated project can still
     * carry a column its schema has since retired; a value in one is recorded, not
     * silently lost.
     */
    private function fit(string $collection, string $destination, Document $document): Document
    {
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
