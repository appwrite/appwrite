<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Verifications\Email;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\MFA\Type;
use Appwrite\Bus\Events\EmailChanged;
use Appwrite\Bus\Events\EmailVerified;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Bus\Bus;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Email;
use Utopia\Locale\Locale;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Text;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateEmailVerification';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/account/verifications/email')
            ->httpAlias('/v1/account/verification')
            ->desc('Update email verification (confirmation)')
            ->groups(['api', 'account'])
            ->label('scope', 'public')
            ->label('event', 'users.[userId].verification.[tokenId].update')
            ->label('audits.event', 'verification.update')
            ->label('audits.resource', 'user/{response.userId}')
            ->label('sdk', [
                new Method(
                    namespace: 'account',
                    group: 'verification',
                    name: 'updateEmailVerification',
                    description: '/docs/references/account/update-email-verification.md',
                    auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                    responses: [
                        new SDKResponse(
                            code: Response::STATUS_CODE_OK,
                            model: Response::MODEL_TOKEN,
                        )
                    ],
                    contentType: ContentType::JSON
                ),
                new Method(
                    namespace: 'account',
                    group: 'verification',
                    name: 'updateVerification',
                    description: '/docs/references/account/update-email-verification.md',
                    auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                    responses: [
                        new SDKResponse(
                            code: Response::STATUS_CODE_OK,
                            model: Response::MODEL_TOKEN,
                        )
                    ],
                    contentType: ContentType::JSON,
                    deprecated: new Deprecated(
                        since: '1.8.0',
                        replaceWith: 'account.updateEmailVerification'
                    ),
                    public: false,
                )
            ])
            ->label('abuse', [Limit::attempts(['projectId', 'url', 'param.userId'], 10, everyone: true)])
            ->param('userId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'User ID.', false, ['dbForProject'])
            ->param('secret', '', new Text(256), 'Valid verification token.')
            ->inject('response')
            ->inject('user')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->inject('proofForToken')
            ->inject('authorization')
            ->inject('project')
            ->inject('bus')
            ->inject('session')
            ->inject('locale')
            ->inject('mqtt')
            ->callback($this->action(...));
    }

    public function action(
        string $userId,
        string $secret,
        Response $response,
        User $user,
        Database $dbForProject,
        Event $queueForEvents,
        ProofsToken $proofForToken,
        Authorization $authorization,
        Document $project,
        Bus $bus,
        ?Document $current,
        Locale $locale,
        Mqtt $mqtt,
    ): void {
        /** @var User $profile */
        $profile = $authorization->skip(fn () => $dbForProject->getDocument('users', $userId));

        // An unknown user answers like a wrong secret, so the route can't tell which accounts exist
        if ($profile->isEmpty()) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $verifiedToken = $profile->tokenVerify(TOKEN_TYPE_VERIFICATION, $secret, $proofForToken);

        if (!$verifiedToken) {
            // A link sent to a new address confirms that address, and applies the email change that sent it
            $changeToken = $profile->tokenVerify(TOKEN_TYPE_EMAIL_CHANGE, $secret, $proofForToken);
            if (!$changeToken) {
                throw new Exception(Exception::USER_INVALID_TOKEN);
            }

            $this->applyChange($profile, $changeToken, $current, $user, $response, $dbForProject, $queueForEvents, $authorization, $project, $bus, $locale, $mqtt);
            return;
        }

        $authorization->addRole(Role::user($profile->getId())->toString());

        $verification = $dbForProject->getDocument('tokens', $verifiedToken->getId());

        // Claim the token under the user row lock an email change takes, which deletes tokens sent to the old address
        $wasVerified = false;
        $profile = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $profile, $verifiedToken, &$wasVerified) {
            $locked = $authorization->skip(fn () => $dbForProject->getDocument('users', $profile->getId(), forUpdate: true));
            $wasVerified = $locked->getAttribute('emailVerification', false);

            if (!$dbForProject->deleteDocument('tokens', $verifiedToken->getId())) {
                throw new Exception(Exception::USER_INVALID_TOKEN);
            }

            return $dbForProject->updateDocument('users', $profile->getId(), new Document(['emailVerification' => true]));
        });

        $user->setAttributes($profile->getArrayCopy());
        $dbForProject->purgeCachedDocument('users', $profile->getId());

        if (!$wasVerified) {
            $bus->dispatch(new EmailVerified(user: $user->getArrayCopy(), project: $project->getArrayCopy()));
        }

        $queueForEvents
            ->setParam('userId', $userId)
            ->setParam('tokenId', $verification->getId())
            ->setPayload($response->showSensitive(fn () => $response->output($verification, Response::MODEL_TOKEN)), sensitive: ['secret']);

        $response->dynamic($verification, Response::MODEL_TOKEN);
    }

    /**
     * Replace the user's address with the pending one the link was sent to. Everything that
     * was issued to the previous address goes, as an immediate email update does, and the
     * previous address is told about the change.
     */
    private function applyChange(
        User $profile,
        Document $changeToken,
        ?Document $current,
        User $user,
        Response $response,
        Database $dbForProject,
        Event $queueForEvents,
        Authorization $authorization,
        Document $project,
        Bus $bus,
        Locale $locale,
        Mqtt $mqtt,
    ): void {
        $authorization->addRole(Role::user($profile->getId())->toString());

        $token = $dbForProject->getDocument('tokens', $changeToken->getId());
        $sessions = $profile->getAttribute('sessions', []);
        $previous = (string) $profile->getAttribute('email', '');

        try {
            $updated = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $profile, $changeToken): ?Document {
                $locked = $authorization->skip(fn () => $dbForProject->getDocument('users', $profile->getId(), forUpdate: true));
                $email = (string) $locked->getAttribute('emailPending', '');
                $sequence = $locked->getSequence();

                // Claiming the token makes the link single use
                if ($email === '' || !$dbForProject->deleteDocument('tokens', $changeToken->getId())) {
                    return null;
                }

                // Taken since the link was sent: the change is dropped, and refused like a bad link
                $taken = !$authorization->skip(fn () => $dbForProject->findOne('identities', [
                    Query::equal('providerEmail', [$email]),
                    Query::notEqual('userInternalId', $sequence),
                ]))->isEmpty()
                    || !$authorization->skip(fn () => $dbForProject->findOne('targets', [
                        Query::equal('identifier', [$email]),
                        Query::notEqual('userInternalId', $sequence),
                    ]))->isEmpty();

                if ($taken) {
                    $dbForProject->updateDocument('users', $locked->getId(), new Document(['emailPending' => '']));
                    return null;
                }

                $emailMetadata = [
                    'emailCanonical' => null,
                    'emailIsCanonical' => null,
                    'emailIsCorporate' => null,
                    'emailIsDisposable' => null,
                    'emailIsFree' => null,
                ];

                try {
                    $parsedEmail = new Email($email);
                    $canonical = $parsedEmail->getCanonical();
                    $emailMetadata = [
                        'emailCanonical' => $canonical,
                        'emailIsCanonical' => $parsedEmail->get() === $canonical,
                        'emailIsCorporate' => $parsedEmail->isCorporate(),
                        'emailIsDisposable' => $parsedEmail->isDisposable(),
                        'emailIsFree' => $parsedEmail->isFree(),
                    ];
                } catch (\Throwable) {
                }

                $lockedEmail = $locked->getAttribute('email');

                $updated = $dbForProject->updateDocument('users', $locked->getId(), new Document([
                    'email' => $email,
                    'emailPending' => '',
                    'emailVerification' => true,
                    ...$emailMetadata,
                ]));

                $oldTarget = \array_find($locked->getAttribute('targets', []), static fn (Document $target): bool => $target->getAttribute('identifier') === $lockedEmail);
                if ($oldTarget instanceof Document && !$oldTarget->isEmpty()) {
                    $authorization->skip(fn () => $dbForProject->updateDocument('targets', $oldTarget->getId(), new Document(['identifier' => $email])));
                }

                $authorization->skip(fn () => $dbForProject->deleteDocuments('tokens', [
                    Query::equal('userInternalId', [$sequence]),
                    Query::equal('type', [
                        TOKEN_TYPE_RECOVERY,
                        TOKEN_TYPE_RECOVERY_OTP,
                        TOKEN_TYPE_VERIFICATION,
                        TOKEN_TYPE_VERIFICATION_OTP,
                        TOKEN_TYPE_MAGIC_URL,
                        TOKEN_TYPE_EMAIL,
                        TOKEN_TYPE_EMAIL_CHANGE,
                    ]),
                ]));
                $authorization->skip(fn () => $dbForProject->deleteDocuments('challenges', [
                    Query::equal('userInternalId', [$sequence]),
                    Query::equal('type', [Type::EMAIL]),
                ]));
                // A pending invite was sent to the old address, so it must not prove the new one
                $authorization->skip(fn () => $dbForProject->updateDocuments('memberships', new Document(['secret' => '']), [
                    Query::equal('userInternalId', [$sequence]),
                    Query::equal('confirm', [false]),
                ]));

                return $updated;
            });
        } catch (Duplicate) {
            // Another account took the address since the link was sent
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $dbForProject->purgeCachedDocument('users', $profile->getId());

        // Thrown outside the transaction, which would otherwise retry the reuse as a transient failure
        if ($updated === null) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        if ($project->getAttribute('auths', [])['invalidateSessions'] ?? true) {
            $keep = $current !== null && $user->getId() === $profile->getId() ? $current->getId() : null;
            User::invalidateAuthentication($dbForProject, $profile->setAttribute('sessions', $sessions), $keep);
            $dbForProject->purgeCachedDocument('users', $profile->getId());

            try {
                $mqtt->revoke($project->getId(), $profile->getId());
            } catch (\Throwable $error) {
                Console::error('Failed to revoke MQTT connections: ' . $error->getMessage());
            }
        }

        $user->setAttributes($updated->getArrayCopy());

        $bus->dispatch(new EmailVerified(user: $user->getArrayCopy(), project: $project->getArrayCopy()));
        $bus->dispatch(new EmailChanged(user: $user->getArrayCopy(), project: $project->getArrayCopy(), previous: $previous, locale: $locale->default));

        $queueForEvents
            ->setEvent('users.[userId].update.email')
            ->setParam('userId', $profile->getId())
            ->setPayload($response->output($updated, Response::MODEL_ACCOUNT));

        $response->dynamic($token, Response::MODEL_TOKEN);
    }
}
