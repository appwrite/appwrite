<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\Tokens\MagicURL;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Key;
use Appwrite\Auth\MFA\Type;
use Appwrite\Detector\Detector;
use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Template\Template;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\RoleId;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Hashes\Sha;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Auth\Proofs\Phrase;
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
use Utopia\System\System;
use Utopia\Validator\Boolean;

class Create extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'createMagicURLToken';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/tokens/magic-url')
            ->httpAlias('/v1/account/sessions/magic-url')
            ->desc('Create magic URL token')
            ->groups(['api', 'account', 'auth'])
            ->label('scope', 'sessions.write')
            ->label('auth.type', 'magic-url')
            ->label('audits.event', 'session.create')
            ->label('audits.data', ['method' => 'magic-url'])
            ->label('sdk', new Method(
                namespace: 'account',
                group: 'tokens',
                name: 'createMagicURLToken',
                description: '/docs/references/account/create-token-magic-url.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_TOKEN,
                    )
                ],
                contentType: ContentType::JSON,
            ))
            ->label('abuse', [
                Limit::attempts(['projectId', 'url', 'param.email'], 60),
                Limit::attempts(['url', 'ip'], 60),
            ])
            ->param('userId', 'unique()', fn (Database $dbForProject) => new CustomId(false, $dbForProject->getMaxUidLength()), 'ID for a new account: if the email address has never been used, a new account is created with this ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars. If the address already has an account, it keeps its own ID. The link sent to the user carries tokenId and secret for createSession.', true, ['dbForProject'])
            ->param('email', '', new EmailValidator(), 'User email.')
            ->param('url', '', fn ($redirectValidator) => $redirectValidator, 'URL to redirect the user back to your app from the magic URL login. Only URLs from hostnames in your project platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API.', true, ['redirectValidator'])
            ->param('phrase', false, new Boolean(), 'Toggle for security phrase. If enabled, email will be send with a randomly generated phrase and the phrase will also be included in the response. Confirming phrases match increases the security of your authentication flow.', true)
            ->inject('request')
            ->inject('response')
            ->inject('project')
            ->inject('dbForProject')
            ->inject('locale')
            ->inject('queueForEvents')
            ->inject('publisherForMails')
            ->inject('plan')
            ->inject('proofForPassword')
            ->inject('platform')
            ->inject('authorization')
            ->inject('apiKey')
            ->inject('auditContext')
            ->inject('user')
            ->callback($this->action(...));
    }

    public function action(
        string $userId,
        string $email,
        string $url,
        bool $phrase,
        Request $request,
        Response $response,
        Document $project,
        Database $dbForProject,
        Locale $locale,
        Event $queueForEvents,
        MailPublisher $publisherForMails,
        array $plan,
        ProofsPassword $proofForPassword,
        array $platform,
        Authorization $authorization,
        ?Key $apiKey,
        AuditContext $auditContext,
        User $user,
    ): void {
        if (empty(System::getEnv('_APP_SMTP_HOST'))) {
            throw new Exception(Exception::GENERAL_SMTP_DISABLED, 'SMTP disabled');
        }


        if ($phrase === true) {
            $phrase = (new Phrase())->generate();
        }

        $userId = $userId === 'unique()' ? Id::unique() : $userId;

        $result = $dbForProject->findOne('users', [Query::equal('email', [$email])]);
        if (!$result->isEmpty()) {
            $recipient = $result;
        } else {
            $newUserId = new RoleId(false, $dbForProject->getMaxUidLength());
            if (!$newUserId->isValid($userId)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Invalid `userId` param: ' . $newUserId->getDescription());
            }

            // A signed-in account with no phone and no verified email (an anonymous account, or one whose
            // address was never proven) keeps its ID and data when it adds an email
            $anonymous = !$user->isEmpty()
                && empty($user->getAttribute('phone'))
                && (empty($user->getAttribute('email')) || !$user->getAttribute('emailVerification', false));

            $limit = $project->getAttribute('auths', [])['limit'] ?? 0;

            if ($limit !== 0 && !$anonymous) {
                $total = $dbForProject->count('users', max: APP_LIMIT_USERS);

                if ($total >= $limit) {
                    throw new Exception(Exception::USER_COUNT_EXCEEDED);
                }
            }

            // Makes sure this email is not already used in another identity
            $identityWithMatchingEmail = $dbForProject->findOne('identities', [
                Query::equal('providerEmail', [$email]),
            ]);
            if (!$identityWithMatchingEmail->isEmpty()) {
                throw new Exception(Exception::USER_EMAIL_ALREADY_EXISTS);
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

            if ($anonymous) {
                // A retry with a corrected address replaces an unverified email: that address must not
                // already be a target of another account
                $target = $authorization->skip(fn () => $dbForProject->findOne('targets', [
                    Query::equal('identifier', [$email]),
                    Query::notEqual('userInternalId', [$user->getSequence()]),
                ]));

                if (!$target->isEmpty()) {
                    throw new Exception(Exception::USER_TARGET_ALREADY_EXISTS);
                }

                try {
                    $recipient = $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $user, $email, $emailMetadata) {
                        $current = $authorization->skip(fn () => $dbForProject->getDocument('users', $user->getId(), forUpdate: true));
                        $lockedEmail = $current->getAttribute('email');

                        $recipient = $authorization->skip(fn () => $dbForProject->updateDocument('users', $user->getId(), new Document([
                            'email' => $email,
                            'emailVerification' => false,
                            ...$emailMetadata,
                            'search' => implode(' ', \array_filter(
                                [$user->getId(), $email, $user->getAttribute('name')],
                                static fn ($value) => $value !== null && $value !== ''
                            )),
                        ])));

                        $oldTarget = \array_find($current->getAttribute('targets', []), static fn (Document $target): bool => $target->getAttribute('identifier') === $lockedEmail);

                        if ($oldTarget instanceof Document && !$oldTarget->isEmpty()) {
                            $authorization->skip(fn () => $dbForProject->updateDocument('targets', $oldTarget->getId(), new Document(['identifier' => $email])));
                        } else {
                            $authorization->skip(fn () => User::reserveEmailTarget($dbForProject, $current, $email));
                        }

                        $sequence = $current->getSequence();
                        if ($lockedEmail !== $email && $sequence !== '' && $sequence !== null) {
                            // A link or code sent to the replaced address must not sign in to the account
                            // or verify the new one
                            $authorization->skip(fn () => $dbForProject->deleteDocuments('tokens', [
                                Query::equal('userInternalId', [$sequence]),
                                Query::equal('type', [
                                    TOKEN_TYPE_RECOVERY,
                                    TOKEN_TYPE_RECOVERY_OTP,
                                    TOKEN_TYPE_VERIFICATION,
                                    TOKEN_TYPE_VERIFICATION_OTP,
                                    TOKEN_TYPE_MAGIC_URL,
                                    TOKEN_TYPE_EMAIL,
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

                        return $recipient;
                    });
                } catch (Duplicate) {
                    throw new Exception(Exception::USER_ALREADY_EXISTS);
                }

                $dbForProject->purgeCachedDocument('users', $recipient->getId());
            } else {
                $recipient = new Document([
                    '$id' => $userId,
                    '$permissions' => [
                        Permission::read(Role::any()),
                        Permission::update(Role::user($userId)),
                        Permission::delete(Role::user($userId)),
                    ],
                    'email' => $email,
                    'emailVerification' => false,
                    'status' => true,
                    'password' => null,
                    'hash' => $proofForPassword->getHash()->getName(),
                    'hashOptions' => $proofForPassword->getHash()->getOptions(),
                    'passwordUpdate' => null,
                    'registration' => DateTime::now(),
                    'reset' => false,
                    'mfa' => false,
                    'prefs' => new \stdClass(),
                    'sessions' => null,
                    'tokens' => null,
                    'memberships' => null,
                    'authenticators' => null,
                    'search' => implode(' ', [$userId, $email]),
                    'accessedAt' => DateTime::now(),
                    'emailCanonical' => $emailMetadata['emailCanonical'],
                    'emailIsCanonical' => $emailMetadata['emailIsCanonical'],
                    'emailIsCorporate' => $emailMetadata['emailIsCorporate'],
                    'emailIsDisposable' => $emailMetadata['emailIsDisposable'],
                    'emailIsFree' => $emailMetadata['emailIsFree'],
                ]);

                try {
                    $recipient = $authorization->skip(fn () => $dbForProject->createDocument('users', $recipient));
                } catch (Duplicate) {
                    throw new Exception(Exception::USER_ALREADY_EXISTS);
                }
            }
        }

        $proofForToken = new ProofsToken(TOKEN_LENGTH_MAGIC_URL);
        $proofForToken->setHash(new Sha());

        $tokenSecret = $proofForToken->generate();
        $expire = DateTime::formatTz(DateTime::addSeconds(new \DateTime(), TOKEN_EXPIRATION_CONFIRM));

        $token = new Document([
            '$id' => Id::unique(),
            'userId' => $recipient->getId(),
            'userInternalId' => $recipient->getSequence(),
            'type' => TOKEN_TYPE_MAGIC_URL,
            'secret' => $proofForToken->hash($tokenSecret), // One way hash encryption to protect DB leak
            'expire' => $expire,
            'userAgent' => $request->getUserAgent('UNKNOWN'),
            'ip' => $request->getClientIP(),
        ]);

        $token->setAttribute('$permissions', [
            Permission::read(Role::user($recipient->getId())),
            Permission::update(Role::user($recipient->getId())),
            Permission::delete(Role::user($recipient->getId())),
        ]);

        $created = $authorization->skip(fn () => $dbForProject->withTransaction(function () use ($dbForProject, $recipient, $email, $token) {
            $current = $dbForProject->getDocument('users', $recipient->getId(), forUpdate: true);
            if (
                $current->isEmpty()
                || \strtolower((string) $current->getAttribute('email')) !== \strtolower($email)
            ) {
                return new Document();
            }

            return $dbForProject->createDocument('tokens', $token);
        }));

        $deliverable = !$created->isEmpty();
        if ($deliverable) {
            $token = $created;
            $dbForProject->purgeCachedDocument('users', $recipient->getId());
        } else {
            $dummyUserId = Id::unique();
            $token
                ->setAttribute('userId', $dummyUserId)
                ->setAttribute('userInternalId', Id::unique())
                ->setAttribute('$permissions', [
                    Permission::read(Role::user($dummyUserId)),
                    Permission::update(Role::user($dummyUserId)),
                    Permission::delete(Role::user($dummyUserId)),
                ]);
            $token = $authorization->skip(fn () => $dbForProject->createDocument('tokens', $token));
            $authorization->skip(fn () => $dbForProject->deleteDocument('tokens', $token->getId()));
        }

        if (empty($url)) {
            $protocol = System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https';
            $port = $request->getPort();
            $callbackBase = $platform['consoleUrl'] ?? '';
            // Only the derived console URL follows the request port; an explicit one carries its own
            if (empty(System::getEnv('_APP_CONSOLE_URL')) && $port !== '' && $port !== ($protocol === 'https' ? '443' : '80')) {
                $callbackBase .= ':' . $port;
            }
            $url = "{$callbackBase}/auth/magic-url";
        }

        $url = Template::mergeURL($url, ['userId' => $recipient->getId(), 'tokenId' => $token->getId(), 'secret' => $tokenSecret, 'expire' => $expire, 'project' => $project->getId()]);

        $subject = $locale->getText("emails.magicSession.subject");
        $preview = $locale->getText("emails.magicSession.preview");

        $customTemplate =
            $project->getAttribute('templates', [])['email.magicSession-' . $locale->default] ??
            $project->getAttribute('templates', [])['email.magicSession-' . $locale->fallback] ?? [];

        $detector = new Detector($request->getUserAgent('UNKNOWN'));
        $agentOs = $detector->getOS();
        $agentClient = $detector->getClient();
        $agentDevice = $detector->getDevice();

        $message = Template::fromFile(APP_CE_CONFIG_DIR . '/locale/templates/email-magic-url.tpl');
        $message
            ->setParam('{{hello}}', $locale->getText("emails.magicSession.hello"))
            ->setParam('{{optionButton}}', $locale->getText("emails.magicSession.optionButton"))
            ->setParam('{{buttonText}}', $locale->getText("emails.magicSession.buttonText"))
            ->setParam('{{optionUrl}}', $locale->getText("emails.magicSession.optionUrl"))
            ->setParam('{{clientInfo}}', $locale->getText($detector->isIdentified() ? 'emails.magicSession.clientInfo' : 'emails.magicSession.clientInfoUnknown'))
            ->setParam('{{thanks}}', $locale->getText("emails.magicSession.thanks"))
            ->setParam('{{signature}}', $locale->getText("emails.magicSession.signature"));

        if (!empty($phrase)) {
            $message->setParam('{{securityPhrase}}', $locale->getText("emails.magicSession.securityPhrase"));
        } else {
            $message->setParam('{{securityPhrase}}', '');
        }

        $body = $message->render();

        $smtp = $project->getAttribute('smtp', []);
        $smtpEnabled = $smtp['enabled'] ?? false;

        $senderEmail = System::getEnv('_APP_SYSTEM_EMAIL_ADDRESS', APP_EMAIL_TEAM);
        $senderName = System::getEnv('_APP_SYSTEM_EMAIL_NAME', APP_NAME . ' Server');
        $replyToEmail = '';
        $replyToName = '';
        $smtpConfig = [];

        if ($smtpEnabled) {
            if (!empty($smtp['senderEmail'])) {
                $senderEmail = $smtp['senderEmail'];
            }
            if (!empty($smtp['senderName'])) {
                $senderName = $smtp['senderName'];
            }
            // Includes backwards compatibility: fall back to legacy `replyTo` key
            $smtpReplyToEmail = $smtp['replyToEmail'] ?? $smtp['replyTo'] ?? '';
            if (!empty($smtpReplyToEmail)) {
                $replyToEmail = $smtpReplyToEmail;
            }
            if (!empty($smtp['replyToName'])) {
                $replyToName = $smtp['replyToName'];
            }

            if (!empty($customTemplate)) {
                if (!empty($customTemplate['senderEmail'])) {
                    $senderEmail = $customTemplate['senderEmail'];
                }
                if (!empty($customTemplate['senderName'])) {
                    $senderName = $customTemplate['senderName'];
                }
                // Includes backwards compatibility: fall back to legacy `replyTo` key
                $customReplyToEmail = $customTemplate['replyToEmail'] ?? $customTemplate['replyTo'] ?? '';
                if (!empty($customReplyToEmail)) {
                    $replyToEmail = $customReplyToEmail;
                }
                if (!empty($customTemplate['replyToName'])) {
                    $replyToName = $customTemplate['replyToName'];
                }

                $body = $customTemplate['message'] ?? '';
                $subject = $customTemplate['subject'] ?? $subject;
            }

            $smtpConfig = [
                'host' => $smtp['host'] ?? '',
                'port' => $smtp['port'] ?? '',
                'username' => $smtp['username'] ?? '',
                'password' => $smtp['password'] ?? '',
                'secure' => $smtp['secure'] ?? '',
                'replyToEmail' => $replyToEmail,
                'replyToName' => $replyToName,
                'senderEmail' => $senderEmail,
                'senderName' => $senderName,
            ];
        }

        $projectName = $project->getAttribute('name');
        if ($project->getId() === 'console') {
            $projectName = $platform['platformName'];
        }

        $emailVariables = [
            'direction' => $locale->getText('settings.direction'),
            // {{user}}, {{redirect}} and {{project}} are required in default and custom templates
            'user' => $recipient->getAttribute('name'),
            'project' => $projectName,
            'redirect' => $url,
            'agentDevice' => $agentDevice['deviceBrand'] ?? '',
            'agentClient' => $agentClient['clientName'],
            'agentOs' => $agentOs['osName'],
            'phrase' => !empty($phrase) ? $phrase : '',
            // TODO: remove unnecessary team variable from this email
            'team' => '',
        ];

        if ($deliverable) {
            $publisherForMails->enqueue(new MailMessage(
                project: $project,
                recipient: $email,
                subject: $subject,
                template: MAIL_TEMPLATE_MAGIC_URL,
                body: $body,
                preview: $preview,
                smtp: $smtpConfig,
                variables: $emailVariables,
                customMailOptions: $project->getId() === 'console' ? ['senderName' => $platform['emailSenderName']] : [],
                platform: $platform,
            ));
        }

        $token->setAttribute('secret', $tokenSecret);

        $queueForEvents
            ->setPayload($response->output($token, Response::MODEL_TOKEN), sensitive: ['secret']);

        $auditContext->resource = 'user/' . $recipient->getId();

        // Only an API key may learn which account the email belongs to; the emailed link carries the account's own ID
        if ($apiKey === null) {
            $token->setAttribute('userId', $userId);
        }

        if (!empty($phrase)) {
            $token->setAttribute('phrase', $phrase);
        }

        // The secret proves control of the inbox or phone; only keys that can already mint tokens through users.write may read it back.
        if ($apiKey !== null && !\in_array('users.write', $apiKey->getScopes())) {
            $token->setAttribute('secret', '');
        }

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($token, Response::MODEL_TOKEN);
    }
}
