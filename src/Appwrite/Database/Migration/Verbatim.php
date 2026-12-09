<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * A destination that can write rows exactly as their source holds them. A column
 * added with a default leaves the rows that predate it null, and a create would
 * otherwise fill the default into every row it copies.
 */
class Verbatim extends Database
{
    private bool $verbatim = false;

    /**
     * @template T
     * @param callable(): T $callback
     * @return T
     */
    public function verbatim(callable $callback): mixed
    {
        $previous = $this->verbatim;
        $this->verbatim = true;

        try {
            return $callback();
        } finally {
            $this->verbatim = $previous;
        }
    }

    #[\Override]
    public function encode(Document $collection, Document $document, bool $applyDefaults = true): Document
    {
        return parent::encode($collection, $document, $applyDefaults && !$this->verbatim);
    }
}
