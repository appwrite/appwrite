<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class Webhook extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_WEBHOOK);
    }

    public function filter(Document $document): Document
    {
        $document->setAttribute('tls', $document->getAttribute('security'));
        $document->removeAttribute('security');

        $document->setAttribute('authUsername', $document->getAttribute('httpUser'));
        $document->removeAttribute('httpUser');

        // Write-only: a webhooks.read key must not recover the endpoint credential.
        $document->setAttribute('authPassword', '');
        $document->removeAttribute('httpPass');

        $document->setAttribute('secret', $document->getAttribute('signatureKey'));
        $document->removeAttribute('signatureKey');

        return $document;
    }
}
