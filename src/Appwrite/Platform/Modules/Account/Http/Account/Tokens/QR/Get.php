<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Account\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Locale\Locale;
use Utopia\Platform\Scope\HTTP;

class Get extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'getQRToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/account/tokens/qr/:tokenId')
            ->desc('Get QR token')
            ->groups(['api', 'account', 'auth'])
            ->label('scope', 'account')
            ->label('auth.type', 'qr')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'getQRToken',
                description: <<<EOT
                Get a QR token by its unique ID, as the signed-in user who scanned its QR code. The response describes the device asking to be signed in, its IP, country, browser and operating system, and the security phrase if one was requested. Show these to the user before they approve or reject the sign-in with [Update QR token status](/docs/references/cloud/client-web/account#updateQRTokenStatus). The secret is never included.
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_QR_TOKEN,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->label('abuse', [Limit::attempts(['projectId', 'url', 'userId'], 60)])
            ->param('tokenId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'QR token ID, the `tokenId` query parameter of the scanned URL.', false, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('locale')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $tokenId,
        Response $response,
        Database $dbForProject,
        Locale $locale,
        Authorization $authorization,
    ): void {
        // The token belongs to no user before it is approved: whoever scanned the code may read it
        $token = $authorization->skip(fn () => $dbForProject->getDocument('qrTokens', $tokenId));

        if ($token->isEmpty()) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $token
            ->setAttribute('secret', '')
            ->setAttribute('status', $this->getQRTokenStatus($token))
            ->setAttribute('countryName', $locale->getText('countries.' . $token->getAttribute('countryCode'), $locale->getText('locale.country.unknown')));

        $response->dynamic($token, Response::MODEL_QR_TOKEN);
    }
}
