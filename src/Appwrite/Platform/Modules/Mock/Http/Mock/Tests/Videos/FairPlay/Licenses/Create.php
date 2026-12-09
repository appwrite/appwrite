<?php

namespace Appwrite\Platform\Modules\Mock\Http\Mock\Tests\Videos\FairPlay\Licenses;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

/**
 * An account holder's FairPlay key server, for the e2e suite: it checks the
 * request is signed with the secret the suite connects and carries the
 * device's request, the key, its IV and the duration, and answers with a
 * licence naming what it was given. Development mode only.
 */
class Create extends Action
{
    use HTTP;

    /** The secret the e2e suite shares with this key server. */
    private const SECRET = 'e2e-fairplay-key-server-shared-secret';

    public static function getName(): string
    {
        return 'createMockFairPlayLicense';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/mock/tests/videos/fairplay/licenses')
            ->desc('FairPlay key server')
            ->groups(['mock'])
            ->label('scope', 'public')
            ->label('docs', false)
            ->label('mock', true)
            ->inject('request')
            ->inject('response')
            ->callback($this->action(...));
    }

    public function action(Request $request, Response $response): void
    {
        if (System::getEnv('_APP_ENV', 'production') !== 'development') {
            throw new Exception(Exception::GENERAL_NOT_IMPLEMENTED);
        }

        $body = $request->getRawPayload();
        $response->setContentType('text/plain');

        if (!\hash_equals(\hash_hmac('sha256', $body, self::SECRET), $request->getHeaderLine('x-signature'))) {
            $response->setStatusCode(403)->send('Invalid signature');

            return;
        }

        $message = \json_decode($body, true);
        $spc = \is_array($message) && \is_string($message['spc'] ?? null) ? \base64_decode($message['spc'], true) : false;
        $hex = fn (mixed $value): bool => \is_string($value) && \strlen($value) === 32 && \ctype_xdigit($value);

        if (!\is_array($message) || $spc === false || $spc === '' || !$hex($message['keyId'] ?? null) || !$hex($message['key'] ?? null) || !$hex($message['iv'] ?? null) || !\is_int($message['duration'] ?? null)) {
            $response->setStatusCode(400)->send('Invalid licence request');

            return;
        }

        $response
            ->setContentType('application/octet-stream')
            ->send(\implode(' ', ['fairplay', $message['keyId'], $message['key'], $message['iv'], \bin2hex($spc), (string) $message['duration']]));
    }
}
