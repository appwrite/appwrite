<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Fakes;

use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Runs the registered `encrypt` filter for attributes that declare `sealed`: the library refuses to group by an
 * attribute that declares `encrypt` itself.
 */
final class SealedDatabase extends Database
{
    #[\Override]
    protected function encodeAttribute(string $name, mixed $value, Document $document, string $attribute = '', string $collection = ''): mixed
    {
        return parent::encodeAttribute($name === 'sealed' ? 'encrypt' : $name, $value, $document, $attribute, $collection);
    }

    #[\Override]
    protected function decodeAttribute(string $filter, mixed $value, Document $document, string $attribute, string $collection = ''): mixed
    {
        return parent::decodeAttribute($filter === 'sealed' ? 'encrypt' : $filter, $value, $document, $attribute, $collection);
    }
}
