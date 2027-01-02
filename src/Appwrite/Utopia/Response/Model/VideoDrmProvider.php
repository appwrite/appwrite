<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class VideoDrmProvider extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_VIDEO_DRM_PROVIDER);
    }

    /**
     * Credentials are stored apart from the options and never read into this
     * model, so there is nothing secret to strip here. An empty options map is
     * still an object, as the spec says.
     */
    public function filter(Document $document): Document
    {
        $options = $document->getAttribute('options');

        if (!\is_array($options) || empty($options)) {
            $document->setAttribute('options', new \stdClass());
        }

        return $document;
    }
}
