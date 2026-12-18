<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class Schedule extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_SCHEDULE);
    }

    public function filter(Document $document): Document
    {
        $data = $document->getAttribute('data');
        if (\is_array($data) && empty($data)) {
            $document->setAttribute('data', new \stdClass());
        }

        return $document;
    }
}
