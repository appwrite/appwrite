<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class VideoRendition extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VIDEO_RENDITION);
    }

    /**
     * Bitrates are stored in kilobits per second, the unit encoders take, and
     * returned in bits per second like the probed bitrates on a video. Progress
     * and target duration are stored as strings and returned as numbers.
     */
    public function filter(Document $document): Document
    {
        foreach (['videoBitRate', 'audioBitRate'] as $attribute) {
            $value = $document->getAttribute($attribute);
            if (\is_int($value)) {
                $document->setAttribute($attribute, $value * 1000);
            }
        }

        $progress = $document->getAttribute('progress');
        $document->setAttribute('progress', \is_numeric($progress) ? (int) $progress : 0);

        $targetDuration = $document->getAttribute('targetDuration');
        $document->setAttribute('targetDuration', \is_numeric($targetDuration) ? (float) $targetDuration : 0.0);

        return $document;
    }
}
