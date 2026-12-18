<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Network\Platform;
use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformAndroid extends PlatformBase
{
    public function __construct()
    {
        $this->conditions = [
            'type' => Platform::TYPE_ANDROID,
        ];

        parent::__construct();

        $this
            ->addRule('applicationId', [
                'type' => self::TYPE_STRING,
                'description' => 'Android application ID.',
                'default' => '',
                'example' => 'com.company.appname',
            ])
            ->addRule('fingerprints', [
                'type' => self::TYPE_STRING,
                'description' => 'SHA-256 fingerprints of the certificates the app is signed with. Passkeys created in the app are accepted when its signature matches one.',
                'required' => true,
                'default' => [],
                'example' => '14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5',
                'array' => true,
            ])
            ->addRule('integrity', [
                'type' => self::TYPE_STRING,
                'description' => 'Integrity provider that verifies requests from this app: play-integrity. Empty when none is set up.',
                'default' => '',
                'example' => 'play-integrity',
            ])
            ->addRule('cloudProjectNumber', [
                'type' => self::TYPE_STRING,
                'description' => 'Number of the Google Cloud project the app requests Play Integrity tokens with. Empty when Play Integrity is not set up.',
                'default' => '',
                'example' => '123456789012',
            ])
            ->addRule('deviceIntegrity', [
                'type' => self::TYPE_STRING,
                'description' => 'Device level a Play Integrity token must meet: none, basic, device or strong.',
                'default' => 'none',
                'example' => 'none',
            ])
            ->addRule('allowUnrecognizedVersion', [
                'type' => self::TYPE_BOOLEAN,
                'description' => 'Whether versions of the app Google Play does not recognize pass Play Integrity.',
                'default' => false,
                'example' => false,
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
        return 'Platform Android';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_PLATFORM_ANDROID;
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
        $document->setAttribute('cloudProjectNumber', $integrity['cloudProjectNumber'] ?? '');
        $document->setAttribute('deviceIntegrity', $integrity['deviceIntegrity'] ?? 'none');
        $document->setAttribute('allowUnrecognizedVersion', $integrity['allowUnrecognizedVersion'] ?? false);

        return $document;
    }
}
