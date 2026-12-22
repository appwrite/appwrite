<?php

namespace Appwrite\Encryption;

use Utopia\Database\Database;
use Utopia\Database\Filter\Codec;
use Utopia\Database\Filter\Registry;

/**
 * Passes encrypted values through as they are stored, for an update that sets none of them: the database encodes
 * the whole row, and a value of a deleted project can be neither decrypted nor encrypted again.
 */
final class Sealed implements Codec
{
    /**
     * The same database, with every encrypted value left sealed. Never write a plain value through it.
     */
    public static function database(Database $database): Database
    {
        return (clone $database)->setFilters((new Registry())->register(new self()));
    }

    #[\Override]
    public function name(): string
    {
        return 'encrypt';
    }

    #[\Override]
    public function encode(mixed $value): mixed
    {
        return $value;
    }

    #[\Override]
    public function decode(mixed $value): mixed
    {
        return $value;
    }
}
