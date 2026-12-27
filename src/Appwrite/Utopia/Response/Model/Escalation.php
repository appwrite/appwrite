<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Escalation extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_ESCALATION);
    }

    /**
     * Steps are stored as JSON; each is presented as a document for its own model.
     */
    /**
     * Shows the ID the escalation was created with, not the organization-scoped one it is stored under.
     */
    public function filter(Document $document): Document
    {
        $escalationId = (string) $document->getAttribute('escalationId', '');
        if ($escalationId !== '') {
            $document->setAttribute('$id', $escalationId);
        }

        $document->setAttribute('steps', \array_map(
            fn (array|Document $step) => $step instanceof Document ? $step : new Document($step),
            $document->getAttribute('steps', []),
        ));

        return $document;
    }
}
