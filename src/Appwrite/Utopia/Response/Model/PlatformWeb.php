<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\Utopia\Response;
use Utopia\Database\Document;

class PlatformWeb extends PlatformBase
{
    public function __construct()
    {
        $this->conditions = [
            'type' => [
                Platform::TYPE_WEB,
                // Backwards compatibility
                'flutter-web',
                'unity',
                'flutter-macos',
                'flutter-ios',
                'react-native-ios',
                'apple-ios',
                'apple-macos',
                'apple-watchos',
                'apple-tvos',
                'flutter-android',
                'react-native-android',
                'flutter-windows',
                'flutter-linux',
            ],
        ];

        parent::__construct();

        $this
            ->addRule('hostname', [
                'type' => self::TYPE_STRING,
                'description' => 'Web app hostname. Empty string for other platforms.',
                'default' => '',
                'example' => 'app.example.com',
            ])
            ->addRule('integrity', [
                'type' => self::TYPE_STRING,
                'description' => 'Provider that verifies requests from this web app: proof-of-work, turnstile or recaptcha.',
                'default' => Provider::ProofOfWork->value,
                'example' => Provider::ProofOfWork->value,
            ])
            // Backwards compatibility
            ->addRule('key', [
                'hidden' => true,
                'type' => self::TYPE_STRING,
                'description' => 'Deprecated for old versions using alias endpoint to create universal platform.',
                'default' => '',
                'example' => 'com.company.appname',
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
        return 'Platform Web';
    }

    /**
     * Get Type
     *
     * @return string
     */
    public function getType(): string
    {
        return Response::MODEL_PLATFORM_WEB;
    }

    public function filter(Document $document): Document
    {
        // Only the provider is shown; its secret stays on the server
        $document->setAttribute('integrity', ($document->getAttribute('integrity') ?? [])['provider'] ?? Provider::ProofOfWork->value);

        return $document;
    }
}
