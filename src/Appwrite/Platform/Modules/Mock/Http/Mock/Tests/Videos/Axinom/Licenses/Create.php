<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Tests\Videos\Axinom\Licenses;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\WhiteList;

/**
 * An Axinom DRM tenant's licence services, as far as a licence proxy sees
 * them, for the e2e suite. A request carries the device's request as its body
 * and a License Service Message beside it: a token signed with the tenant's
 * communication key, holding the content key encrypted with the same key. The
 * mock opens both the way the tenant does and answers with a licence naming
 * what it was given. Development mode only.
 */
class Create extends Action
{
    use HTTP;

    /** The tenant the e2e suite connects. */
    public const string COMMUNICATION_KEY_ID = 'aa0151d7-081c-4699-a049-fc584556c9d2';

    public const string COMMUNICATION_KEY = 'RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=';

    public static function getName(): string
    {
        return 'createMockAxinomLicense';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/mock/tests/videos/axinom/:system/AcquireLicense')
            ->desc('Axinom DRM licence service')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->param('system', '', new WhiteList(['widevine', 'playready', 'fairplay'], true), 'DRM system the licence service is for.')
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(string $system, Request $request, Response $response): void
    {
        if (System::getEnv('_APP_ENV', 'production') !== 'development') {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $secret = (string) \base64_decode(self::COMMUNICATION_KEY, true);
        $parts = \explode('.', $request->getHeaderLine('x-axdrm-message', ''));
        $signed = \count($parts) === 3
            && \hash_equals(\hash_hmac('sha256', $parts[0] . '.' . $parts[1], $secret, true), self::decode($parts[2]));

        if (!$signed) {
            $this->refuse($response, 401, 'The License Service Message is not signed with the communication key of this tenant.');

            return;
        }

        $token = \json_decode(self::decode($parts[1]), true);
        $message = \is_array($token) && \is_array($token['message'] ?? null) ? $token['message'] : [];
        $inline = $message['content_keys_source']['inline'][0] ?? null;
        $kid = \is_array($inline) ? \str_replace('-', '', (string) ($inline['id'] ?? '')) : '';
        $wrapped = \is_array($inline) ? (string) \base64_decode((string) ($inline['encrypted_key'] ?? ''), true) : '';

        if (
            \strtolower((string) ($token['com_key_id'] ?? '')) !== self::COMMUNICATION_KEY_ID
            || ($message['type'] ?? null) !== 'entitlement_message'
            || \strlen($kid) !== 32
            || !\ctype_xdigit($kid)
            || \strlen($wrapped) !== 16
        ) {
            $this->refuse($response, 400, 'The License Service Message names no content key this tenant can read.');

            return;
        }

        // The content key is one block: AES-256-CBC under the communication key, with the key ID as the IV.
        $key = \openssl_decrypt($wrapped, 'aes-256-cbc', $secret, OPENSSL_RAW_DATA | OPENSSL_ZERO_PADDING, (string) \hex2bin($kid));
        $challenge = $request->getRawPayload();

        if ($key === false || $challenge === '') {
            $this->refuse($response, 400, 'The licence request is empty.');

            return;
        }

        $licence = [$system, \strtolower($kid), \bin2hex($key)];

        if ($system === 'fairplay') {
            // FairPlay hands the IV over with the key, so the service has to be told it.
            $iv = (string) \base64_decode((string) ($inline['iv'] ?? ''), true);

            if (\strlen($iv) !== 16) {
                $this->refuse($response, 400, 'A FairPlay content key needs its IV.');

                return;
            }

            $licence[] = \bin2hex($iv);
        }

        $licence[] = \bin2hex($challenge);
        $licence[] = (string) (int) ($message['license']['duration'] ?? 0);

        $response
            ->setContentType($system === 'playready' ? 'text/xml' : 'application/octet-stream')
            ->send(\implode(' ', $licence));
    }

    /** A refusal as the service words one: a status, and the reason in a header of its own. */
    private function refuse(Response $response, int $status, string $reason): void
    {
        $response
            ->setStatusCode($status)
            ->addHeader('X-AxDrm-ErrorMessage', $reason)
            ->send('');
    }

    private static function decode(string $part): string
    {
        return (string) \base64_decode(\strtr($part, '-_', '+/'), false);
    }
}
