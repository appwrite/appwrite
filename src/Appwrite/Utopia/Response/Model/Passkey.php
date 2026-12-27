<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Passkey extends Model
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
