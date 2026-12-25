<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformLinux extends PlatformBase
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PLATFORM_LINUX);
    }

    public function filter(Document $document): Document
    {
        // DB level: 'key'
        // API level: 'packageName'
        $document->setAttribute('packageName', $document->getAttribute('key', null));
        $document->removeAttribute('key');

        return $document;
    }
}
