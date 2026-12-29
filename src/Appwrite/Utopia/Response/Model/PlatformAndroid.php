<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformAndroid extends PlatformBase
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PLATFORM_ANDROID);
    }

    public function filter(Document $document): Document
    {
        // DB level: 'key'
        // API level: 'applicationId'
        $document->setAttribute('applicationId', $document->getAttribute('key', null));
        $document->removeAttribute('key');

        // Settings are shown; the service account stays on the server
        $integrity = $document->getAttribute('integrity') ?? [];
        $document->setAttribute('integrity', $integrity['provider'] ?? '');
        $document->setAttribute('googleProjectNumber', $integrity['googleProjectNumber'] ?? '');
        $document->setAttribute('deviceIntegrity', $integrity['deviceIntegrity'] ?? 'none');
        $document->setAttribute('allowUnrecognizedVersion', $integrity['allowUnrecognizedVersion'] ?? false);

        return $document;
    }
}
