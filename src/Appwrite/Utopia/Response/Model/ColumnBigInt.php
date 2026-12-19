<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Database\Attribute as AttributeDefinition;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;
use Utopia\Query\Schema\ColumnType;

class ColumnBigInt extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_COLUMN_BIGINT);
    }

    public function matches(Document $document): bool
    {
        return $this->isBigInteger($document->getAttribute('type'));
    }

    public function filter(Document $document): Document
    {
        $type = $document->getAttribute('type');

        if ($this->isBigInteger($type)) {
            $document->setAttribute('type', AttributeDefinition::storedType($type));
        }

        return $document;
    }

    private function isBigInteger(mixed $type): bool
    {
        return ($type instanceof ColumnType || \is_string($type)) && AttributeDefinition::sameType($type, ColumnType::BigInteger);
    }
}
