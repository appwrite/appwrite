<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Variable extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VARIABLE);
    }

    /**
     * Filter
     *
     * @param Document $document
     * @return Document
     */
    public function filter(Document $document): Document
    {
        $secret = $document->getAttribute('secret');
        if ($secret === true) {
            $document->setAttribute('value', null);
        }
        return $document;
    }
}
