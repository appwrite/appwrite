<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class MockNumber extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_MOCK_NUMBER);
    }

    public function filter(Document $document): Document
    {
        if ($document->isSet('phone')) {
            $document->setAttribute('number', $document->getAttribute('phone'));
            $document->removeAttribute('phone');
        }

        return $document;
    }
}
