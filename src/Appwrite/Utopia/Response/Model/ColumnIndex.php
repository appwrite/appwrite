<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class ColumnIndex extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_COLUMN_INDEX);
    }

    public function filter(Document $document): Document
    {
        $columns = $document->getAttribute('attributes', []);
        $document
            ->removeAttribute('attributes')
            ->setAttribute('columns', $columns);

        return $document;

    }
}
