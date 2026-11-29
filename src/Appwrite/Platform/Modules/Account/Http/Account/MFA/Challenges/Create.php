<?php

namespace Appwrite\Platform\Modules\Account\Http\Account\MFA\Challenges;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\MFA\Type;
use Appwrite\Auth\OTPToken;
use Appwrite\Detector\Detector;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Message\Messaging as MessagingMessage;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Messaging as MessagingPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Action;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Template\Template;
use Appwrite\Usage\Context;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Auth\Proofs\Code as ProofsCode;
use Utopia\Auth\Proofs\Token as ProofsToken;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Locale\Locale;
use Utopia\Messaging\Adapter\SMS\GEOSMS\CallingCode;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Validator\FileName;
use Utopia\System\System;
use Utopia\Validator\WhiteList;

class Create extends Action
{
    use HTTP;

    public static function getName(): string
    {
        return 'createMFAChallenge';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/account/mfa/challenges')
            ->httpAlias('/v1/account/mfa/challenge')
            ->desc('Create MFA challenge')
            ->groups(['api', 'account', 'mfa'])
            ->label('scope', 'account')
            ->label('impersonation', 'allow')
            ->label('event', 'users.[userId].challenges.[challengeId].create')
            ->label('audits.event', 'challenge.create')
            ->label('audits.resource', 'user/{response.userId}')
            ->label('audits.userId', '{response.userId}')
            ->label('sdk', [
                new Method(
                    namespace: 'account',
                    group: 'mfa',
                    name: 'createMfaChallenge',
                    description: '/docs/references/account/create-mfa-challenge.md',
                    auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                    responses: [
                        new SDKResponse(
                            code: Response::STATUS_CODE_CREATED,
                            model: Response::MODEL_MFA_CHALLENGE,
                        )
                    ],
                    contentType: ContentType::JSON,
                    deprecated: new Deprecated(
                        since: '1.8.0',
                        replaceWith: 'account.createMFAChallenge',
                    ),
                    public: false,
                ),
                new Method(
                    namespace: 'account',
                    group: 'mfa',
                    name: 'createMFAChallenge',
                    description: '/docs/references/account/create-mfa-challenge.md',
                    auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::JWT],
                    responses: [
                        new SDKResponse(
                            code: Response::STATUS_CODE_CREATED,
                            model: Response::MODEL_MFA_CHALLENGE,
                        )
                    ],
                    contentType: ContentType::JSON
                )
            ])
            ->label('abuse', [Limit::attempts(['projectId', 'url', 'userId'], 10)])
            ->param('factor', '', new WhiteList([Type::EMAIL, Type::PHONE, Type::TOTP, Type::RECOVERY_CODE, Type::CUSTOM]), 'Factor used for verification. Must be one of following: `' . Type::EMAIL . '`, `' . Type::PHONE . '`, `' . Type::TOTP . '`, `' . Type::RECOVERY_CODE . '`, `' . Type::CUSTOM . '`.', enum: new Enum(name: 'AuthenticationFactor'))
            ->inject('response')
            ->inject('dbForProject')
            ->inject('user')
            ->inject('locale')
            ->inject('project')
            ->inject('platform')
            ->inject('request')
            ->inject('queueForEvents')
            ->inject('publisherForMessaging')
            ->inject('publisherForMails')
            ->inject('usage')
            ->inject('plan')
            ->inject('proofForToken')
            ->inject('proofForCode')
            ->callback($this->action(...));
    }

    public function action(
        string $factor,
        Response $response,
        Database $dbForProject,
        Document $user,
        Locale $locale,
        Document $project,
        array $platform,
        Request $request,
        Event $queueForEvents,
        MessagingPublisher $publisherForMessaging,
        MailPublisher $publisherForMails,
        Context $usage,
        array $plan,
        ProofsToken $proofForToken,
        ProofsCode $proofForCode
    ): void {
        // The factor whitelist matches case-insensitively, so store the canonical spelling Update compares against
        if (\strtolower($factor) === \strtolower(Type::RECOVERY_CODE)) {
            $factor = Type::RECOVERY_CODE;
        }

        $mfaFactors = $project->getAttribute('auths', [])['mfaFactors'] ?? [];
        $factorEnabled = match ($factor) {
            Type::TOTP => $mfaFactors['totp'] ?? true,
            Type::EMAIL => $mfaFactors['email'] ?? true,
            Type::PHONE => $mfaFactors['phone'] ?? true,
            Type::CUSTOM => $mfaFactors['custom'] ?? false,
            default => true, // Recovery codes always remain available as a fallback
        };

        if (!$factorEnabled) {
            throw new Exception(Exception::USER_AUTH_METHOD_UNSUPPORTED, 'The requested factor is disabled by the MFA factors policy');
        }

        $expire = DateTime::addSeconds(new \DateTime(), TOKEN_EXPIRATION_CONFIRM);

        $code = $proofForCode->generate();
        $challenge = new Document([
            '$id' => Id::unique(),
            'userId' => $user->getId(),
            'userInternalId' => $user->getSequence(),
            'type' => $factor,
            'token' => $proofForToken->generate(),
            'code' => $code,
            'expire' => $expire,
            '$permissions' => [
                Permission::read(Role::user($user->getId())),
                Permission::update(Role::user($user->getId())),
                Permission::delete(Role::user($user->getId())),
            ],
        ]);

        $delivery = null;

        $projectName = $project->getAttribute('name');
        if ($project->getId() === 'console') {
            $projectName = $platform['platformName'];
        }

        // 9 levels up to project root
        $templatesPath = \dirname(__DIR__, 9) . '/app/config/locale/templates';

        switch ($factor) {
            case Type::TOTP:
                if (Type\TOTP::getVerifiedAuthenticatorFromUser($user) === null) {
                    throw new Exception(Exception::USER_AUTHENTICATOR_NOT_FOUND);
                }
                break;
            case Type::PHONE:
                if (empty(System::getEnv('_APP_SMS_PROVIDER'))) {
                    throw new Exception(Exception::GENERAL_PHONE_DISABLED, 'Phone provider not configured');
                }
                if (empty($user->getAttribute('phone'))) {
                    throw new Exception(Exception::USER_PHONE_NOT_FOUND);
                }
                if (!$user->getAttribute('phoneVerification')) {
                    throw new Exception(Exception::USER_PHONE_NOT_VERIFIED);
                }

                $message = Template::fromFile($templatesPath . '/sms-base.tpl');

                $messageContent = Template::fromString($locale->getText("sms.verification.body"));
                $messageContent
                    ->setParam('{{project}}', $projectName)
                    ->setParam('{{secret}}', $code);
                $messageContent = \strip_tags($messageContent->render());
                $message = $message->setParam('{{token}}', $messageContent);

                $message = $message->render();

                $phone = $user->getAttribute('phone');
                $delivery = new MessagingMessage(
                    type: MESSAGE_SEND_TYPE_INTERNAL,
                    project: $project,
                    message: new Document([
                        '$id' => $challenge->getId(),
                        'data' => [
                            'content' => $code,
                        ],
                    ]),
                    recipients: [$phone],
                    providerType: MESSAGE_TYPE_SMS,
                );

                $countryCode = CallingCode::fromPhoneNumber($phone);
                if (!empty($countryCode)) {
                    $usage->addMetric(str_replace('{countryCode}', $countryCode, METRIC_AUTH_METHOD_PHONE_COUNTRY_CODE), 1);
                }
                $usage->addMetric(METRIC_AUTH_METHOD_PHONE, 1);
                break;
            case Type::EMAIL:
                if (empty(System::getEnv('_APP_SMTP_HOST'))) {
                    throw new Exception(Exception::GENERAL_SMTP_DISABLED, 'SMTP disabled');
                }
                if (empty($user->getAttribute('email'))) {
                    throw new Exception(Exception::USER_EMAIL_NOT_FOUND);
                }
                if (!$user->getAttribute('emailVerification')) {
                    throw new Exception(Exception::USER_EMAIL_NOT_VERIFIED);
                }

                $subject = $locale->getText("emails.mfaChallenge.subject");
                $preview = $locale->getText("emails.mfaChallenge.preview");
                $heading = $locale->getText("emails.mfaChallenge.heading");

                $customTemplate =
                    $project->getAttribute('templates', [])['email.mfaChallenge-' . $locale->default] ??
                    $project->getAttribute('templates', [])['email.mfaChallenge-' . $locale->fallback] ?? [];
                $smtpBaseTemplate = $project->getAttribute('smtpBaseTemplate', 'email-base');

                $validator = new FileName();
                if (!$validator->isValid($smtpBaseTemplate)) {
                    throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Invalid template path');
                }

                $bodyTemplate = $templatesPath . '/' . $smtpBaseTemplate . '.tpl';

                $detector = new Detector($request->getUserAgent('UNKNOWN'));
                $agentOs = $detector->getOS();
                $agentClient = $detector->getClient();
                $agentDevice = $detector->getDevice();

                $message = Template::fromFile($templatesPath . '/email-mfa-challenge.tpl');
                $message
                    ->setParam('{{hello}}', $locale->getText("emails.mfaChallenge.hello"))
                    ->setParam('{{description}}', $locale->getText("emails.mfaChallenge.description"))
                    ->setParam('{{clientInfo}}', $locale->getText("emails.mfaChallenge.clientInfo"))
                    ->setParam('{{thanks}}', $locale->getText("emails.mfaChallenge.thanks"))
                    ->setParam('{{signature}}', $locale->getText("emails.mfaChallenge.signature"));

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

                $emailVariables = [
                    'heading' => $heading,
                    'direction' => $locale->getText('settings.direction'),
                    'user' => $user->getAttribute('name'),
                    'project' => $projectName,
                    'otp' => $code,
                    'agentDevice' => $agentDevice['deviceBrand'] ?? 'UNKNOWN',
                    'agentClient' => $agentClient['clientName'] ?? 'UNKNOWN',
                    'agentOs' => $agentOs['osName'] ?? 'UNKNOWN',
                ];

                if ($smtpBaseTemplate === APP_BRANDED_EMAIL_BASE_TEMPLATE) {
                    $emailVariables = array_merge($emailVariables, [
                        'accentColor' => $platform['accentColor'],
                        'logoUrl' => $platform['logoUrl'],
                        'twitter' => $platform['twitterUrl'],
                        'discord' => $platform['discordUrl'],
                        'github' => $platform['githubUrl'],
                        'terms' => $platform['termsUrl'],
                        'privacy' => $platform['privacyUrl'],
                        'platform' => $platform['platformName'],
                    ]);
                }

                $delivery = new MailMessage(
                    project: $project,
                    recipient: $user->getAttribute('email'),
                    subject: $subject,
                    template: MAIL_TEMPLATE_MFA_CHALLENGE,
                    bodyTemplate: $bodyTemplate,
                    body: $body,
                    preview: $preview,
                    smtp: $smtpConfig,
                    variables: $emailVariables,
                    customMailOptions: $smtpBaseTemplate === APP_BRANDED_EMAIL_BASE_TEMPLATE ? ['senderName' => $platform['emailSenderName']] : [],
                    platform: $platform,
                    headers: OTPToken::from($code, $request->getOrigin())?->toHeaders() ?? [],
                );
                break;
        }

        $address = match ($factor) {
            Type::PHONE => 'phone',
            Type::EMAIL => 'email',
            default => null,
        };

        if ($address === null) {
            $challenge = $dbForProject->createDocument('challenges', $challenge);
        } else {
            // Store and queue the code under the user lock an address update takes, so it never goes to an address that just changed
            $challenge = $dbForProject->withTransaction(function () use ($dbForProject, $user, $challenge, $address, $factor, $delivery, $publisherForMessaging, $publisherForMails) {
                $current = $dbForProject->getDocument('users', $user->getId(), forUpdate: true);
                if ($current->getAttribute($address) !== $user->getAttribute($address)) {
                    throw new Exception($factor === Type::PHONE ? Exception::USER_PHONE_NOT_FOUND : Exception::USER_EMAIL_NOT_FOUND);
                }

                $challenge = $dbForProject->createDocument('challenges', $challenge);

                if ($delivery instanceof MessagingMessage) {
                    $publisherForMessaging->enqueue($delivery);
                } elseif ($delivery instanceof MailMessage) {
                    $publisherForMails->enqueue($delivery);
                }

                return $challenge;
            });
        }

        $queueForEvents
            ->setParam('userId', $user->getId())
            ->setParam('challengeId', $challenge->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($challenge, Response::MODEL_MFA_CHALLENGE);
    }
}
