<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document as DatabaseDocument;

class Presence extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PRESENCE);
    }

    public function filter(DatabaseDocument $document): DatabaseDocument
    {
        $document->removeAttribute('$collection');
        $document->removeAttribute('$tenant');
        $document->removeAttribute('hostname');
        $document->removeAttribute('permissionsHash');
        $document->removeAttribute('userInternalId');

        $metadata = $document->getAttribute('metadata');
        if (\is_array($metadata) && empty($metadata)) {
            $document->setAttribute('metadata', new \stdClass());
        }

        foreach ($document->getAttributes() as $attribute) {
            if (\is_array($attribute)) {
                foreach ($attribute as $subAttribute) {
                    if ($subAttribute instanceof DatabaseDocument) {
                        $this->filter($subAttribute);
                    }
                }
            } elseif ($attribute instanceof DatabaseDocument) {
                $this->filter($attribute);
            }
        }

        return $document;
    }
}
