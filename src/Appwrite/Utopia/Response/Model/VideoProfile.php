<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class VideoProfile extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VIDEO_PROFILE);
    }

    /**
     * Stored in kilobits per second, the unit encoders take; returned in bits
     * per second like the probed bitrates on a video.
     */
    public function filter(Document $document): Document
    {
        foreach (['videoBitRate', 'audioBitRate'] as $attribute) {
            $value = $document->getAttribute($attribute);
            if (\is_int($value)) {
                $document->setAttribute($attribute, $value * 1000);
            }
        }

        return $document;
    }
}
