<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class MockNumber extends Model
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
