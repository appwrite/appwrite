<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class ColumnIndex extends Model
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
