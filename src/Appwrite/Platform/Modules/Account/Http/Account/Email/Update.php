<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Email;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\MFA\Type;
use Appwrite\Auth\Validator\Password;
use Appwrite\Auth\Validator\PasswordDictionary;
use Appwrite\Auth\Validator\PasswordPwned;
use Appwrite\Auth\Validator\PasswordStrength;
use Appwrite\Auth\Validator\PersonalData;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Hooks\Hooks;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Template\Template;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Emails\Email;
use Utopia\Emails\Validator\Email as EmailValidator;
use Utopia\Locale\Locale;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Validator\FileName;
use Utopia\System\System;

class Update extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'updateEmail';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/account/email')
            ->desc('Update email')
            ->groups(['api', 'account'])
            ->label('event', 'users.[userId].update.email')
            ->label('scope', 'account')
            ->label('audits.event', 'user.update')
            ->label('audits.resource', 'user/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'account',
                name: 'updateEmail',
                description: '/docs/references/account/update-email.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_USER,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->label('abuse', [Limit::attempts(['projectId', 'userId'], 10)])
            ->param('email', '', new EmailValidator(), 'User email.')
            ->param('password', '', new Password(), 'User password. Must be at least 8 chars.')
            ->param('url', '', fn ($redirectValidator) => $redirectValidator, 'URL to redirect the user back to your app from the confirmation email sent to the new address. Required when the project\'s email change verification policy is enabled, and ignored otherwise. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API.', true, ['redirectValidator'])
            ->inject('requestTimestamp')
            ->inject('request')
            ->inject('response')
            ->inject('user')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->inject('project')
            ->inject('hooks')
            ->inject('plan')
            ->inject('proofForPassword')
            ->inject('authorization')
            ->inject('passwordsDictionary')
            ->inject('pwnedPasswords')
            ->inject('proofForToken')
            ->inject('publisherForMails')
            ->inject('locale')
            ->inject('platform')
            ->callback($this->action(...));
    }

    public function action(
        string $email,
        string $password,
        string $url,
        ?\DateTime $requestTimestamp,
        Request $request,
        Response $response,
        User $user,
        Database $dbForProject,
        Event $queueForEvents,
        Document $project,
        Hooks $hooks,
        array $plan,
        ProofsPassword $proofForPassword,
        Authorization $authorization,
        array $passwordsDictionary,
        PasswordPwned $pwnedPasswords,
        ProofsToken $proofForToken,
        MailPublisher $publisherForMails,
        Locale $locale,
        array $platform,
    ): void {
        // passwordUpdate will be empty if the user has never set a password
        $passwordUpdate = $user->getAttribute('passwordUpdate');

        $userProofForPassword = ProofsPassword::createHash($user->getAttribute('hash'), $user->getAttribute('hashOptions'));

        if (
            !empty($passwordUpdate) &&
            !$userProofForPassword->verify($password, $user->getAttribute('password'))
        ) { // Double check user password
            throw new Exception(Exception::USER_INVALID_CREDENTIALS);
        }

        $passwordPwned = null;
        if (empty($passwordUpdate)) {
            // First password for an anonymous account: apply the same policies as account creation
            $strength = new PasswordStrength($project->getAttribute('auths', [])['passwordStrength'] ?? []);
            if (!$strength->isValid($password)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `password` param: ' . $strength->getDescription());
            }

            $dictionary = new PasswordDictionary($passwordsDictionary, enabled: $project->getAttribute('auths', [])['passwordDictionary'] ?? false, denyList: $project->getAttribute('auths', [])['passwordDictionaryDenyList'] ?? []);
            if (!$dictionary->isValid($password)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `password` param: ' . $dictionary->getDescription());
            }

            if ($project->getAttribute('auths', [])['personalDataCheck'] ?? false) {
                $personalDataValidator = new PersonalData($user->getId(), $email, $user->getAttribute('name'), $user->getAttribute('phone'), denyList: $project->getAttribute('auths', [])['personalDataDenyList'] ?? []);
                if (!$personalDataValidator->isValid($password)) {
                    throw new Exception(Exception::USER_PASSWORD_PERSONAL_DATA);
                }
            }

            $pwnedPolicy = $project->getAttribute('auths', [])['passwordPwned'] ?? [];
            $passwordPwned = ($pwnedPolicy['enabled'] ?? true)
                ? !$pwnedPasswords->isValid($password)
                : null;
            if ($passwordPwned && ($pwnedPolicy['users'] ?? false)) {
                throw new Exception(Exception::USER_PASSWORD_PWNED);
            }
        }

        $hooks->trigger('passwordValidator', [$dbForProject, $project, $password, &$user, false]);

        $email = \strtolower($email);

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
            throw new Exception(Exception::GENERAL_INVALID_EMAIL);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsDisposableEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['disposableEmails'] ?? false) && $emailMetadata['emailIsDisposable']) {
            throw new Exception(Exception::USER_EMAIL_DISPOSABLE);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsCanonicalEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['canonicalEmails'] ?? false) && $emailMetadata['emailIsCanonical'] === false) {
            throw new Exception(Exception::USER_EMAIL_NOT_CANONICAL);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsFreeEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['freeEmails'] ?? false) && $emailMetadata['emailIsFree']) {
            throw new Exception(Exception::USER_EMAIL_FREE);
        }

        if ((($project->getId() === 'console') || empty($plan) || ($plan['supportsCorporateEmailValidation'] ?? false)) && ($project->getAttribute('auths', [])['corporateEmails'] ?? false) && !$emailMetadata['emailIsCorporate']) {
            throw new Exception(Exception::USER_EMAIL_NOT_CORPORATE);
        }

        if (empty($passwordUpdate)) {
            $newPassword = $proofForPassword->hash($password);
            $historyLimit = $project->getAttribute('auths', [])['passwordHistory'] ?? 0;
            $user
                ->setAttribute('password', $newPassword)
                ->setAttribute('passwordHistory', $historyLimit > 0 ? [$newPassword] : [])
                ->setAttribute('passwordPwned', $passwordPwned)
                ->setAttribute('hash', $proofForPassword->getHash()->getName())
                ->setAttribute('hashOptions', $proofForPassword->getHash()->getOptions())
                ->setAttribute('passwordUpdate', DateTime::now());
        }

        if ($project->getAttribute('auths', [])['emailChangeVerification'] ?? false) {
            $this->requestChange($email, $url, $passwordUpdate, $request, $user, $dbForProject, $authorization, $project, $platform, $locale, $proofForToken, $publisherForMails);

            // Nothing changed yet; the confirmation publishes the email update
            $queueForEvents->reset();

            $response->dynamic($user, Response::MODEL_ACCOUNT);
            return;
        }

        // Makes sure this email is not already used in another identity
        $identityWithMatchingEmail = $dbForProject->findOne('identities', [
            Query::equal('providerEmail', [$email]),
            Query::notEqual('userInternalId', $user->getSequence()),
        ]);
        if (!$identityWithMatchingEmail->isEmpty()) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST);
            /** Return a generic bad request to prevent exposing existing accounts */
        }

        $user
            ->setAttribute('email', $email)
            ->setAttribute('emailPending', '')
            ->setAttribute('emailVerification', false) // After this user needs to confirm mail again
            ->setAttribute('emailCanonical', $emailMetadata['emailCanonical'])
            ->setAttribute('emailIsCanonical', $emailMetadata['emailIsCanonical'])
            ->setAttribute('emailIsCorporate', $emailMetadata['emailIsCorporate'])
            ->setAttribute('emailIsDisposable', $emailMetadata['emailIsDisposable'])
            ->setAttribute('emailIsFree', $emailMetadata['emailIsFree'])
        ;

        $target = $authorization->skip(fn () => $dbForProject->findOne('targets', [
            Query::equal('identifier', [$email]),
        ]));

        if (!$target->isEmpty()) {
            throw new Exception(Exception::USER_TARGET_ALREADY_EXISTS);
        }

        try {
            $user = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $user, $email, $passwordUpdate) {
                $current = $authorization->skip(fn () => $dbForProject->getDocument('users', $user->getId(), forUpdate: true));
                if ($current->isEmpty()) {
                    throw new Exception(Exception::USER_NOT_FOUND);
                }

                $lockedEmail = $current->getAttribute('email');

                $user = $dbForProject->updateDocument('users', $user->getId(), $user);
                $oldTarget = \array_find($user->getAttribute('targets', []), static fn (Document $target): bool => $target->getAttribute('identifier') === $lockedEmail);

                if ($oldTarget instanceof Document && !$oldTarget->isEmpty()) {
                    $authorization->skip(fn () => $dbForProject->updateDocument('targets', $oldTarget->getId(), $oldTarget->setAttribute('identifier', $email)));
                }

                $sequence = $user->getSequence();
                if ($lockedEmail !== $email && $sequence !== '' && $sequence !== null) {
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
                }

                if (empty($passwordUpdate)) {
                    $authorization->skip(fn () => User::deleteRecoveryTokens($dbForProject, $user));
                }

                return $user;
            });
            $dbForProject->purgeCachedDocument('users', $user->getId());
        } catch (Duplicate) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST);
            /** Return a generic bad request to prevent exposing existing accounts */
        }

        $queueForEvents->setParam('userId', $user->getId());

        $response->dynamic($user, Response::MODEL_ACCOUNT);
    }

    /**
     * Keep the current address and send a confirmation link to the new one. The link applies
     * the change through the email verification confirmation. Asking for the current address
     * cancels a pending change instead.
     */
    private function requestChange(
        string $email,
        string $url,
        mixed $passwordUpdate,
        Request $request,
        User $user,
        Database $dbForProject,
        Authorization $authorization,
        Document $project,
        array $platform,
        Locale $locale,
        ProofsToken $proofForToken,
        MailPublisher $publisherForMails,
    ): void {
        // Asking for the current address cancels a pending change
        $cancel = $email === \strtolower((string) $user->getAttribute('email'));

        if (!$cancel && empty($url)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "url" is required when email change verification is enabled.');
        }

        if (!$cancel && empty(System::getEnv('_APP_SMTP_HOST'))) {
            throw new Exception(Exception::GENERAL_SMTP_DISABLED, 'SMTP Disabled');
        }

        $secret = $proofForToken->generate();
        $expire = DateTime::formatTz(DateTime::addSeconds(new \DateTime(), TOKEN_EXPIRATION_CONFIRM));

        $token = new Document([
            '$id' => Id::unique(),
            '$permissions' => [
                Permission::read(Role::user($user->getId())),
                Permission::update(Role::user($user->getId())),
                Permission::delete(Role::user($user->getId())),
            ],
            'userId' => $user->getId(),
            'userInternalId' => $user->getSequence(),
            'type' => TOKEN_TYPE_EMAIL_CHANGE,
            'secret' => $proofForToken->hash($secret), // One way hash encryption to protect DB leak
            'expire' => $expire,
            'userAgent' => $request->getUserAgent('UNKNOWN'),
            'ip' => $request->getClientIP(),
        ]);

        // Only what this request sets, so a confirmation that lands first keeps the address it applied
        $updates = new Document(['emailPending' => $cancel ? '' : $email]);
        if (empty($passwordUpdate)) {
            foreach (['password', 'passwordHistory', 'passwordPwned', 'hash', 'hashOptions', 'passwordUpdate'] as $attribute) {
                $updates->setAttribute($attribute, $user->getAttribute($attribute));
            }
        }

        $updated = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $user, $token, $updates, $cancel, $passwordUpdate) {
            $authorization->skip(fn () => $dbForProject->getDocument('users', $user->getId(), forUpdate: true));

            // Only the newest link can apply the change
            $authorization->skip(fn () => $dbForProject->deleteDocuments('tokens', [
                Query::equal('userInternalId', [$user->getSequence()]),
                Query::equal('type', [TOKEN_TYPE_EMAIL_CHANGE]),
            ]));

            if (!$cancel) {
                $authorization->skip(fn () => $dbForProject->createDocument('tokens', $token));
            }

            if (empty($passwordUpdate)) {
                $authorization->skip(fn () => User::deleteRecoveryTokens($dbForProject, $user));
            }

            return $dbForProject->updateDocument('users', $user->getId(), $updates);
        });
        $user->setAttributes($updated->getArrayCopy());
        $dbForProject->purgeCachedDocument('users', $user->getId());

        if ($cancel) {
            return;
        }

        // An address another account holds gets no link, and the answer is the same, so the caller can't tell
        $taken = !$authorization->skip(fn () => $dbForProject->findOne('users', [
            Query::equal('email', [$email]),
            Query::notEqual('$id', $user->getId()),
        ]))->isEmpty()
            || !$authorization->skip(fn () => $dbForProject->findOne('identities', [
                Query::equal('providerEmail', [$email]),
                Query::notEqual('userInternalId', $user->getSequence()),
            ]))->isEmpty()
            || !$authorization->skip(fn () => $dbForProject->findOne('targets', [
                Query::equal('identifier', [$email]),
                Query::notEqual('userInternalId', $user->getSequence()),
            ]))->isEmpty();

        if ($taken) {
            return;
        }

        $url = Template::mergeURL($url, ['userId' => $user->getId(), 'secret' => $secret, 'expire' => $expire]);

        $projectName = $project->getId() === 'console'
            ? $platform['platformName']
            : $project->getAttribute('name', '[APP-NAME]');

        $smtpBaseTemplate = $project->getAttribute('smtpBaseTemplate', 'email-base');
        if (!(new FileName())->isValid($smtpBaseTemplate)) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Invalid template path');
        }

        $body = Template::fromFile(APP_CE_CONFIG_DIR . '/locale/templates/email-inner-base.tpl')
            ->setParam('{{body}}', $locale->getText('emails.emailChange.body'), escapeHtml: false)
            ->setParam('{{hello}}', $locale->getText('emails.emailChange.hello'))
            ->setParam('{{footer}}', $locale->getText('emails.emailChange.footer'))
            ->setParam('{{thanks}}', $locale->getText('emails.emailChange.thanks'))
            ->setParam('{{buttonText}}', $locale->getText('emails.emailChange.buttonText'))
            ->setParam('{{signature}}', $locale->getText('emails.emailChange.signature'))
            ->render();

        $smtp = $project->getAttribute('smtp', []);
        $smtpConfig = [];
        if ($smtp['enabled'] ?? false) {
            $smtpConfig = [
                'host' => $smtp['host'] ?? '',
                'port' => $smtp['port'] ?? '',
                'username' => $smtp['username'] ?? '',
                'password' => $smtp['password'] ?? '',
                'secure' => $smtp['secure'] ?? '',
                'replyToEmail' => ($smtp['replyToEmail'] ?? '') ?: ($smtp['replyTo'] ?? ''), // Includes backwards compatibility
                'replyToName' => $smtp['replyToName'] ?? '',
                'senderEmail' => ($smtp['senderEmail'] ?? '') ?: System::getEnv('_APP_SYSTEM_EMAIL_ADDRESS', APP_EMAIL_TEAM),
                'senderName' => ($smtp['senderName'] ?? '') ?: System::getEnv('_APP_SYSTEM_EMAIL_NAME', APP_NAME . ' Server'),
            ];
        }

        $variables = [
            'heading' => $locale->getText('emails.emailChange.heading'),
            'direction' => $locale->getText('settings.direction'),
            'user' => $user->getAttribute('name'),
            'redirect' => $url,
            'project' => $projectName,
        ];

        if ($smtpBaseTemplate === APP_BRANDED_EMAIL_BASE_TEMPLATE) {
            $variables += [
                'accentColor' => $platform['accentColor'],
                'logoUrl' => $platform['logoUrl'],
                'twitter' => $platform['twitterUrl'],
                'discord' => $platform['discordUrl'],
                'github' => $platform['githubUrl'],
                'terms' => $platform['termsUrl'],
                'privacy' => $platform['privacyUrl'],
                'platform' => $platform['platformName'],
            ];
        }

        $publisherForMails->enqueue(new MailMessage(
            project: $project,
            recipient: $email,
            name: $user->getAttribute('name') ?? '',
            subject: $locale->getText('emails.emailChange.subject'),
            template: MAIL_TEMPLATE_EMAIL_CHANGE,
            bodyTemplate: APP_CE_CONFIG_DIR . '/locale/templates/' . $smtpBaseTemplate . '.tpl',
            body: $body,
            preview: $locale->getText('emails.emailChange.preview'),
            smtp: $smtpConfig,
            variables: $variables,
            customMailOptions: $project->getId() === 'console' ? ['senderName' => $platform['emailSenderName']] : [],
            platform: $platform,
        ));
    }
}
