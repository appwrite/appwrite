<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class Notification extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_NOTIFICATION);
    }

    /**
     * Notifications stored before a notification could name its organization or subject have none.
     */
    public function filter(Document $document): Document
    {
        foreach (['teamId', 'subjectType', 'subjectId', 'status'] as $key) {
            $document->setAttribute($key, (string) $document->getAttribute($key, ''));
        }

        return $document;
    }
}
