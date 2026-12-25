<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformApple extends PlatformBase
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_PLATFORM_APPLE);
    }

    public function filter(Document $document): Document
    {
        // DB level: 'key'
        // API level: 'bundleIdentifier'
        $document->setAttribute('bundleIdentifier', $document->getAttribute('key', null));
        $document->removeAttribute('key');

        return $document;
    }
}
