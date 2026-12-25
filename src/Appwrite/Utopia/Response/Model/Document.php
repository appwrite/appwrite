<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Database\Documents\Aggregate;
use Appwrite\Utopia\Response;
use Utopia\Database\Document as DatabaseDocument;

class Document extends Any
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_DOCUMENT);
    }

    private const array STORED_ATTRIBUTES = [
        '$id',
        '$sequence',
        '$collectionId',
        '$databaseId',
        '$createdAt',
        '$updatedAt',
        '$permissions',
    ];

    private const array LOCATION_ATTRIBUTES = [
        '$databaseId',
        '$collectionId',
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

        foreach ($document->getAttributes() as $attribute) {
            if (\is_array($attribute)) {
                foreach ($attribute as $subAttribute) {
                    if ($subAttribute instanceof DatabaseDocument) {
                        $this->filter($subAttribute);
                    }
                }
            } elseif ($attribute instanceof DatabaseDocument) {
                $this->filter($attribute);
            }
        }

        return $document;
    }

    public function getSampleData(): array
    {
        return [
            'username' => 'john.doe',
            'email' => 'john.doe@example.com',
            'fullName' => 'John Doe',
            'age' => 30,
            'isAdmin' => false,
        ];
    }
}
