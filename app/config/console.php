<?php

/**
 * Initializes console project document.
 */

use Appwrite\Auth\Passkey\Console as PasskeyConsole;
use Appwrite\Network\Platform;
use Utopia\Config\Config;
use Utopia\Database\Id;
use Utopia\System\System;

$console = [
    '$id' => Id::custom('console'),
    '$sequence' => Id::custom('console'),
    'name' => 'Appwrite',
    '$collection' => Id::custom('projects'),
    'description' => 'Appwrite core engine',
    'logo' => '',
    'teamId' => null,
    'webhooks' => [],
    'keys' => [],
    'platforms' => [
        [
            '$collection' => Id::custom('platforms'),
            'name' => 'Localhost',
            'type' => Platform::TYPE_WEB,
            'hostname' => 'localhost',
        ], // Current host is added on app init
    ],
    'region' => System::getEnv('_APP_REGION', 'default'),
    'legalName' => '',
    'legalCountry' => '',
    'legalState' => '',
    'legalCity' => '',
    'legalAddress' => '',
    'legalTaxId' => '',
    'auths' => [
        'membershipsUserName' => true,
        'membershipsUserEmail' => true,
        'membershipsMfa' => true,
        'membershipsUserId' => true,
        'membershipsUserPhone' => true,
        'membershipsUserAccessedAt' => true,
        'mockNumbers' => [],
        'invites' => System::getEnv('_APP_CONSOLE_INVITES', 'enabled') === 'enabled',
        'limit' => (System::getEnv('_APP_CONSOLE_WHITELIST_ROOT', 'enabled') === 'enabled') ? 1 : 0, // limit signup to 1 user
        'duration' => TOKEN_EXPIRATION_LOGIN_LONG, // 1 Year in seconds
        'sessionAlerts' => System::getEnv('_APP_CONSOLE_SESSION_ALERTS', 'disabled') === 'enabled',
        // For email configuration, false means feature is disabled; false means these emails are allowed during sign-ups
        'disposableEmails' => false,
        'canonicalEmails' => false,
        'freeEmails' => false,
        'corporateEmails' => false,
        'invalidateSessions' => true,
        // A new address must be confirmed before it replaces the current one, which needs SMTP to send the link
        'emailChangeVerification' => !empty(System::getEnv('_APP_SMTP_HOST', '')),
        // The Console has no screen to show or approve a QR code, so nobody can sign in to an admin account with one
        'qr' => false,
        // Passkey sign-in bound to the console's host; _APP_CONSOLE_PASSKEY_ORIGINS adds origins under it
        ...PasskeyConsole::getAuths(Config::getParam('platform')['consoleUrl'], System::getEnv('_APP_CONSOLE_PASSKEY_ORIGINS', '')),
    ],
    'authWhitelistEmails' => (!empty(System::getEnv('_APP_CONSOLE_WHITELIST_EMAILS', null))) ? \explode(',', System::getEnv('_APP_CONSOLE_WHITELIST_EMAILS', null)) : [],
    'authWhitelistIPs' => (!empty(System::getEnv('_APP_CONSOLE_WHITELIST_IPS', null))) ? \explode(',', System::getEnv('_APP_CONSOLE_WHITELIST_IPS', null)) : [],
    'oAuthProviders' => [
        'githubEnabled' => true,
        'githubSecret' => System::getEnv('_APP_CONSOLE_GITHUB_SECRET', ''),
        'githubAppid' => System::getEnv('_APP_CONSOLE_GITHUB_APP_ID', ''),
        'gitlabEnabled' => true,
        // Auth\OAuth2\Gitlab reads its endpoint out of a JSON-encoded secret, so
        // _APP_CONSOLE_GITLAB_ENDPOINT travels with the credential. Stays empty when
        // unconfigured so the account OAuth2 routes keep reporting the provider as disabled.
        'gitlabSecret' => empty(System::getEnv('_APP_CONSOLE_GITLAB_SECRET', '')) ? '' : \json_encode([
            'clientSecret' => System::getEnv('_APP_CONSOLE_GITLAB_SECRET', ''),
            'endpoint' => System::getEnv('_APP_CONSOLE_GITLAB_ENDPOINT', 'https://gitlab.com'),
        ]),
        'gitlabAppid' => System::getEnv('_APP_CONSOLE_GITLAB_APP_ID', ''),
        'bitbucketEnabled' => true,
        'bitbucketSecret' => System::getEnv('_APP_CONSOLE_BITBUCKET_SECRET', ''),
        'bitbucketAppid' => System::getEnv('_APP_CONSOLE_BITBUCKET_APP_ID', ''),
        'googleEnabled' => true,
        'googleSecret' => System::getEnv('_APP_CONSOLE_GOOGLE_SECRET', ''),
        'googleAppid' => System::getEnv('_APP_CONSOLE_GOOGLE_APP_ID', ''),
    ],
    'smtpBaseTemplate' => APP_BRANDED_EMAIL_BASE_TEMPLATE,
];

return $console;
