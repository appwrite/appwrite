<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Stage extends Model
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
