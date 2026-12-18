<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class Stage extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_STAGE);
    }

    public function filter(Document $document): Document
    {
        return $document;
    }
}
