<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class Passkey extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PASSKEY);
    }

    public function filter(Document $document): Document
    {
        return $document
            ->setAttribute('name', $document->getAttribute('name') ?? '')
            ->setAttribute('accessedAt', $document->getAttribute('accessedAt') ?? '');
    }
}
