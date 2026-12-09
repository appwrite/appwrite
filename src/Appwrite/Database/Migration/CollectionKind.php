<?php

namespace Appwrite\Database\Migration;

/**
 * What a project collection id names, read from its shape.
 */
enum CollectionKind: string
{
    case System = 'system';
    case Database = 'database';
    case Collection = 'collection';
    case Bucket = 'bucket';
    case Junction = 'junction';
    case Legacy = 'legacy';
    case Retired = 'retired';

    /**
     * A row sequence as a collection id embeds it: an integer on SQL, a UUIDv7 on MongoDB.
     */
    public const string SEQUENCE = '(?:[1-9]\d*|[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})';

    /**
     * Collections nothing reads from a project database any more, so the move neither
     * copies them nor counts their rows as data it would leave behind.
     */
    private const array RETIRED = [
        'abuse',
        'builds',
        'executions',
        'stats',
    ];

    private const array PATTERNS = [
        self::Collection->value => '/^database_(' . self::SEQUENCE . ')_collection_(' . self::SEQUENCE . ')$/',
        self::Database->value => '/^database_(' . self::SEQUENCE . ')$/',
        self::Bucket->value => '/^bucket_(' . self::SEQUENCE . ')$/',
        self::Junction->value => '/^_(' . self::SEQUENCE . ')_(' . self::SEQUENCE . ')$/',
    ];

    /**
     * @param array<string> $system the project's system collection ids
     */
    public static function of(string $id, array $system): self
    {
        return match (true) {
            \in_array($id, self::RETIRED, true) => self::Retired,
            \in_array($id, $system, true) => self::System,
            default => self::shape($id)[0] ?? self::Legacy,
        };
    }

    /**
     * The sequences a collection id embeds, in order: `[D]` for `database_D`, `[D, C]`
     * for `database_D_collection_C`, `[B]` for `bucket_B`, `[A, B]` for `_A_B`, none
     * for any other id.
     *
     * @return list<string>
     */
    public static function sequences(string $id): array
    {
        return self::shape($id)[1] ?? [];
    }

    /**
     * @return array{0: self, 1: list<string>}|null
     */
    private static function shape(string $id): ?array
    {
        foreach (self::PATTERNS as $kind => $pattern) {
            if (\preg_match($pattern, $id, $matches) === 1) {
                return [self::from($kind), \array_slice($matches, 1)];
            }
        }

        return null;
    }
}
