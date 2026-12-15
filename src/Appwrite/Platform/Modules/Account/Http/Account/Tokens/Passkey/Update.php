<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\Passkey;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Passkey\Ceremony;
use Appwrite\Auth\Passkey\Challenges;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Passkeys\Exception as PasskeyException;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Assoc;

class Update extends Action
{
    use HTTP;

    /**
     * Guests call this endpoint, so only the members of `PublicKeyCredential.toJSON()` reach the ceremony.
     */
    private const ALLOWED_KEYS = [
        'id',
        'rawId',
        'type',
        'response',
        'authenticatorAttachment',
        'clientExtensionResults',
    ];

    public static function getName(): string
    {
        return 'updatePasskeyToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/account/tokens/passkey')
            ->desc('Update passkey token')
            ->groups(['api', 'account'])
            ->label('scope', 'sessions.write')
            ->label('audits.event', 'passkey.token.create')
            ->label('audits.resource', 'user/{response.userId}')
            ->label('audits.userId', '{response.userId}')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'updatePasskeyToken',
                description: <<<EOT
                Complete a passkey sign-in started with [Create passkey token](/docs/references/cloud/client-web/account#createPasskeyToken). Pass the challenge ID and the JSON form of the credential returned by `navigator.credentials.get()`, for example `credential.toJSON()`. The returned token includes its secret and expires after 1 minute: exchange it for a session with [Create session](/docs/references/cloud/client-web/account#createSession). Passkeys require user verification, so the session also satisfies MFA. Each challenge can only be used once.
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_TOKEN_SECRET,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->label('abuse', [Limit::attempts(['url', 'ip'], 10)])
            ->param('challengeId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Challenge ID returned by createPasskeyToken.', false, ['dbForProject'])
            ->param('credential', [], new Assoc(), 'Authentication credential returned by the authenticator, in the JSON form produced by `PublicKeyCredential.toJSON()`.')
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('proofForToken')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    /**
     * @param array<string, mixed> $credential
     */
    public function action(
        string $challengeId,
        array $credential,
        Request $request,
        Response $response,
        Document $project,
        Database $dbForProject,
        ProofsToken $proofForToken,
        Authorization $authorization,
    ): void {
        // Configuration changes invalidate outstanding challenges
        $ceremony = Ceremony::fromProject($project, $request->getOrigin()) ?? throw new Exception(Exception::USER_INVALID_TOKEN);
        $credential = \array_intersect_key($credential, \array_flip(self::ALLOWED_KEYS));

        $state = (new Challenges($dbForProject, $authorization))->consume($challengeId, Ceremony::TYPE_AUTHENTICATION, $ceremony);

        try {
            $identifier = $ceremony->identify($credential);
        } catch (PasskeyException $th) {
            throw new Exception(Exception::USER_PASSKEY_INVALID, previous: $th);
        }

        $passkey = $authorization->skip(fn () => $dbForProject->findOne('authenticators', [
            Query::equal('identifier', [$identifier]),
            Query::equal('type', [Ceremony::TYPE]),
            Query::equal('verified', [true]),
        ]));
        if ($passkey->isEmpty()) {
            throw new Exception(Exception::USER_PASSKEY_INVALID);
        }

        // The internal ID guards against a deleted user whose public ID was reused
        $user = $authorization->skip(fn () => $dbForProject->getDocument('users', $passkey->getAttribute('userId')));
        if ($user->isEmpty() || $user->getSequence() !== $passkey->getAttribute('userInternalId')) {
            throw new Exception(Exception::USER_PASSKEY_INVALID);
        }

        // Verify against the stored record under a row lock, so concurrent sign-ins with one credential
        // see each other's counters instead of all accepting the same one
        try {
            $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $ceremony, $state, $credential, $passkey) {
                $current = $authorization->skip(fn () => $dbForProject->getDocument('authenticators', $passkey->getId(), forUpdate: true));
                if ($current->isEmpty() || !$current->getAttribute('verified')) {
                    throw new Exception(Exception::USER_PASSKEY_INVALID);
                }

                $data = $current->getAttribute('data', []);
                $verified = $ceremony->verifyAuthentication($state, $credential, $data['record']);

                $authorization->skip(fn () => $dbForProject->updateDocument('authenticators', $current->getId(), new Document([
                    'data' => \array_merge($data, ['record' => $verified->record]),
                    'algorithm' => $verified->algorithm?->value,
                    'accessedAt' => DateTime::now(),
                ])));
            });
        } catch (PasskeyException $th) {
            throw new Exception(Exception::USER_PASSKEY_INVALID, previous: $th);
        }

        // Only after verification, so the response never reveals who owns an unproven credential
        if ($user->getAttribute('status') === false) {
            throw new Exception(Exception::USER_BLOCKED);
        }

        $secret = $proofForToken->generate();
        $token = $authorization->skip(fn () => $dbForProject->createDocument('tokens', new Document([
            '$id' => Id::unique(),
            '$permissions' => [
                Permission::read(Role::user($user->getId())),
                Permission::update(Role::user($user->getId())),
                Permission::delete(Role::user($user->getId())),
            ],
            'userId' => $user->getId(),
            'userInternalId' => $user->getSequence(),
            'type' => TOKEN_TYPE_PASSKEY,
            'secret' => $proofForToken->hash($secret),
            'expire' => DateTime::addSeconds(new \DateTime(), PASSKEY_TOKEN_DURATION),
            'userAgent' => $request->getUserAgent('UNKNOWN'),
            'ip' => $request->getClientIP(),
        ])));

        $dbForProject->purgeCachedDocument('users', $user->getId());

        // Possession of the passkey is proven, so the caller gets the secret to exchange for a session
        $token->setAttribute('secret', $secret);
        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($token, Response::MODEL_TOKEN_SECRET);
    }
}
