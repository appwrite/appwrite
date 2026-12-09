<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\QR\Status;

use Appwrite\Abuse\Limit;
use Appwrite\Event\Event;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Account\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Auth\Store;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Locale\Locale;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\WhiteList;

class Update extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateQRTokenStatus';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/account/tokens/qr/:tokenId/status')
            ->desc('Update QR token status')
            ->groups(['api', 'account', 'auth'])
            ->label('scope', 'account')
            ->label('auth.type', 'qr')
            ->label('audits.event', 'qr.token.update')
            ->label('audits.resource', 'user/{user.$id}')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'updateQRTokenStatus',
                description: <<<EOT
                Approve or reject a QR token as the signed-in user. Approving lets the device that created the token sign in as this user: it exchanges the token ID and its secret for a session with [Create session](/docs/references/cloud/client-web/account#createSession). If the user has MFA enabled, they can only approve from a session that completed it, and the new session does not ask for a second factor again. Only a pending token that has not expired can be updated, and the first decision is final. Before approving, show the user the device details from [Get QR token](/docs/references/cloud/client-web/account#getQRToken).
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
            ->param('status', '', new WhiteList([QR_TOKEN_STATUS_APPROVED, QR_TOKEN_STATUS_REJECTED], true), 'New status of the QR token. Can be one of: ' . QR_TOKEN_STATUS_APPROVED . ', ' . QR_TOKEN_STATUS_REJECTED . '.', enum: new Enum(name: 'QRTokenStatus'))
            ->inject('request')
            ->inject('response')
            ->inject('user')
            ->inject('store')
            ->inject('proofForToken')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('locale')
            ->inject('queueForEvents')
            ->inject('queueForRealtime')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $tokenId,
        string $status,
        Request $request,
        Response $response,
        User $user,
        Store $store,
        ProofsToken $proofForToken,
        Document $project,
        Database $dbForProject,
        Locale $locale,
        Event $queueForEvents,
        Realtime $queueForRealtime,
        Authorization $authorization,
    ): void {
        // MFA the approving session passed counts for the new session too. A JWT names a session without proving the
        // caller holds it, so an approval made with one passes nothing on
        $sessionId = $user->sessionVerify($store->getProperty('secret', ''), $proofForToken, $project->getAttribute('auths', [])['sessionsInvalidatedAt'] ?? null);
        $mfa = $sessionId && $user->getMinimumFactors() > 1 && $user->sessionFactorsMet($sessionId);

        // Decide under a row lock: of concurrent decisions the first one wins, and the others find the token decided.
        // An approval issues the sign-in token in the same transaction, so a token is never approved without one.
        $issued = new Document();
        try {
            $token = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $tokenId, $status, $request, $user, $mfa, &$issued) {
                $issued = new Document(); // A retried attempt starts over
                $current = $authorization->skip(fn () => $dbForProject->getDocument('qrTokens', $tokenId, forUpdate: true));
                if ($current->isEmpty() || $this->getQRTokenStatus($current) !== QR_TOKEN_STATUS_PENDING) {
                    return new Document();
                }

                if ($status === QR_TOKEN_STATUS_REJECTED) {
                    return $authorization->skip(fn () => $dbForProject->updateDocument('qrTokens', $current->getId(), new Document([
                        'status' => $status,
                    ])));
                }

                // The device that created the QR token already holds the secret, so the sign-in token shares its ID,
                // its hashed secret and its expiry, and is exchanged like any other token
                $issued = $authorization->skip(fn () => $dbForProject->createDocument('tokens', new Document([
                    '$id' => $current->getId(),
                    '$permissions' => [
                        Permission::read(Role::user($user->getId())),
                        Permission::update(Role::user($user->getId())),
                        Permission::delete(Role::user($user->getId())),
                    ],
                    'userId' => $user->getId(),
                    'userInternalId' => $user->getSequence(),
                    'type' => TOKEN_TYPE_QR,
                    'secret' => $current->getAttribute('secret'),
                    'expire' => $current->getAttribute('expire'),
                    'userAgent' => $request->getUserAgent('UNKNOWN'),
                    'ip' => $request->getClientIP(),
                ])));

                return $authorization->skip(fn () => $dbForProject->updateDocument('qrTokens', $current->getId(), new Document([
                    'status' => $status,
                    'userId' => $user->getId(),
                    'userInternalId' => $user->getSequence(),
                    'mfa' => $mfa,
                ])));
            });
        } catch (Duplicate) {
            // A sign-in token with this ID exists, so the QR token was approved before
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        // Unknown, expired and already decided tokens answer alike
        if ($token->isEmpty()) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        if (!$issued->isEmpty()) {
            $dbForProject->purgeCachedDocument('users', $user->getId());

            $issued->setAttribute('secret', '');

            $queueForEvents
                ->setEvent('users.[userId].tokens.[tokenId].create')
                ->setParam('userId', $user->getId())
                ->setParam('tokenId', $issued->getId())
                ->setPayload($response->output($issued, Response::MODEL_TOKEN), sensitive: ['secret']);
        }

        // Tell the device that shows the QR code, once it can act on the decision: the sign-in token is committed and
        // the user is out of the cache. Its channel is keyed by the token ID, which anyone who saw the code knows, so it
        // only says what was decided, never by whom
        (clone $queueForRealtime)
            ->reset()
            ->setProject($project)
            ->setEvent('qrTokens.[tokenId].update')
            ->setParam('tokenId', $token->getId())
            ->setPayload([
                'tokenId' => $token->getId(),
                'status' => $token->getAttribute('status'),
            ])
            ->trigger();

        $token
            ->setAttribute('secret', '')
            ->setAttribute('countryName', $locale->getText('countries.' . $token->getAttribute('countryCode'), $locale->getText('locale.country.unknown')));

        $response->dynamic($token, Response::MODEL_QR_TOKEN);
    }
}
