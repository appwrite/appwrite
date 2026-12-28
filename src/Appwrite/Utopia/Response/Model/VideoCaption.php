<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class VideoCaption extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VIDEO_CAPTION);
    }

    /**
     * `embedded` is derived, not stored: extracted tracks are the rows with no
     * backing storage file. The language is stored as `code`, and target
     * duration as a string.
     */
    public function filter(Document $document): Document
    {
        $targetDuration = $document->getAttribute('targetDuration');

        return $document
            ->setAttribute('embedded', empty($document->getAttribute('fileId', '')))
            ->setAttribute('language', $document->getAttribute('code', ''))
            ->setAttribute('targetDuration', \is_numeric($targetDuration) ? (float) $targetDuration : 0.0);
    }
}
