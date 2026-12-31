<?php

namespace Appwrite\Database;

use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Index;
use Utopia\Database\Query;

/**
 * Outbox of a project's writes, for work that moves its rows while it stays online.
 *
 * An entry is written in the transaction of the write it records, so neither is ever saved without the other. Entries
 * are read in ascending `$sequence`, and each is a pointer: the reader reads the row again by collection and document
 * ID. An entry never holds a value or key of the row.
 */
final class Changelog
{
    public const string COLLECTION = 'changelog';

    public const string OPERATION_CREATE = 'create';
    public const string OPERATION_UPDATE = 'update';
    public const string OPERATION_UPSERT = 'upsert';
    public const string OPERATION_DELETE = 'delete';

    /** Moves a project to another database */
    public const string TYPE_MIGRATION = 'migration';

    /** Moves a project to a new encryption key */
    public const string TYPE_ROTATION = 'rotation';

    /** Existing logs have this index under this name */
    public const string INDEX = 'collection_document';

    /**
     * The columns of {@see INDEX}, after the tenant on shared tables.
     */
    public const array KEYS = ['collectionId', 'documentId'];

    /**
     * Collections whose writes are never recorded: the log itself, the library's metadata and migration bookkeeping.
     *
     * @var array<string>
     */
    public const array EXCLUDED = [
        self::COLLECTION,
        Database::METADATA,
        'upgrades',
        'migrationProjects',
    ];

    /**
     * @return array<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'collectionId', required: true),
            Attribute::string(key: 'documentId', required: true),
            Attribute::string(key: 'operation', size: 16, required: true),
            Attribute::string(key: 'documentUpdatedAt', size: 64),
            Attribute::string(key: 'type', size: 16, default: self::TYPE_MIGRATION),
        ];
    }

    /**
     * @return array<Index>
     */
    public static function indexes(): array
    {
        return [
            Index::key(self::INDEX, self::KEYS),
            Index::key('type_sequence', ['type', '$sequence']),
            Index::key('type_collection_document', ['type', ...self::KEYS]),
        ];
    }

    public static function entry(
        string $collectionId,
        string $documentId,
        string $operation,
        ?string $documentUpdatedAt,
        string $type = self::TYPE_MIGRATION,
    ): Document {
        $entry = new Document([
            '$id' => Id::unique(),
            '$permissions' => [],
            'collectionId' => $collectionId,
            'documentId' => $documentId,
            'operation' => $operation,
            'documentUpdatedAt' => $documentUpdatedAt ?? '',
        ]);

        // The attribute's default fills the type of a migration: a log without the attribute would refuse the entry
        if ($type !== self::TYPE_MIGRATION) {
            $entry->setAttribute('type', $type);
        }

        return $entry;
    }

    /**
     * The entries of one type. Each reader reads, counts and deletes only its own.
     *
     * Only for a log that has the attribute and a type on every entry: an older log is backfilled first. Without the
     * attribute the query fails, and an entry without a type matches no filter.
     */
    public static function filter(string $type): Query
    {
        return Query::equal('type', [$type]);
    }
}
