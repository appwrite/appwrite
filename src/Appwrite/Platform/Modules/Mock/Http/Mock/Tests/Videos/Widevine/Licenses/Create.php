<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Tests\Videos\Widevine\Licenses;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Text;

/**
 * Google's Widevine licence service, as far as a licence proxy sees it, for
 * the e2e suite: it checks the request is signed with Google's public test
 * account and carries the device's request and the content key, and answers
 * with a licence naming what it was given. Development mode only.
 */
class Create extends Action
{
    use HTTP;

    /** Google's published test account, which the e2e suite connects. */
    private const SIGNER = 'widevine_test';

    private const SECRET = '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9';

    private const IV = 'd58ce954203b7c9a9a9d467f59839249';

    public static function getName(): string
    {
        return 'createMockWidevineLicense';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/mock/tests/videos/widevine/cenc/getlicense/:signer')
            ->desc('Widevine licence service')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->param('signer', '', new Text(128), 'Widevine account name.')
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(string $signer, Request $request, Response $response): void
    {
        if (System::getEnv('_APP_ENV', 'production') !== 'development') {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $body = \json_decode($request->getRawPayload(), true);
        $message = \is_array($body) && \is_string($body['request'] ?? null) ? (string) \base64_decode($body['request'], true) : '';

        $expected = \base64_encode((string) \openssl_encrypt(
            \sha1($message, true),
            'aes-256-cbc',
            (string) \hex2bin(self::SECRET),
            OPENSSL_RAW_DATA,
            (string) \hex2bin(self::IV),
        ));

        if ($signer !== self::SIGNER || ($body['signer'] ?? null) !== self::SIGNER || ($body['signature'] ?? null) !== $expected) {
            $response->json(['status' => 'SIGNATURE_FAILED']);

            return;
        }

        $license = \json_decode($message, true);
        $spec = \is_array($license) ? ($license['content_key_specs'][0] ?? null) : null;
        $payload = \is_array($license) && \is_string($license['payload'] ?? null) ? \base64_decode($license['payload'], true) : false;

        if (!\is_array($spec) || !\is_string($spec['key_id'] ?? null) || !\is_string($spec['key'] ?? null) || $payload === false || $payload === '') {
            $response->json(['status' => 'INVALID_LICENSE_CHALLENGE']);

            return;
        }

        $response->json([
            'status' => 'OK',
            'license' => \base64_encode(\implode(' ', [
                'widevine',
                \bin2hex((string) \base64_decode($spec['key_id'], true)),
                \bin2hex((string) \base64_decode($spec['key'], true)),
                \bin2hex($payload),
                (string) ($license['policy_overrides']['license_duration_seconds'] ?? 0),
            ])),
        ]);
    }
}
