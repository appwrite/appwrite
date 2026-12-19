<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Compression\Compression;
use Utopia\Database\Document;

class File extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_FILE);
    }

    public function filter(Document $document): Document
    {
        $document->setAttribute('compression', $document->getAttribute('algorithm') ?: Compression::NONE);

        $encryption = !empty($document->getAttribute('openSSLCipher', ''));
        $document->setAttribute('encryption', $encryption);

        $folder = $document->getAttribute('folder') ?? '';
        $document->setAttribute('key', $folder . $document->getAttribute('name', ''));

        return $document;
    }
}
