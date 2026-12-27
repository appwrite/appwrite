<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformWindows extends PlatformBase
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PLATFORM_WINDOWS);
    }

    public function filter(Document $document): Document
    {
        // DB level: 'key'
        // API level: 'packageIdentifierName'
        $document->setAttribute('packageIdentifierName', $document->getAttribute('key', null));
        $document->removeAttribute('key');

        return $document;
    }
}
