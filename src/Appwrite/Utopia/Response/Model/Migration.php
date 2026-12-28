<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Migration extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_MIGRATION);
    }

    public function filter(Document $document): Document
    {
        foreach (['statusCounters', 'options'] as $attribute) {
            $value = $document->getAttribute($attribute);
            if (\is_array($value) && empty($value)) {
                $document->setAttribute($attribute, new \stdClass());
            }
        }

        $errors = $document->getAttribute('errors', []);
        if (empty($errors)) {
            return $document;
        }

        foreach ($errors as $index => $error) {
            $decoded = \json_decode($error, true);

            if (\is_array($decoded)) {
                if (isset($decoded['trace'])) {
                    unset($decoded['trace']);
                }
                $errors[$index] = \json_encode($decoded);
            }
        }

        $document->setAttribute('errors', $errors);

        return $document;
    }
}
