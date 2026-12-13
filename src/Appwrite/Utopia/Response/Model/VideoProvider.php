<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;
use Utopia\Database\Document;

class VideoProvider extends Model
{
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

    public function __construct()
    {
        $this
            ->addRule('$id', [
                'type' => self::TYPE_STRING,
                'description' => 'Video provider ID.',
                'default' => '',
                'example' => '5e5ea5c16897e',
            ])
            ->addRule('$createdAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Video provider creation time in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('$updatedAt', [
                'type' => self::TYPE_DATETIME,
                'description' => 'Video provider update date in ISO 8601 format.',
                'default' => '',
                'example' => self::TYPE_DATETIME_EXAMPLE,
            ])
            ->addRule('name', [
                'type' => self::TYPE_STRING,
                'description' => 'Video provider name.',
                'default' => '',
                'example' => 'Widevine',
            ])
            ->addRule('provider', [
                'type' => self::TYPE_STRING,
                'description' => 'DRM provider type: `widevine`, `playready` or `fairplay`.',
                'default' => '',
                'example' => 'widevine',
            ])
            ->addRule('enabled', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether the provider licenses protected videos.',
                'default' => false,
                'example' => true,
            ])
            ->addRule('options', [
                'type' => self::TYPE_JSON,
                'description' => 'Provider settings that are safe to read back, such as the Widevine signer or the PlayReady endpoint. Credentials are write-only and never returned.',
                'default' => new \stdClass(),
                'example' => ['signer' => 'widevine_test', 'endpoint' => 'https://license.uat.widevine.com'],
                'required' => false,
            ])
        ;
    }

    /**
     * Get Name
     *
     * @return string
     */
    public function getName(): string
    {
        return 'Video provider';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_VIDEO_PROVIDER;
    }
}
