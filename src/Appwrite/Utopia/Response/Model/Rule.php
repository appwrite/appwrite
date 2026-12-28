<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Rule extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PROXY_RULE);
    }

    /**
     * Rules without a deployment store an empty resource type, which is not a valid enum value.
     */
    public function filter(Document $document): Document
    {
        if ($document->getAttribute('deploymentResourceType') === '') {
            $document->setAttribute('deploymentResourceType', null);
        }

        return $document;
    }
}
