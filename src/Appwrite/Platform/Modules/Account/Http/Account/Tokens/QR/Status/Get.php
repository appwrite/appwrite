<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Status;

use Appwrite\Abuse\Limit;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Account\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Get extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'getQRTokenStatus';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/account/tokens/qr/:tokenId/status')
            ->desc('Get QR token status')
            ->groups(['api', 'account', 'auth'])
            ->label('scope', 'sessions.write')
            ->label('auth.type', 'qr')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'getQRTokenStatus',
                description: <<<EOT
                Get the status of a QR token from the device that created it, using the token ID and the secret returned by [Create QR token](/docs/references/cloud/client-web/account#createQRToken). Poll this endpoint every few seconds while the QR code is shown, or subscribe to the `qrTokens.{tokenId}` [Realtime](/docs/apis/realtime) channel and call it once after each time you connect, to catch a decision made before you were listening. The status is `pending` until the signed-in user decides, then `approved` or `rejected`, and `expired` if nobody decided in time. Once it is `approved`, the response includes the ID of the user who approved, and the token ID and secret can be exchanged for a session with [Create session](/docs/references/cloud/client-web/account#createSession).
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_QR_TOKEN_APPROVAL,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->label('abuse', [
                // Polling is the intended use: one call a second for the whole life of a token fits. Failures are
                // not limited per token, because the token ID is shown in the QR code and anyone who sees it could
                // otherwise lock the device that created it out of polling
                Limit::attempts(['url', 'ip', 'param.tokenId'], 300, TOKEN_EXPIRATION_QR, everyone: true),
                Limit::failures(['projectId', 'url', 'ip'], 100),
            ])
            ->param('tokenId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'QR token ID.', false, ['dbForProject'])
            ->param('secret', '', new Text(512), 'QR token secret, returned when the token was created.')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('proofForToken')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $tokenId,
        string $secret,
        Response $response,
        Database $dbForProject,
        ProofsToken $proofForToken,
        Authorization $authorization,
    ): void {
        $token = $authorization->skip(fn () => $dbForProject->getDocument('qrTokens', $tokenId));

        // The secret is checked even for an unknown ID, so a dead ID answers like a wrong secret, in the time one takes
        if (!$proofForToken->verify($secret, $token->getAttribute('secret', '')) || $token->isEmpty()) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $status = $this->getQRTokenStatus($token);

        $response->dynamic(new Document([
            'tokenId' => $token->getId(),
            'status' => $status,
            'userId' => $status === QR_TOKEN_STATUS_APPROVED ? $token->getAttribute('userId', '') : '',
        ]), Response::MODEL_QR_TOKEN_APPROVAL);
    }
}
