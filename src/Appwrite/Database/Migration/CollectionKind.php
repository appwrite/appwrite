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
     * Collections nothing reads from a project database any more, so the move neither
     * copies them nor counts their rows as data it would leave behind.
     */
    private const array RETIRED = [
        'abuse',
        'builds',
        'executions',
        'stats',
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
        if (\str_starts_with($id, 'database_')) {
            $database = \substr($id, \strlen('database_'));
            $parts = \explode('_collection_', $database);

            return \count($parts) === 2
                ? self::sequenced(self::Collection, $parts, 2)
                : self::sequenced(self::Database, [$database], 1);
        }

        if (\str_starts_with($id, 'bucket_')) {
            return self::sequenced(self::Bucket, [\substr($id, \strlen('bucket_'))], 1);
        }

        if (\str_starts_with($id, '_')) {
            return self::sequenced(self::Junction, \explode('_', \substr($id, 1)), 2);
        }

        return null;
    }

    /**
     * @param list<string> $parts
     * @return array{0: self, 1: list<string>}|null
     */
    private static function sequenced(self $kind, array $parts, int $count): ?array
    {
        if (\count($parts) !== $count) {
            return null;
        }

        foreach ($parts as $part) {
            if (!Sequence::isValid($part)) {
                return null;
            }
        }

        return [$kind, $parts];
    }
}
