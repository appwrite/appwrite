<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Recovery\OTP;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Validator\PasswordDictionary;
use Appwrite\Auth\Validator\PasswordHistory;
use Appwrite\Auth\Validator\PasswordPwned;
use Appwrite\Auth\Validator\PasswordStrength;
use Appwrite\Auth\Validator\PersonalData;
use Appwrite\Bus\Events\EmailVerified;
use Appwrite\Event\Event;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Hooks\Hooks;
use Appwrite\Messaging\Adapter\Mqtt;
use Appwrite\Platform\Action;
use Appwrite\Platform\Modules\Account\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Code as ProofsCode;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Bus\Bus;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\AllOf;
use Utopia\Validator\Text;
use Utopia\Validator\Validator;

class Update extends Base
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateRecoveryOTP';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/account/recovery/otp')
            ->desc('Update password recovery (OTP)')
            ->groups(['api', 'account'])
            ->label('scope', 'sessions.write')
            ->label('event', 'users.[userId].recovery.[tokenId].update')
            ->label('audits.event', 'recovery.update')
            ->label('audits.resource', 'user/{response.userId}')
            ->label('audits.userId', '{response.userId}')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'recovery',
                name: 'updateRecoveryOTP',
                description: '/docs/references/account/update-recovery-otp.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_TOKEN,
                    )
                ],
                contentType: ContentType::JSON,
            ))
            ->label('abuse', [Limit::attempts(['projectId', 'url', 'param.userId', 'param.tokenId'], 10, everyone: true)])
            ->param('userId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Deprecated: use tokenId. The account\'s ID, or the userId createRecoveryOTP returned.', true, ['dbForProject'], deprecated: true)
            ->param('secret', '', new Text(256), 'Valid recovery OTP code.')
            ->param('password', '', fn ($project, $passwordsDictionary) => new PasswordFormat(new AllOf([new PasswordStrength($project->getAttribute('auths', [])['passwordStrength'] ?? []), new PasswordDictionary($passwordsDictionary, enabled: $project->getAttribute('auths', [])['passwordDictionary'] ?? false, denyList: $project->getAttribute('auths', [])['passwordDictionaryDenyList'] ?? [])], Validator::TYPE_STRING)), 'New user password. Must be between 8 and 256 chars.', false, ['project', 'passwordsDictionary'])
            ->param('tokenId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Token ID: the `$id` of the token createRecoveryOTP returned.', true, ['dbForProject'])
            ->inject('response')
            ->inject('user')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('hooks')
            ->inject('proofForPassword')
            ->inject('proofForCode')
            ->inject('authorization')
            ->inject('pwnedPasswords')
            ->inject('mqtt')
            ->inject('queueForRealtime')
            ->inject('bus')
            ->callback($this->action(...));
    }

    public function action(
        string $userId,
        string $secret,
        string $password,
        string $tokenId,
        Response $response,
        User $user,
        Database $dbForProject,
        Document $project,
        Event $queueForEvents,
        Hooks $hooks,
        ProofsPassword $proofForPassword,
        ProofsCode $proofForCode,
        Authorization $authorization,
        PasswordPwned $pwnedPasswords,
        Mqtt $mqtt,
        Realtime $queueForRealtime,
        Bus $bus,
    ): void {
        // One handle per request, so the guess limit, which counts per handle, can't be reset by varying the other
        if (($userId === '') === ($tokenId === '')) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Pass exactly one of tokenId and userId.');
        }

        if ($tokenId !== '') {
            [$profile, $verifiedToken] = $this->verifyFiledToken($tokenId, $secret, TOKEN_TYPE_RECOVERY_OTP, [$proofForCode], $dbForProject, $authorization);
        } else {
            /** @var User $profile */
            $profile = $dbForProject->getDocument('users', $userId);

            $verifiedToken = $profile->isEmpty() ? false : $profile->tokenVerify(TOKEN_TYPE_RECOVERY_OTP, $secret, $proofForCode);

            // Clients that predate tokenId send the userId createRecoveryOTP returned, which is the token's ID
            if (!$verifiedToken) {
                [$profile, $verifiedToken] = $this->verifyFiledToken($userId, $secret, TOKEN_TYPE_RECOVERY_OTP, [$proofForCode], $dbForProject, $authorization);
            }
        }

        // An unknown user answers like a wrong secret, so the route can't tell which accounts exist
        if (!$verifiedToken) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        if ($project->getAttribute('auths', [])['personalDataCheck'] ?? false) {
            $personalDataValidator = new PersonalData($profile->getId(), $profile->getAttribute('email'), $profile->getAttribute('name'), $profile->getAttribute('phone'), denyList: $project->getAttribute('auths', [])['personalDataDenyList'] ?? []);
            if (!$personalDataValidator->isValid($password)) {
                throw new Exception(Exception::USER_PASSWORD_PERSONAL_DATA);
            }
        }

        $authorization->addRole(Role::user($profile->getId())->toString());

        $newPassword = $proofForPassword->hash($password);

        $hash = ProofsPassword::createHash($profile->getAttribute('hash'), $profile->getAttribute('hashOptions'));
        $historyLimit = $project->getAttribute('auths', [])['passwordHistory'] ?? 0;
        $history = $profile->getAttribute('passwordHistory', []);

        if ($historyLimit > 0) {
            $validator = new PasswordHistory($history, $hash);
            if (!$validator->isValid($password)) {
                throw new Exception(Exception::USER_PASSWORD_RECENTLY_USED);
            }

            $history[] = $newPassword;
            $history = array_slice($history, (count($history) - $historyLimit), $historyLimit);
        }

        // null when the policy did not look, false when it looked and found nothing
        $pwnedPolicy = $project->getAttribute('auths', [])['passwordPwned'] ?? [];
        $passwordPwned = ($pwnedPolicy['enabled'] ?? true)
            ? !$pwnedPasswords->isValid($password)
            : null;
        if ($passwordPwned && ($pwnedPolicy['users'] ?? false)) {
            throw new Exception(Exception::USER_PASSWORD_PWNED);
        }

        $hooks->trigger('passwordValidator', [$dbForProject, $project, $password, &$user, true]);

        $sessions = $profile->getAttribute('sessions', []);

        $claimed = false;
        $recoveryDocument = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $verifiedToken, $profile, $project, $newPassword, $history, $passwordPwned, $proofForPassword, &$claimed, $mqtt) {
            $claimed = false; // A retried attempt starts over
            $document = $dbForProject->getDocument('tokens', $verifiedToken->getId());
            if (!$dbForProject->deleteDocument('tokens', $verifiedToken->getId())) {
                return;
            }

            // Recovery proves an unverified email, so whoever registered it keeps no other way in.
            // MFA in force is left alone, so the new password still needs the second factor to sign in
            /** @var User $locked */
            $locked = $authorization->skip(fn () => $dbForProject->getDocument('users', $profile->getId(), forUpdate: true));
            $guarded = $locked->getMinimumFactors() > 1;
            if (!$locked->getAttribute('emailVerification', false) && !$guarded) {
                $authorization->skip(fn () => User::revokeCredentials($dbForProject, $profile, $project, mqtt: $mqtt));
                $claimed = true;
            }

            // Under the user lock, so a concurrent recovery request is either deleted here or lands after the reset
            User::deleteRecoveryTokens($dbForProject, $profile);

            $updates = [
                'password' => $newPassword,
                'passwordHistory' => $history,
                'passwordPwned' => $passwordPwned,
                'passwordUpdate' => DateTime::now(),
                'hash' => $proofForPassword->getHash()->getName(),
                'hashOptions' => $proofForPassword->getHash()->getOptions(),
            ];
            if (!$guarded) {
                $updates['emailVerification'] = true;
            }
            $dbForProject->updateDocument('users', $profile->getId(), new Document($updates));

            return $document;
        });

        // Thrown outside the transaction, which would otherwise retry the reuse as a transient failure.
        if ($recoveryDocument === null) {
            throw new Exception(Exception::USER_INVALID_TOKEN);
        }

        $profile = $dbForProject->getDocument('users', $profile->getId());
        $profile->setAttribute('sessions', $sessions);
        $user->setAttributes($profile->getArrayCopy());

        $invalidate = $project->getAttribute('auths', default: [])['invalidateSessions'] ?? true;
        if ($invalidate) {
            User::invalidateAuthentication($dbForProject, $profile);
        }

        $dbForProject->purgeCachedDocument('users', $profile->getId());

        // A claimed account is one whose unverified email this recovery just verified
        if ($claimed) {
            $bus->dispatch(new EmailVerified(user: $user->getArrayCopy(), project: $project->getArrayCopy()));
        }

        try {
            $mqtt->revoke($project->getId(), $profile->getId());
        } catch (\Throwable $error) {
            Console::error('Failed to revoke MQTT connections: ' . $error->getMessage());
        }

        if ($claimed) {
            // Sent before the request's own event, which would otherwise reach the registrant with the claimant's data
            (clone $queueForRealtime)
                ->reset()
                ->setProject($project)
                ->setEvent('users.[userId].sessions.delete')
                ->setParam('userId', $profile->getId())
                ->trigger();
        }

        $queueForEvents
            ->setParam('userId', $profile->getId())
            ->setParam('tokenId', $recoveryDocument->getId())
            ->setPayload($response->showSensitive(fn () => $response->output($recoveryDocument, Response::MODEL_TOKEN)), sensitive: ['secret']);

        $response->dynamic($recoveryDocument, Response::MODEL_TOKEN);
    }
}
