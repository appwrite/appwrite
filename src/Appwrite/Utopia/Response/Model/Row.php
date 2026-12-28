<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Database\Documents\Aggregate;
use Appwrite\Utopia\Response;
use Utopia\Database\Document as DatabaseDocument;

class Row extends Any
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_ROW);
    }

    private const array STORED_ATTRIBUTES = [
        '$id',
        '$sequence',
        '$tableId',
        '$databaseId',
        '$createdAt',
        '$updatedAt',
        '$permissions',
    ];

    private const array LOCATION_ATTRIBUTES = [
        '$databaseId',
        '$tableId',
    ];

    public function filter(DatabaseDocument $document): DatabaseDocument
    {
        $document->removeAttribute('$collection');
        $document->removeAttribute('$tenant');

        if ($document->offsetExists('$id') && $document->getAttribute('$id') === '') {
            foreach (self::STORED_ATTRIBUTES as $attribute) {
                $document->removeAttribute($attribute);
            }
        } elseif ($document instanceof Aggregate) {
            foreach (self::LOCATION_ATTRIBUTES as $attribute) {
                $document->removeAttribute($attribute);
            }
        } elseif (!$document->isEmpty()) {
            $document->setAttribute('$sequence', (string)$document->getAttribute('$sequence', ''));
            $document->setAttribute('$createdAt', (string)$document->getAttribute('$createdAt', ''));
            $document->setAttribute('$updatedAt', (string)$document->getAttribute('$updatedAt', ''));
        }

        foreach ($document->getAttributes() as $column) {
            if (\is_array($column)) {
                foreach ($column as $subAttribute) {
                    if ($subAttribute instanceof DatabaseDocument) {
                        $this->filter($subAttribute);
                    }
                }
            } elseif ($column instanceof DatabaseDocument) {
                $this->filter($column);
            }
        }

        return $document;
    }
}
