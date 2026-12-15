<?php

/**
 * List of server wide error codes and their respective messages.
 */

use Appwrite\Extend\Exception;
use Appwrite\Messaging\Status as MessageStatus;

return [
    /** General Errors */
    Exception::GENERAL_UNKNOWN => [
        'name' => Exception::GENERAL_UNKNOWN,
        'description' => 'An unknown error has occurred. Please check the logs for more information.',
        'code' => 500,
    ],
    Exception::GENERAL_MOCK => [
        'name' => Exception::GENERAL_MOCK,
        'description' => 'General errors thrown by the mock controller used for testing.',
        'code' => 400,
    ],
    Exception::GENERAL_ACCESS_FORBIDDEN => [
        'name' => Exception::GENERAL_ACCESS_FORBIDDEN,
        'description' => 'Access to this API is forbidden.',
        'code' => 401,
    ],
    Exception::GENERAL_RESOURCE_BLOCKED => [
        'name' => Exception::GENERAL_RESOURCE_BLOCKED,
        'description' => 'Access to this resource is blocked.',
        'code' => 403,
    ],
    Exception::GENERAL_UNKNOWN_ORIGIN => [
        'name' => Exception::GENERAL_UNKNOWN_ORIGIN,
        'description' => 'The request originated from an unknown origin. If you trust this domain, please list it as a trusted platform in the Appwrite console.',
        'code' => 403,
    ],
    Exception::GENERAL_API_DISABLED => [
        'name' => Exception::GENERAL_API_DISABLED,
        'description' => 'The requested API is disabled. You can enable the API from the Appwrite console.',
        'code' => 403,
    ],
    Exception::GENERAL_SERVICE_DISABLED => [
        'name' => Exception::GENERAL_SERVICE_DISABLED,
        'description' => 'The requested service is disabled. You can enable the service from the Appwrite console.',
        'code' => 403,
    ],
    Exception::GENERAL_UNAUTHORIZED_SCOPE => [
        'name' => Exception::GENERAL_UNAUTHORIZED_SCOPE,
        'description' => 'The current user or API key does not have the required scopes to access the requested resource.',
        'code' => 401,
    ],
    Exception::GENERAL_RATE_LIMIT_EXCEEDED => [
        'name' => Exception::GENERAL_RATE_LIMIT_EXCEEDED,
        'description' => 'Rate limit for the current endpoint has been exceeded. Please try again after some time.',
        'code' => 429,
    ],
    Exception::GENERAL_RESOURCE_LOCKED => [
        'name' => Exception::GENERAL_RESOURCE_LOCKED,
        'description' => 'The requested resource is currently being modified by another request. Please retry after a brief delay.',
        'code' => 409,
    ],
    Exception::GENERAL_SMTP_DISABLED => [
        'name' => Exception::GENERAL_SMTP_DISABLED,
        'description' => 'SMTP is disabled on your Appwrite instance. You can <a href="/docs/email-delivery">learn more about setting up SMTP</a> in our docs.',
        'code' => 503,
    ],
    Exception::GENERAL_PHONE_DISABLED => [
        'name' => Exception::GENERAL_PHONE_DISABLED,
        'description' => 'Phone provider is not configured. Please check the _APP_SMS_PROVIDER environment variable of your Appwrite server.',
        'code' => 503,
    ],
    Exception::GENERAL_PWNED_PASSWORDS_UNAVAILABLE => [
        'name' => Exception::GENERAL_PWNED_PASSWORDS_UNAVAILABLE,
        'description' => 'The breached password service could not be reached, so the password could not be verified. Please try again later.',
        'code' => 503,
    ],
    Exception::GENERAL_CACHE_UNAVAILABLE => [
        'name' => Exception::GENERAL_CACHE_UNAVAILABLE,
        'description' => "The cache could not confirm the request's changes, so they may or may not have been applied. Read the affected resources back before retrying.",
        'code' => 503,
    ],
    Exception::GENERAL_EMBEDDING_UNAVAILABLE => [
        'name' => Exception::GENERAL_EMBEDDING_UNAVAILABLE,
        'description' => 'The embedding service could not generate embeddings for this request. Please try again later.',
        'code' => 503,
    ],
    Exception::GENERAL_EMBEDDING_TEXT_TOO_LONG => [
        'name' => Exception::GENERAL_EMBEDDING_TEXT_TOO_LONG,
        'description' => 'A text is longer than the selected embedding model can process. Split it into smaller chunks and try again.',
        'code' => 400,
    ],
    Exception::GENERAL_ARGUMENT_INVALID => [
        'name' => Exception::GENERAL_ARGUMENT_INVALID,
        'description' => 'The request contains one or more invalid arguments. Please refer to the endpoint documentation.',
        'code' => 400,
    ],
    Exception::GENERAL_ATTRIBUTE_QUERY_LIMIT_EXCEEDED => [
        'name' => Exception::GENERAL_ATTRIBUTE_QUERY_LIMIT_EXCEEDED,
        'description' => 'Query limit exceeded for the current attribute.',
        'code' => 400,
    ],
    Exception::GENERAL_COLUMN_QUERY_LIMIT_EXCEEDED => [
        'name' => Exception::GENERAL_COLUMN_QUERY_LIMIT_EXCEEDED,
        'description' => 'Query limit exceeded for the current column.',
        'code' => 400,
    ],
    Exception::GENERAL_QUERY_INVALID => [
        'name' => Exception::GENERAL_QUERY_INVALID,
        'description' => 'The query\'s syntax is invalid. Please check the query and try again.',
        'code' => 400,
    ],
    Exception::GENERAL_ROUTE_NOT_FOUND => [
        'name' => Exception::GENERAL_ROUTE_NOT_FOUND,
        'description' => 'Route not found. Please ensure the endpoint is configured correctly and that the API route is valid for this SDK version. Refer to the API docs for more details.',
        'code' => 404,
    ],
    Exception::GENERAL_CURSOR_NOT_FOUND => [
        'name' => Exception::GENERAL_CURSOR_NOT_FOUND,
        'description' => 'The cursor is invalid. This can happen if the item represented by the cursor has been deleted.',
        'code' => 400,
    ],
    Exception::GENERAL_SERVER_ERROR => [
        'name' => Exception::GENERAL_SERVER_ERROR,
        'description' => 'An internal server error occurred.',
        'code' => 500,
    ],
    Exception::GENERAL_PROTOCOL_UNSUPPORTED => [
        'name' => Exception::GENERAL_PROTOCOL_UNSUPPORTED,
        'description' => 'The request cannot be fulfilled with the current protocol. Please check the value of the _APP_OPTIONS_FORCE_HTTPS environment variable.',
        'code' => 426,
    ],
    Exception::GENERAL_CODES_DISABLED => [
        'name' => Exception::GENERAL_CODES_DISABLED,
        'description' => 'Invitation codes are disabled on this server. Please contact the server administrator.',
        'code' => 500,
    ],
    Exception::GENERAL_USAGE_DISABLED => [
        'name' => Exception::GENERAL_USAGE_DISABLED,
        'description' => 'Usage stats are disabled. You can enable them by setting the _APP_USAGE_STATS environment variable of your Appwrite server.',
        'code' => 403,
    ],
    Exception::GENERAL_USAGE_NOT_READY => [
        'name' => Exception::GENERAL_USAGE_NOT_READY,
        'description' => 'Usage storage is not ready. Please retry after the usage schema has been initialized.',
        'code' => 503,
    ],
    Exception::GENERAL_NOT_IMPLEMENTED => [
        'name' => Exception::GENERAL_NOT_IMPLEMENTED,
        'description' => 'This method was not fully implemented yet. If you believe this is a mistake, please upgrade your Appwrite server version.',
        'code' => 405,
    ],
    Exception::GENERAL_INVALID_EMAIL => [
        'name' => Exception::GENERAL_INVALID_EMAIL,
        'description' => 'Value must be a valid email address.',
        'code' => 400,
    ],
    Exception::GENERAL_INVALID_PHONE => [
        'name' => Exception::GENERAL_INVALID_PHONE,
        'description' => 'Value must be a valid phone number. Format this number with a leading \'+\' and a country code, e.g., +16175551212.',
        'code' => 400,
    ],
    Exception::GENERAL_REGION_ACCESS_DENIED => [
        'name' => Exception::GENERAL_REGION_ACCESS_DENIED,
        'description' => 'Your location is not supported due to legal requirements.',
        'code' => 451,
    ],
    Exception::GENERAL_BAD_REQUEST => [
        'name' => Exception::GENERAL_BAD_REQUEST,
        'description' => 'There was an error processing your request. Please check the inputs and try again.',
        'code' => 400,
    ],
    Exception::GENERAL_FEATURE_UNSUPPORTED => [
        'name' => Exception::GENERAL_FEATURE_UNSUPPORTED,
        'description' => 'This feature is not supported with your current configuration.',
        'code' => 400,
    ],

    /** User Errors */
    Exception::USER_COUNT_EXCEEDED => [
        'name' => Exception::USER_COUNT_EXCEEDED,
        'description' => 'The current project has exceeded the maximum number of users. Please check your user limit in the Appwrite console.',
        'code' => 400,
    ],
    Exception::USER_CONSOLE_COUNT_EXCEEDED => [
        'name' => Exception::USER_CONSOLE_COUNT_EXCEEDED,
        'description' => 'Sign up to the console is restricted. You can contact an administrator to update console sign up restrictions by setting _APP_CONSOLE_WHITELIST_ROOT to "disabled".',
        'code' => 501,
    ],
    Exception::USER_JWT_INVALID => [
        'name' => Exception::USER_JWT_INVALID,
        'description' => 'The JWT token is invalid. Please check the value of the X-Appwrite-JWT header to ensure the correct token is being used.',
        'code' => 401,
    ],
    Exception::USER_ALREADY_EXISTS => [
        'name' => Exception::USER_ALREADY_EXISTS,
        'description' => 'A user with the same id, email, or phone already exists in this project.',
        'code' => 409,
    ],
    Exception::USER_BLOCKED => [
        'name' => Exception::USER_BLOCKED,
        'description' => 'The current user has been blocked.',
        'code' => 403,
    ],
    Exception::USER_INVALID_TOKEN => [
        'name' => Exception::USER_INVALID_TOKEN,
        'description' => 'Invalid token passed in the request.',
        'code' => 401,
    ],
    Exception::USER_PASSWORD_RESET_REQUIRED => [
        'name' => Exception::USER_PASSWORD_RESET_REQUIRED,
        'description' => 'The current user requires a password reset.',
        'code' => 412,
    ],
    Exception::USER_EMAIL_NOT_WHITELISTED => [
        'name' => Exception::USER_EMAIL_NOT_WHITELISTED,
        'description' => 'Console registration is restricted to specific emails. Contact your administrator for more information.',
        'code' => 401,
    ],
    Exception::USER_INVALID_CODE => [
        'name' => Exception::USER_INVALID_CODE,
        'description' => 'The specified code is not valid. Contact your administrator for more information.',
        'code' => 401,
    ],
    Exception::USER_IP_NOT_WHITELISTED => [
        'name' => Exception::USER_IP_NOT_WHITELISTED,
        'description' => 'Console registration is restricted to specific IPs. Contact your administrator for more information.',
        'code' => 401,
    ],
    Exception::USER_INVALID_CREDENTIALS => [
        'name' => Exception::USER_INVALID_CREDENTIALS,
        'description' => 'Invalid credentials. Please check the email and password.',
        'code' => 401,
    ],
    Exception::USER_ANONYMOUS_CONSOLE_PROHIBITED => [
        'name' => Exception::USER_ANONYMOUS_CONSOLE_PROHIBITED,
        'description' => 'Anonymous users cannot be created for the console project.',
        'code' => 401,
    ],
    Exception::USER_SESSION_ALREADY_EXISTS => [
        'name' => Exception::USER_SESSION_ALREADY_EXISTS,
        'description' => 'Creation of a session is prohibited when a session is active.',
        'code' => 401,
    ],
    Exception::USER_NOT_FOUND => [
        'name' => Exception::USER_NOT_FOUND,
        'description' => 'User with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::USER_EMAIL_NOT_FOUND => [
        'name' => Exception::USER_EMAIL_NOT_FOUND,
        'description' => 'User email could not be found.',
        'code' => 400,
    ],
    Exception::USER_EMAIL_ALREADY_EXISTS => [
        'name' => Exception::USER_EMAIL_ALREADY_EXISTS,
        'description' => 'A user with the same email already exists in the current project.',
        'code' => 409,
    ],
    Exception::USER_EMAIL_DISPOSABLE => [
        'name' => Exception::USER_EMAIL_DISPOSABLE,
        'description' => 'Disposable email addresses are not allowed. Please use a permanent email address.',
        'code' => 400,
    ],
    Exception::USER_EMAIL_FREE => [
        'name' => Exception::USER_EMAIL_FREE,
        'description' => 'Free email addresses are not allowed. Please use a business or custom-domain email address.',
        'code' => 400,
    ],
    Exception::USER_EMAIL_NOT_CANONICAL => [
        'name' => Exception::USER_EMAIL_NOT_CANONICAL,
        'description' => 'This email address must already be in its canonical form. Please remove aliases, tags, or provider-specific variations and try again.',
        'code' => 400,
    ],
    Exception::USER_EMAIL_NOT_CORPORATE => [
        'name' => Exception::USER_EMAIL_NOT_CORPORATE,
        'description' => 'Only corporate email addresses are allowed. Please use a work email address and try again.',
        'code' => 400,
    ],
    Exception::USER_PASSWORD_MISMATCH => [
        'name' => Exception::USER_PASSWORD_MISMATCH,
        'description' => 'Passwords do not match. Please check the password and confirm password.',
        'code' => 400,
    ],
    Exception::USER_PASSWORD_RECENTLY_USED => [
        'name' => Exception::USER_PASSWORD_RECENTLY_USED,
        'description' => 'The password you are trying to use is similar to your previous password. For your security, please choose a different password and try again.',
        'code' => 400,
    ],
    Exception::USER_PASSWORD_PERSONAL_DATA => [
        'name' => Exception::USER_PASSWORD_PERSONAL_DATA,
        'description' => 'The password you are trying to use contains references to your name, email, phone or userID. For your security, please choose a different password and try again.',
        'code' => 400,
    ],
    Exception::USER_PASSWORD_PWNED => [
        'name' => Exception::USER_PASSWORD_PWNED,
        'description' => 'The password you are trying to use has been exposed in a known data breach. For your security, please choose a different password and try again.',
        'code' => 400,
    ],
    Exception::USER_SESSION_NOT_FOUND => [
        'name' => Exception::USER_SESSION_NOT_FOUND,
        'description' => 'The current user session could not be found.',
        'code' => 404,
    ],
    Exception::USER_DEVICE_NOT_FOUND => [
        'name' => Exception::USER_DEVICE_NOT_FOUND,
        'description' => 'The requested account switching device could not be found. Create one with the create device endpoint first.',
        'code' => 404,
    ],
    Exception::USER_DEVICE_SESSION_NOT_FOUND => [
        'name' => Exception::USER_DEVICE_SESSION_NOT_FOUND,
        'description' => 'The requested session is not held by this account switching device.',
        'code' => 404,
    ],
    Exception::USER_IDENTITY_NOT_FOUND => [
        'name' => Exception::USER_IDENTITY_NOT_FOUND,
        'description' => 'The identity could not be found. Please sign in with OAuth provider to create identity first.',
        'code' => 404,
    ],
    Exception::USER_UNAUTHORIZED => [
        'name' => Exception::USER_UNAUTHORIZED,
        'description' => 'The current user is not authorized to perform the requested action.',
        'code' => 401,
    ],
    Exception::USER_AUTH_METHOD_UNSUPPORTED => [
        'name' => Exception::USER_AUTH_METHOD_UNSUPPORTED,
        'description' => 'The requested authentication method is either disabled or unsupported. Please check the supported authentication methods in the Appwrite console.',
        'code' => 501,
        'publish' => false,
    ],
    Exception::USER_PHONE_ALREADY_EXISTS => [
        'name' => Exception::USER_PHONE_ALREADY_EXISTS,
        'description' => 'A user with the same phone number already exists in the current project.',
        'code' => 409,
    ],
    Exception::USER_RECOVERY_CODES_ALREADY_EXISTS => [
        'name' => Exception::USER_RECOVERY_CODES_ALREADY_EXISTS,
        'description' => 'The current user already generated recovery codes and they can only be read once for security reasons.',
        'code' => 409,
    ],
    Exception::USER_AUTHENTICATOR_NOT_FOUND => [
        'name' => Exception::USER_AUTHENTICATOR_NOT_FOUND,
        'description' => 'Authenticator could not be found on the current user.',
        'code' => 404,
    ],
    Exception::USER_REAUTHENTICATION_REQUIRED => [
        'name' => Exception::USER_REAUTHENTICATION_REQUIRED,
        'description' => 'This action requires a recent sign-in. Sign in again or complete an MFA challenge, then retry.',
        'code' => 401,
    ],
    Exception::USER_PASSKEY_NOT_FOUND => [
        'name' => Exception::USER_PASSKEY_NOT_FOUND,
        'description' => 'Passkey with the requested ID could not be found on the current user.',
        'code' => 404,
    ],
    Exception::USER_PASSKEY_ALREADY_EXISTS => [
        'name' => Exception::USER_PASSKEY_ALREADY_EXISTS,
        'description' => 'This passkey is already registered in the project.',
        'code' => 409,
    ],
    Exception::USER_PASSKEY_LIMIT_EXCEEDED => [
        'name' => Exception::USER_PASSKEY_LIMIT_EXCEEDED,
        'description' => 'The maximum number of passkeys for this user has been reached. Delete an existing passkey to add a new one.',
        'code' => 400,
    ],
    Exception::USER_PASSKEY_INVALID => [
        'name' => Exception::USER_PASSKEY_INVALID,
        'description' => 'The passkey credential could not be verified. Please restart the ceremony and try again.',
        'code' => 401,
    ],
    Exception::USER_RECOVERY_CODES_NOT_FOUND => [
        'name' => Exception::USER_RECOVERY_CODES_NOT_FOUND,
        'description' => 'Recovery codes could not be found on the current user.',
        'code' => 404,
    ],
    Exception::USER_AUTHENTICATOR_ALREADY_VERIFIED => [
        'name' => Exception::USER_AUTHENTICATOR_ALREADY_VERIFIED,
        'description' => 'This authenticator is already verified on the current user.',
        'code' => 409,
    ],
    Exception::USER_AUTHENTICATOR_LAST_FACTOR => [
        'name' => Exception::USER_AUTHENTICATOR_LAST_FACTOR,
        'description' => 'This authenticator is the last verified factor of a user with MFA enabled. Disable MFA before deleting it.',
        'code' => 400,
    ],
    Exception::USER_PHONE_NOT_FOUND => [
        'name' => Exception::USER_PHONE_NOT_FOUND,
        'description' => 'The current user does not have a phone number associated with their account.',
        'code' => 400,
    ],
    Exception::USER_MISSING_ID => [
        'name' => Exception::USER_MISSING_ID,
        'description' => 'Missing ID from OAuth2 provider.',
        'code' => 400,
    ],
    Exception::USER_MORE_FACTORS_REQUIRED => [
        'name' => Exception::USER_MORE_FACTORS_REQUIRED,
        'description' => 'More factors are required to complete the sign in process.',
        'code' => 401,
    ],
    Exception::USER_CHALLENGE_REQUIRED => [
        'name' => Exception::USER_CHALLENGE_REQUIRED,
        'description' => 'A recently successful challenge is required to complete this action. A challenge is considered recent for 5 minutes.',
        'code' => 401,
    ],
    Exception::USER_OAUTH2_BAD_REQUEST => [
        'name' => Exception::USER_OAUTH2_BAD_REQUEST,
        'description' => 'OAuth2 provider rejected the bad request.',
        'code' => 400,
    ],
    Exception::USER_OAUTH2_UNAUTHORIZED => [
        'name' => Exception::USER_OAUTH2_UNAUTHORIZED,
        'description' => 'OAuth2 provider rejected the unauthorized request.',
        'code' => 401,
    ],
    Exception::USER_OAUTH2_TOKEN_INVALID => [
        'name' => Exception::USER_OAUTH2_TOKEN_INVALID,
        'description' => 'The provided ID token is invalid, expired, or failed verification.',
        'code' => 401,
    ],
    Exception::USER_OAUTH2_STATE_INVALID => [
        'name' => Exception::USER_OAUTH2_STATE_INVALID,
        'description' => 'The OAuth2 sign-in was not started from this browser, or it took too long to complete. Please start the sign-in again.',
        'code' => 401,
    ],
    Exception::USER_OAUTH2_PROVIDER_ERROR => [
        'name' => Exception::USER_OAUTH2_PROVIDER_ERROR,
        'description' => 'OAuth2 provider returned some error.',
        'code' => 424,
    ],
    Exception::USER_OAUTH2_PROVIDER_FAILURE => [
        'name' => Exception::USER_OAUTH2_PROVIDER_FAILURE,
        'description' => '%s couldn\'t complete sign-in (%s). Please try again.',
        'code' => 424,
    ],
    Exception::USER_EMAIL_NOT_VERIFIED => [
        'name' => Exception::USER_EMAIL_NOT_VERIFIED,
        'description' => 'User email is not verified',
        'code' => 400,
    ],
    Exception::USER_EMAIL_ALREADY_VERIFIED => [
        'name' => Exception::USER_EMAIL_ALREADY_VERIFIED,
        'description' => 'User email is already verified',
        'code' => 409,
    ],
    Exception::USER_PHONE_NOT_VERIFIED => [
        'name' => Exception::USER_PHONE_NOT_VERIFIED,
        'description' => 'User phone is not verified',
        'code' => 400,
    ],
    Exception::USER_PHONE_ALREADY_VERIFIED => [
        'name' => Exception::USER_PHONE_ALREADY_VERIFIED,
        'description' => 'User phone is already verified',
        'code' => 409
    ],
    Exception::USER_DELETION_PROHIBITED => [
        'name' => Exception::USER_DELETION_PROHIBITED,
        'description' => 'User deletion is not allowed for users with active memberships. Please delete all confirmed memberships before deleting the account.',
        'code' => 400
    ],
    Exception::USER_TARGET_NOT_FOUND => [
        'name' => Exception::USER_TARGET_NOT_FOUND,
        'description' => 'The target could not be found.',
        'code' => 404,
    ],
    Exception::USER_TARGET_ALREADY_EXISTS => [
        'name' => Exception::USER_TARGET_ALREADY_EXISTS,
        'description' => 'A target with the same ID already exists.',
        'code' => 409,
    ],
    Exception::USER_API_KEY_AND_SESSION_SET => [
        'name' => Exception::USER_API_KEY_AND_SESSION_SET,
        'description' => 'API key and session used in the same request. Use either `setSession` or `setKey`. Learn about which authentication method to use in the SSR docs: https://appwrite.io/docs/products/auth/server-side-rendering',
        'code' => 403,
    ],
    Exception::USER_JWT_AND_COOKIE_SET => [
        'name' => Exception::USER_JWT_AND_COOKIE_SET,
        'description' => 'JWT and cookie used in the same request. Use either `setJWT` or `setCookie`. Learn about which authentication method to use in the SSR docs: https://appwrite.io/docs/products/auth/server-side-rendering',
        'code' => 403,
    ],
    Exception::USER_JWT_CREATION_DENIED => [
        'name' => Exception::USER_JWT_CREATION_DENIED,
        'description' => 'A JWT cannot be created from a request authorized with a JWT. Authenticate with a session cookie or session header instead.',
        'code' => 403,
    ],
    Exception::USER_IMPERSONATION_READ_ONLY => [
        'name' => Exception::USER_IMPERSONATION_READ_ONLY,
        'description' => 'This account action is not allowed while impersonating a user.',
        'code' => 403,
    ],
    Exception::API_KEY_EXPIRED => [
        'name' => Exception::API_KEY_EXPIRED,
        'description' => 'The ephemeral API key has expired. Please don\'t use ephemeral API keys for more than duration of the execution.',
        'code' => 401,
    ],

    /** Teams */
    Exception::TEAM_NOT_FOUND => [
        'name' => Exception::TEAM_NOT_FOUND,
        'description' => 'Team with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::TEAM_INVITE_NOT_FOUND => [
        'name' => Exception::TEAM_INVITE_NOT_FOUND,
        'description' => 'The requested team invitation could not be found.',
        'code' => 404,
    ],
    Exception::TEAM_INVALID_SECRET => [
        'name' => Exception::TEAM_INVALID_SECRET,
        'description' => 'The team invitation secret is invalid. Please request a new invitation and try again.',
        'code' => 401,
    ],
    Exception::TEAM_MEMBERSHIP_MISMATCH => [
        'name' => Exception::TEAM_MEMBERSHIP_MISMATCH,
        'description' => 'The membership ID does not belong to the team ID.',
        'code' => 404,
    ],
    Exception::TEAM_INVITE_MISMATCH => [
        'name' => Exception::TEAM_INVITE_MISMATCH,
        'description' => 'The invite does not belong to the current user.',
        'code' => 401,
    ],
    Exception::TEAM_ALREADY_EXISTS => [
        'name' => Exception::TEAM_ALREADY_EXISTS,
        'description' => 'Team with requested ID already exists. Please choose a different ID and try again.',
        'code' => 409,
    ],

    /** Console */
    Exception::RESOURCE_ALREADY_EXISTS => [
        'name' => Exception::RESOURCE_ALREADY_EXISTS,
        'description' => 'Resource with the requested ID already exists. Please choose a different ID and try again.',
        'code' => 409,
    ],

    /** Membership */
    Exception::MEMBERSHIP_NOT_FOUND => [
        'name' => Exception::MEMBERSHIP_NOT_FOUND,
        'description' => 'Membership with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::MEMBERSHIP_ALREADY_EXISTS => [
        'name' => Exception::MEMBERSHIP_ALREADY_EXISTS,
        'description' => 'Membership with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::MEMBERSHIP_ALREADY_CONFIRMED => [
        'name' => Exception::MEMBERSHIP_ALREADY_CONFIRMED,
        'description' => 'Membership is already confirmed.',
        'code' => 409,
    ],
    Exception::MEMBERSHIP_DELETION_PROHIBITED => [
        'name' => Exception::MEMBERSHIP_DELETION_PROHIBITED,
        'description' => 'Membership deletion is prohibited.',
        'code' => 400,
    ],
    Exception::MEMBERSHIP_DOWNGRADE_PROHIBITED => [
        'name' => Exception::MEMBERSHIP_DOWNGRADE_PROHIBITED,
        'description' => 'Membership role downgrade is prohibited.',
        'code' => 400,
    ],

    /** Avatars */
    Exception::AVATAR_SET_NOT_FOUND => [
        'name' => Exception::AVATAR_SET_NOT_FOUND,
        'description' => 'The requested avatar set could not be found.',
        'code' => 404
    ],
    Exception::AVATAR_NOT_FOUND => [
        'name' => Exception::AVATAR_NOT_FOUND,
        'description' => 'The request avatar could not be found.',
        'code' => 404,
    ],
    Exception::AVATAR_IMAGE_NOT_FOUND => [
        'name' => Exception::AVATAR_IMAGE_NOT_FOUND,
        'description' => 'The requested image was not found at the URL.',
        'code' => 404,
    ],
    Exception::AVATAR_REMOTE_URL_FAILED => [
        'name' => Exception::AVATAR_REMOTE_URL_FAILED,
        'description' => 'Failed to fetch favicon from the requested URL.',
        'code' => 404,
    ],
    Exception::AVATAR_ICON_NOT_FOUND => [
        'name' => Exception::AVATAR_ICON_NOT_FOUND,
        'description' => 'The requested favicon could not be found.',
        'code' => 404,
    ],
    Exception::AVATAR_SVG_SANITIZATION_FAILED => [
        'name' => Exception::AVATAR_SVG_SANITIZATION_FAILED,
        'description' => 'SVG sanitization failed.',
        'code' => 400,
    ],

    /** Storage */
    Exception::STORAGE_FILE_ALREADY_EXISTS => [
        'name' => Exception::STORAGE_FILE_ALREADY_EXISTS,
        'description' => 'A storage file with the requested ID already exists.',
        'code' => 409,
    ],
    Exception::STORAGE_FILE_NOT_FOUND => [
        'name' => Exception::STORAGE_FILE_NOT_FOUND,
        'description' => 'The requested file could not be found.',
        'code' => 404,
    ],
    Exception::STORAGE_DEVICE_NOT_FOUND => [
        'name' => Exception::STORAGE_DEVICE_NOT_FOUND,
        'description' => 'The requested storage device could not be found.',
        'code' => 400,
    ],
    Exception::STORAGE_FILE_EMPTY => [
        'name' => Exception::STORAGE_FILE_EMPTY,
        'description' => 'Empty file passed to the endpoint.',
        'code' => 400,
    ],
    Exception::STORAGE_FILE_TYPE_UNSUPPORTED => [
        'name' => Exception::STORAGE_FILE_TYPE_UNSUPPORTED,
        'description' => 'The given file extension is not supported.',
        'code' => 400,
    ],
    Exception::STORAGE_IMAGE_RESOLUTION_EXCEEDED => [
        'name' => Exception::STORAGE_IMAGE_RESOLUTION_EXCEEDED,
        'description' => 'The image resolution exceeds the maximum allowed for processing.',
        'code' => 400,
    ],
    Exception::STORAGE_INVALID_FILE_SIZE => [
        'name' => Exception::STORAGE_INVALID_FILE_SIZE,
        'description' => 'The file size is either not valid or exceeds the maximum allowed size. Please check the file or the value of the _APP_STORAGE_LIMIT environment variable.',
        'code' => 400,
    ],
    Exception::STORAGE_INVALID_FILE => [
        'name' => Exception::STORAGE_INVALID_FILE,
        'description' => 'The uploaded file is invalid. Please check the file and try again.',
        'code' => 403,
    ],
    Exception::STORAGE_BUCKET_ALREADY_EXISTS => [
        'name' => Exception::STORAGE_BUCKET_ALREADY_EXISTS,
        'description' => 'A storage bucket with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::STORAGE_BUCKET_NOT_FOUND => [
        'name' => Exception::STORAGE_BUCKET_NOT_FOUND,
        'description' => 'Storage bucket with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::STORAGE_INVALID_CONTENT_RANGE => [
        'name' => Exception::STORAGE_INVALID_CONTENT_RANGE,
        'description' => 'The content range is invalid. Please check the value of the Content-Range header.',
        'code' => 400,
    ],
    Exception::STORAGE_INVALID_RANGE => [
        'name' => Exception::STORAGE_INVALID_RANGE,
        'description' => 'The requested range is not satisfiable. Please check the value of the Range header.',
        'code' => 416,
    ],
    Exception::STORAGE_INVALID_APPWRITE_ID => [
        'name' => Exception::STORAGE_INVALID_APPWRITE_ID,
        'description' => 'The value for x-appwrite-id header is invalid. Please check the value of the x-appwrite-id header is a valid id and not unique().',
        'code' => 400,
    ],
    Exception::STORAGE_FILE_NOT_PUBLIC => [
        'name' => Exception::STORAGE_FILE_NOT_PUBLIC,
        'description' => 'The requested file is not publicly readable.',
        'code' => 403,
    ],
    Exception::STORAGE_BUCKET_TRANSFORMATIONS_DISABLED => [
        'name' => Exception::STORAGE_BUCKET_TRANSFORMATIONS_DISABLED,
        'description' => 'Image transformations are disabled for the requested bucket.',
        'code' => 403,
    ],

    /** Tokens */
    Exception::TOKEN_NOT_FOUND => [
        'name' => Exception::TOKEN_NOT_FOUND,
        'description' => 'The requested file token could not be found.',
        'code' => 404,
    ],
    Exception::TOKEN_EXPIRED => [
        'name' => Exception::TOKEN_EXPIRED,
        'description' => 'The requested file token has expired.',
        'code' => 401,
    ],
    Exception::TOKEN_RESOURCE_TYPE_INVALID => [
        'name' => Exception::TOKEN_RESOURCE_TYPE_INVALID,
        'description' => 'The resource type for the token is invalid.',
        'code' => 400,
    ],

    /** VCS */
    Exception::INSTALLATION_NOT_FOUND => [
        'name' => Exception::INSTALLATION_NOT_FOUND,
        'description' => 'Installation with the requested ID could not be found. Check to see if the ID is correct, or create the installation.',
        'code' => 404,
    ],
    Exception::PROVIDER_REPOSITORY_NOT_FOUND => [
        'name' => Exception::PROVIDER_REPOSITORY_NOT_FOUND,
        'description' => 'VCS (Version Control System) repository with the requested ID could not be found. Check to see if the ID is correct, and if the installation you provided still has access to it.',
        'code' => 404,
    ],
    Exception::REPOSITORY_NOT_FOUND => [
        'name' => Exception::REPOSITORY_NOT_FOUND,
        'description' => 'Repository with the requested ID could not be found. Check to see if the ID is correct, or create the repository.',
        'code' => 404,
    ],
    Exception::PROVIDER_CONTRIBUTION_CONFLICT => [
        'name' => Exception::PROVIDER_CONTRIBUTION_CONFLICT,
        'description' => 'External contribution is already authorized.',
        'code' => 409,
    ],
    Exception::GENERAL_PROVIDER_FAILURE => [
        'name' => Exception::GENERAL_PROVIDER_FAILURE,
        'description' => 'VCS (Version Control System) provider failed to process the request. We believe this is an error with the VCS provider. Try again, or contact support for more information.',
        'code' => 400,
    ],

    /** Functions  */
    Exception::FUNCTION_NOT_FOUND => [
        'name' => Exception::FUNCTION_NOT_FOUND,
        'description' => 'Function with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::FUNCTION_RUNTIME_UNSUPPORTED => [
        'name' => Exception::FUNCTION_RUNTIME_UNSUPPORTED,
        'description' => 'The requested runtime is either inactive or unsupported. Please check the value of the _APP_FUNCTIONS_RUNTIMES environment variable.',
        'code' => 404,
    ],
    Exception::FUNCTION_ALREADY_EXISTS => [
        'name' => Exception::FUNCTION_ALREADY_EXISTS,
        'description' => 'Function with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::FUNCTION_ENTRYPOINT_MISSING => [
        'name' => Exception::FUNCTION_ENTRYPOINT_MISSING,
        'description' => 'Entrypoint for your Appwrite Function is missing. Please specify it when making deployment or update the entrypoint under your function\'s "Settings" > "Configuration" > "Entrypoint".',
        'code' => 404,
    ],
    Exception::FUNCTION_SYNCHRONOUS_TIMEOUT => [
        'name' => Exception::FUNCTION_SYNCHRONOUS_TIMEOUT,
        'description' => 'Synchronous function execution timed out. Use asynchronous execution instead, or ensure the execution duration doesn\'t exceed 30 seconds.',
        'code' => 408,
    ],
    Exception::FUNCTION_ASYNCHRONOUS_TIMEOUT => [
        'name' => Exception::FUNCTION_ASYNCHRONOUS_TIMEOUT,
        'description' => 'Asynchronous function execution timed out. Ensure the execution duration doesn\'t exceed the configured function timeout.',
        'code' => 408,
    ],
    Exception::FUNCTION_TEMPLATE_NOT_FOUND => [
        'name' => Exception::FUNCTION_TEMPLATE_NOT_FOUND,
        'description' => 'Function Template with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::FUNCTION_RUNTIME_NOT_DETECTED => [
        'name' => Exception::FUNCTION_RUNTIME_NOT_DETECTED,
        'description' => 'Function runtime could not be detected.',
        'code' => 400,
    ],
    Exception::FUNCTION_EXECUTE_PERMISSION_MISSING => [
        'name' => Exception::FUNCTION_EXECUTE_PERMISSION_MISSING,
        'description' => 'To execute function using domain, execute permissions must include "any" or "guests".',
        'code' => 401,
    ],

    /** Sites */
    Exception::SITE_NOT_FOUND => [
        'name' => Exception::SITE_NOT_FOUND,
        'description' => 'Site with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::SITE_ALREADY_EXISTS => [
        'name' => Exception::SITE_ALREADY_EXISTS,
        'description' => 'Site with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::SITE_TEMPLATE_NOT_FOUND => [
        'name' => Exception::SITE_TEMPLATE_NOT_FOUND,
        'description' => 'Site Template with the requested ID could not be found.',
        'code' => 404,
    ],

    /** Builds  */
    Exception::BUILD_NOT_FOUND => [
        'name' => Exception::BUILD_NOT_FOUND,
        'description' => 'Build with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::BUILD_NOT_READY => [
        'name' => Exception::BUILD_NOT_READY,
        'description' => 'Build with the requested ID is building and not ready for execution.',
        'code' => 400,
    ],
    Exception::BUILD_IN_PROGRESS => [
        'name' => Exception::BUILD_IN_PROGRESS,
        'description' => 'Build with the requested ID is already in progress. Please wait before you can retry.',
        'code' => 400,
    ],
    Exception::BUILD_ALREADY_COMPLETED => [
        'name' => Exception::BUILD_ALREADY_COMPLETED,
        'description' => 'Build with the requested ID is already completed and cannot be canceled.',
        'code' => 400,
    ],
    Exception::BUILD_CANCELED => [
        'name' => Exception::BUILD_CANCELED,
        'description' => 'Build with the requested ID has been canceled.',
        'code' => 400,
    ],
    Exception::BUILD_FAILED => [
        'name' => Exception::BUILD_FAILED,
        'description' => 'Build with the requested ID failed. Please check the logs for more information.',
        'code' => 400,
    ],
    Exception::BUILD_TIMEOUT => [
        'name' => Exception::BUILD_TIMEOUT,
        'description' => 'Build timed out. Increase the build timeout via the `_APP_COMPUTE_BUILD_TIMEOUT` environment variable, or simplify the build to complete within the limit.',
        'code' => 408,
    ],

    /** Deployments */
    Exception::DEPLOYMENT_NOT_FOUND => [
        'name' => Exception::DEPLOYMENT_NOT_FOUND,
        'description' => 'Deployment with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DEPLOYMENT_INVALID_FILE_SIZE => [
        'name' => Exception::DEPLOYMENT_INVALID_FILE_SIZE,
        'description' => 'The deployment file size is either not valid or exceeds the maximum allowed size. Please check the file or the value of the _APP_COMPUTE_SIZE_LIMIT environment variable.',
        'code' => 400,
    ],

    /** Executions */
    Exception::EXECUTION_NOT_FOUND => [
        'name' => Exception::EXECUTION_NOT_FOUND,
        'description' => 'Execution with the requested ID could not be found.',
        'code' => 404,
    ],

    Exception::EXECUTION_IN_PROGRESS => [
        'name' => Exception::EXECUTION_IN_PROGRESS,
        'description' => 'Can\'t delete ongoing execution. Please wait for execution to finish before deleting it.',
        'code' => 400,
    ],

    /** Logs */
    Exception::LOG_NOT_FOUND => [
        'name' => Exception::LOG_NOT_FOUND,
        'description' => 'Log with the requested ID could not be found.',
        'code' => 404,
    ],

    /** Presence */
    Exception::PRESENCE_NOT_FOUND => [
        'name' => Exception::PRESENCE_NOT_FOUND,
        'description' => 'Presence with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::PRESENCE_ALREADY_EXISTS => [
        'name' => Exception::PRESENCE_ALREADY_EXISTS,
        'description' => 'Presence with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],

    /** Databases */
    Exception::DATABASE_NOT_FOUND => [
        'name' => Exception::DATABASE_NOT_FOUND,
        'description' => 'Database with the requested ID \'%s\' could not be found.',
        'code' => 404
    ],
    Exception::DATABASE_ALREADY_EXISTS => [
        'name' => Exception::DATABASE_ALREADY_EXISTS,
        'description' => 'Database with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409
    ],
    Exception::DATABASE_TIMEOUT => [
        'name' => Exception::DATABASE_TIMEOUT,
        'description' => 'Database timed out. Try adjusting your queries or adding an index.',
        'code' => 408
    ],
    Exception::DATABASE_QUERY_ORDER_NULL => [
        'name' => Exception::DATABASE_QUERY_ORDER_NULL,
        'description' => 'The order attribute/column had a null value. Cursor pagination requires all documents/rows order attribute/column values are non-null.',
        'code' => 400,
    ],
    Exception::DATABASE_QUERY_OUT_OF_RANGE => [
        'name' => Exception::DATABASE_QUERY_OUT_OF_RANGE,
        'description' => 'The query computed a value outside the range the database can represent. Try narrowing the query or aggregating a different attribute/column.',
        'code' => 400,
    ],

    /** Collections */
    Exception::COLLECTION_NOT_FOUND => [
        'name' => Exception::COLLECTION_NOT_FOUND,
        'description' => 'Collection with the requested ID \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::COLLECTION_ALREADY_EXISTS => [
        'name' => Exception::COLLECTION_ALREADY_EXISTS,
        'description' => 'A collection with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],

    /** Tables */
    Exception::TABLE_NOT_FOUND => [
        'name' => Exception::TABLE_NOT_FOUND,
        'description' => 'Table with the requested ID \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::TABLE_ALREADY_EXISTS => [
        'name' => Exception::TABLE_ALREADY_EXISTS,
        'description' => 'A table with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],

    /** Documents */
    Exception::DOCUMENT_NOT_FOUND => [
        'name' => Exception::DOCUMENT_NOT_FOUND,
        'description' => 'Document with the requested ID \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::DOCUMENT_INVALID_STRUCTURE => [
        'name' => Exception::DOCUMENT_INVALID_STRUCTURE,
        'description' => 'The document structure is invalid. Please ensure the attributes match the collection definition.',
        'code' => 400,
    ],
    Exception::DOCUMENT_MISSING_DATA => [
        'name' => Exception::DOCUMENT_MISSING_DATA,
        'description' => 'The document data is missing. Try again with document data populated',
        'code' => 400,
    ],
    Exception::DOCUMENT_MISSING_PAYLOAD => [
        'name' => Exception::DOCUMENT_MISSING_PAYLOAD,
        'description' => 'The document data and permissions are missing. You must provide either document data or permissions to be updated.',
        'code' => 400,
    ],
    Exception::DOCUMENT_ALREADY_EXISTS => [
        'name' => Exception::DOCUMENT_ALREADY_EXISTS,
        'description' => 'Document with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::DOCUMENT_UNIQUE_CONSTRAINT_VIOLATION => [
        'name' => Exception::DOCUMENT_UNIQUE_CONSTRAINT_VIOLATION,
        'description' => 'Document violates a unique attribute constraint. Try again with different value(s).',
        'code' => 409,
    ],
    Exception::DOCUMENT_UPDATE_CONFLICT => [
        'name' => Exception::DOCUMENT_UPDATE_CONFLICT,
        'description' => 'Remote document is newer than local.',
        'code' => 409,
    ],
    Exception::DOCUMENT_DELETE_RESTRICTED => [
        'name' => Exception::DOCUMENT_DELETE_RESTRICTED,
        'description' => 'Document cannot be deleted because it is referenced by another document.',
        'code' => 403,
    ],

    /** Rows */
    Exception::ROW_NOT_FOUND => [
        'name' => Exception::ROW_NOT_FOUND,
        'description' => 'Row with the requested ID \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::ROW_INVALID_STRUCTURE => [
        'name' => Exception::ROW_INVALID_STRUCTURE,
        'description' => 'The row structure is invalid. Please ensure the columns match the table definition.',
        'code' => 400,
    ],
    Exception::ROW_MISSING_DATA => [
        'name' => Exception::ROW_MISSING_DATA,
        'description' => 'The row data is missing. Try again with row data populated.',
        'code' => 400,
    ],
    Exception::ROW_MISSING_PAYLOAD => [
        'name' => Exception::ROW_MISSING_PAYLOAD,
        'description' => 'The row data and permissions are missing. You must provide either row data or permissions to be updated.',
        'code' => 400,
    ],
    Exception::ROW_ALREADY_EXISTS => [
        'name' => Exception::ROW_ALREADY_EXISTS,
        'description' => 'Row with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::ROW_UNIQUE_CONSTRAINT_VIOLATION => [
        'name' => Exception::ROW_UNIQUE_CONSTRAINT_VIOLATION,
        'description' => 'Row violates a unique column constraint. Try again with different value(s).',
        'code' => 409,
    ],
    Exception::ROW_UPDATE_CONFLICT => [
        'name' => Exception::ROW_UPDATE_CONFLICT,
        'description' => 'Remote row is newer than local.',
        'code' => 409,
    ],
    Exception::ROW_DELETE_RESTRICTED => [
        'name' => Exception::ROW_DELETE_RESTRICTED,
        'description' => 'Row cannot be deleted because it is referenced by another row.',
        'code' => 403,
    ],

    /** Attributes */
    Exception::ATTRIBUTE_NOT_FOUND => [
        'name' => Exception::ATTRIBUTE_NOT_FOUND,
        'description' => 'Attribute with the requested key \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::ATTRIBUTE_UNKNOWN => [
        'name' => Exception::ATTRIBUTE_UNKNOWN,
        'description' => 'The attribute \'%s\' required for the index could not be found. Please confirm all your attributes are in the available state.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_NOT_AVAILABLE => [
        'name' => Exception::ATTRIBUTE_NOT_AVAILABLE,
        'description' => 'The requested attribute \'%s\' is not yet available. Please try again later.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_FORMAT_UNSUPPORTED => [
        'name' => Exception::ATTRIBUTE_FORMAT_UNSUPPORTED,
        'description' => 'The requested attribute format is not supported.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_DEFAULT_UNSUPPORTED => [
        'name' => Exception::ATTRIBUTE_DEFAULT_UNSUPPORTED,
        'description' => 'Default values cannot be set for array or required attributes.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_ALREADY_EXISTS => [
        'name' => Exception::ATTRIBUTE_ALREADY_EXISTS,
        'description' => 'Attribute with the requested key \'%s\' already exists. Attribute keys must be unique, try again with a different key.',
        'code' => 409,
    ],
    Exception::ATTRIBUTE_LIMIT_EXCEEDED => [
        'name' => Exception::ATTRIBUTE_LIMIT_EXCEEDED,
        'description' => 'The maximum number or size of attributes for collection \'%s\' has been reached.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_VALUE_INVALID => [
        'name' => Exception::ATTRIBUTE_VALUE_INVALID,
        'description' => 'The attribute value is invalid. Please check the type, range and value of the attribute.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_TYPE_INVALID => [
        'name' => Exception::ATTRIBUTE_TYPE_INVALID,
        'description' => 'The attribute \'%s\' type is invalid.',
        'code' => 400,
    ],
    Exception::ATTRIBUTE_INVALID_RESIZE => [
        'name' => Exception::ATTRIBUTE_INVALID_RESIZE,
        'description' => 'Existing data is too large for new size, truncate your existing data then try again.',
        'code' => 400,
    ],

    Exception::ATTRIBUTE_TYPE_NOT_SUPPORTED => [
        'name' => Exception::ATTRIBUTE_TYPE_NOT_SUPPORTED,
        'description' => 'Attribute type \'%s\' is not supported.',
        'code' => 400,
    ],

    /** Exists for both Attributes & Columns */
    Exception::RELATIONSHIP_VALUE_INVALID => [
        'name' => Exception::RELATIONSHIP_VALUE_INVALID,
        'description' => 'The relationship value is invalid.',
        'code' => 400,
    ],

    /** Columns */
    Exception::COLUMN_NOT_FOUND => [
        'name' => Exception::COLUMN_NOT_FOUND,
        'description' => 'Column with the requested key \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::COLUMN_UNKNOWN => [
        'name' => Exception::COLUMN_UNKNOWN,
        'description' => 'The column \'%s\' required for the index could not be found. Please confirm all your columns are in the available state.',
        'code' => 400,
    ],
    Exception::COLUMN_NOT_AVAILABLE => [
        'name' => Exception::COLUMN_NOT_AVAILABLE,
        'description' => 'The requested column \'%s\' is not yet available. Please try again later.',
        'code' => 400,
    ],
    Exception::COLUMN_FORMAT_UNSUPPORTED => [
        'name' => Exception::COLUMN_FORMAT_UNSUPPORTED,
        'description' => 'The requested column format is not supported.',
        'code' => 400,
    ],
    Exception::COLUMN_DEFAULT_UNSUPPORTED => [
        'name' => Exception::COLUMN_DEFAULT_UNSUPPORTED,
        'description' => 'Default values cannot be set for array or required columns.',
        'code' => 400,
    ],
    Exception::COLUMN_ALREADY_EXISTS => [
        'name' => Exception::COLUMN_ALREADY_EXISTS,
        'description' => 'Column with the requested key \'%s\' already exists. Column keys must be unique, try again with a different key.',
        'code' => 409,
    ],
    Exception::COLUMN_LIMIT_EXCEEDED => [
        'name' => Exception::COLUMN_LIMIT_EXCEEDED,
        'description' => 'The maximum number or size of columns for table \'%s\' has been reached.',
        'code' => 400,
    ],
    Exception::COLUMN_VALUE_INVALID => [
        'name' => Exception::COLUMN_VALUE_INVALID,
        'description' => 'The column value is invalid. Please check the type, range and value of the column.',
        'code' => 400,
    ],
    Exception::COLUMN_TYPE_INVALID => [
        'name' => Exception::COLUMN_TYPE_INVALID,
        'description' => 'The column \'%s\' type is invalid.',
        'code' => 400,
    ],
    Exception::COLUMN_INVALID_RESIZE => [
        'name' => Exception::COLUMN_INVALID_RESIZE,
        'description' => "Existing data is too large for new size, truncate your existing data then try again.",
        'code' => 400,
    ],
    Exception::COLUMN_TYPE_NOT_SUPPORTED => [
        'name' => Exception::COLUMN_TYPE_NOT_SUPPORTED,
        'description' => 'Column type \'%s\' is not supported.',
        'code' => 400,
    ],

    /** Indexes */
    Exception::INDEX_NOT_FOUND => [
        'name' => Exception::INDEX_NOT_FOUND,
        'description' => 'Index with the requested key \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::INDEX_LIMIT_EXCEEDED => [
        'name' => Exception::INDEX_LIMIT_EXCEEDED,
        'description' => 'The maximum number of indexes for collection \'%s\' has been reached.',
        'code' => 400,
    ],
    Exception::INDEX_ALREADY_EXISTS => [
        'name' => Exception::INDEX_ALREADY_EXISTS,
        'description' => 'Index with the requested key \'%s\' already exists. Try again with a different key.',
        'code' => 409,
    ],
    Exception::INDEX_INVALID => [
        'name' => Exception::INDEX_INVALID,
        'description' => 'Index invalid.',
        'code' => 400,
    ],
    Exception::INDEX_DEPENDENCY => [
        'name' => Exception::INDEX_DEPENDENCY,
        'description' => 'Attribute \'%s\' cannot be renamed or deleted. Please remove the associated index first.',
        'code' => 409,
    ],

    /** Column Indexes, same as Indexes but with different type */
    Exception::COLUMN_INDEX_NOT_FOUND => [
        'name' => Exception::COLUMN_INDEX_NOT_FOUND,
        'description' => 'Index with the requested key \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::COLUMN_INDEX_LIMIT_EXCEEDED => [
        'name' => Exception::COLUMN_INDEX_LIMIT_EXCEEDED,
        'description' => 'The maximum number of indexes for table \'%s\' has been reached.',
        'code' => 400,
    ],
    Exception::COLUMN_INDEX_ALREADY_EXISTS => [
        'name' => Exception::COLUMN_INDEX_ALREADY_EXISTS,
        'description' => 'Index with the requested key \'%s\' already exists. Try again with a different key.',
        'code' => 409,
    ],
    Exception::COLUMN_INDEX_INVALID => [
        'name' => Exception::COLUMN_INDEX_INVALID,
        'description' => 'Index invalid.',
        'code' => 400,
    ],
    Exception::COLUMN_INDEX_DEPENDENCY => [
        'name' => Exception::COLUMN_INDEX_DEPENDENCY,
        'description' => 'Column \'%s\' cannot be renamed or deleted. Please remove the associated index first.',
        'code' => 409,
    ],

    /** Transactions */
    Exception::TRANSACTION_NOT_FOUND => [
        'name' => Exception::TRANSACTION_NOT_FOUND,
        'description' => 'Transaction with the requested ID \'%s\' could not be found.',
        'code' => 404,
    ],
    Exception::TRANSACTION_ALREADY_EXISTS => [
        'name' => Exception::TRANSACTION_ALREADY_EXISTS,
        'description' => 'Transaction with the requested ID \'%s\' already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::TRANSACTION_INVALID => [
        'name' => Exception::TRANSACTION_INVALID,
        'description' => 'The transaction is invalid. Please check the transaction state and try again.',
        'code' => 400,
    ],
    Exception::TRANSACTION_FAILED => [
        'name' => Exception::TRANSACTION_FAILED,
        'description' => 'The transaction has errored. Please check the transaction data and try again.',
        'code' => 400,
    ],
    Exception::TRANSACTION_EXPIRED => [
        'name' => Exception::TRANSACTION_EXPIRED,
        'description' => 'The transaction has expired. Please create a new transaction and try again.',
        'code' => 410,
    ],
    Exception::TRANSACTION_CONFLICT => [
        'name' => Exception::TRANSACTION_CONFLICT,
        'description' => 'The transaction has a conflict. Please resolve the conflict and try again.',
        'code' => 409,
    ],
    Exception::TRANSACTION_LIMIT_EXCEEDED => [
        'name' => Exception::TRANSACTION_LIMIT_EXCEEDED,
        'description' => 'The maximum number of operations per transaction has been exceeded.',
        'code' => 400,
    ],
    Exception::TRANSACTION_NOT_READY => [
        'name' => Exception::TRANSACTION_NOT_READY,
        'description' => 'The transaction is not ready yet. Please try again later.',
        'code' => 400,
    ],

    /** Project Errors */
    Exception::PROJECT_NOT_FOUND => [
        'name' => Exception::PROJECT_NOT_FOUND,
        'description' => 'Project with the requested ID could not be found. Please check the value of the X-Appwrite-Project header to ensure the correct project ID is being used.',
        'code' => 404,
    ],
    Exception::TRANSFER_NOT_FOUND => [
        'name' => Exception::TRANSFER_NOT_FOUND,
        'description' => 'Transfer with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::TRANSFER_INVALID_SECRET => [
        'name' => Exception::TRANSFER_INVALID_SECRET,
        'description' => 'The transfer secret is invalid. Please ask the sender for a new transfer link.',
        'code' => 401,
    ],
    Exception::TRANSFER_EXPIRED => [
        'name' => Exception::TRANSFER_EXPIRED,
        'description' => 'The transfer has expired. Please ask the sender for a new transfer link.',
        'code' => 410,
    ],
    Exception::TRANSFER_RECIPIENT_MISMATCH => [
        'name' => Exception::TRANSFER_RECIPIENT_MISMATCH,
        'description' => 'The transfer can only be claimed by its recipient.',
        'code' => 403,
    ],
    Exception::TRANSFER_ALREADY_OWNED => [
        'name' => Exception::TRANSFER_ALREADY_OWNED,
        'description' => 'The resource already belongs to this recipient.',
        'code' => 400,
    ],
    Exception::TRANSFER_ALREADY_ACCEPTED => [
        'name' => Exception::TRANSFER_ALREADY_ACCEPTED,
        'description' => 'This transfer has already been accepted and cannot be used again.',
        'code' => 409,
    ],
    Exception::PROJECT_ALREADY_EXISTS => [
        'name' => Exception::PROJECT_ALREADY_EXISTS,
        'description' => 'Project with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::PROJECT_PROVIDER_DISABLED => [
        'name' => Exception::PROJECT_PROVIDER_DISABLED,
        'description' => 'The chosen OAuth provider is disabled. You can enable the OAuth provider using the Appwrite console.',
        'code' => 412,
    ],
    Exception::PROJECT_PROVIDER_UNSUPPORTED => [
        'name' => Exception::PROJECT_PROVIDER_UNSUPPORTED,
        'description' => 'The chosen OAuth provider is unsupported. Please check the <a href="/docs/client/account?sdk=web-default#accountCreateOAuth2Session">Create OAuth2 Session docs</a> for the complete list of supported OAuth providers.',
        'code' => 400,
    ],
    Exception::PROJECT_INVALID_SUCCESS_URL => [
        'name' => Exception::PROJECT_INVALID_SUCCESS_URL,
        'description' => 'Invalid redirect URL for OAuth success.',
        'code' => 400,
    ],
    Exception::PROJECT_INVALID_FAILURE_URL => [
        'name' => Exception::PROJECT_INVALID_FAILURE_URL,
        'description' => 'Invalid redirect URL for OAuth failure.',
        'code' => 400,
    ],
    Exception::PROJECT_RESERVED_PROJECT => [
        'name' => Exception::PROJECT_RESERVED_PROJECT,
        'description' => 'The project ID is reserved. Please choose another project ID.',
        'code' => 400,
    ],
    Exception::PROJECT_KEY_EXPIRED => [
        'name' => Exception::PROJECT_KEY_EXPIRED,
        'description' => 'The project key has expired. Please generate a new key using the Appwrite console.',
        'code' => 401,
    ],
    Exception::ACCOUNT_KEY_EXPIRED => [
        'name' => Exception::ACCOUNT_KEY_EXPIRED,
        'description' => 'The account API key has expired. Please generate a new key using the Appwrite console.',
        'code' => 401,
    ],
    Exception::ROUTER_HOST_NOT_FOUND => [
        'name' => Exception::ROUTER_HOST_NOT_FOUND,
        'description' => 'Host is not trusted. This could occur because you have not configured a custom domain. Add a custom domain to your project first and try again.',
        'code' => 404,
    ],
    Exception::ROUTER_DOMAIN_NOT_CONFIGURED => [
        'name' => Exception::ROUTER_DOMAIN_NOT_CONFIGURED,
        'description' => '_APP_DOMAIN, _APP_DOMAIN_TARGET, and _APP_DOMAIN_FUNCTIONS environment variables have not been configured. Please configure the domain environment variables before accessing the Appwrite Console via any IP address or hostname other than localhost. This value could be an IP like 203.0.113.0 or a hostname like example.com.',
        'code' => 500,
    ],
    Exception::RULE_RESOURCE_NOT_FOUND => [
        'name' => Exception::RULE_RESOURCE_NOT_FOUND,
        'description' => 'Resource could not be found. Please check if the resourceId and resourceType are correct, or if the resource actually exists.',
        'code' => 404,
    ],
    Exception::RULE_NOT_FOUND => [
        'name' => Exception::RULE_NOT_FOUND,
        'description' => 'Rule with the requested ID could not be found. Please check if the ID provided is correct or if the rule actually exists.',
        'code' => 404,
    ],
    Exception::RULE_ALREADY_EXISTS => [
        'name' => Exception::RULE_ALREADY_EXISTS,
        'description' => 'Domain is already used. Please try again with a different domain.',
        'code' => 409,
    ],
    Exception::RULE_CLAIM_REQUIRED => [
        'name' => Exception::RULE_CLAIM_REQUIRED,
        'description' => 'Domain is already used by another project. Add a TXT record _appwrite.<domain> with your project ID as the value, to claim the domain.',
        'code' => 409,
    ],
    Exception::RULE_VERIFICATION_FAILED => [
        'name' => Exception::RULE_VERIFICATION_FAILED,
        'description' => 'Domain verification failed. Please check if your DNS records are correct and try again.',
        'code' => 400,
    ],
    Exception::PROJECT_SMTP_CONFIG_INVALID => [
        'name' => Exception::PROJECT_SMTP_CONFIG_INVALID,
        'description' => 'Provided SMTP config is invalid. Please check the configured values and try again.',
        'code' => 400,
    ],
    Exception::PROJECT_TEMPLATE_DEFAULT_DELETION => [
        'name' => Exception::PROJECT_TEMPLATE_DEFAULT_DELETION,
        'description' => 'You can\'t delete default template. If you are trying to reset your template changes, you can ignore this error as it\'s already been reset.',
        'code' => 401,
    ],
    Exception::PROJECT_REGION_UNSUPPORTED => [
        'name' => Exception::PROJECT_REGION_UNSUPPORTED,
        'description' => 'The requested region is either inactive or unsupported. Please check the value of the _APP_REGIONS environment variable.',
        'code' => 400,
    ],
    Exception::WEBHOOK_NOT_FOUND => [
        'name' => Exception::WEBHOOK_NOT_FOUND,
        'description' => 'Webhook with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::WEBHOOK_ALREADY_EXISTS => [
        'name' => Exception::WEBHOOK_ALREADY_EXISTS,
        'description' => 'Webhook with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::WEBHOOK_DELIVERY_FAILED => [
        'name' => Exception::WEBHOOK_DELIVERY_FAILED,
        'description' => 'One or more webhook deliveries failed.',
        'code' => 502,
        'publish' => false,
    ],
    Exception::MONITOR_NOT_FOUND => [
        'name' => Exception::MONITOR_NOT_FOUND,
        'description' => 'Monitor with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::MONITOR_ALREADY_EXISTS => [
        'name' => Exception::MONITOR_ALREADY_EXISTS,
        'description' => 'Monitor with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::MONITOR_RULES_INVALID => [
        'name' => Exception::MONITOR_RULES_INVALID,
        'description' => 'The monitor\'s rules are invalid. A usage monitor takes one rule comparing a metric with a threshold, optionally scoped with equal(\'resourceType\') and equal(\'resourceId\') rules.',
        'code' => 400,
    ],
    Exception::MONITOR_TYPE_MISMATCH => [
        'name' => Exception::MONITOR_TYPE_MISMATCH,
        'description' => 'The monitor is of a different type. Update it with the route for its type.',
        'code' => 400,
    ],
    Exception::MONITOR_RESOURCE_NOT_FOUND => [
        'name' => Exception::MONITOR_RESOURCE_NOT_FOUND,
        'description' => 'The resource the monitor watches could not be found in this project.',
        'code' => 400,
    ],
    Exception::ALERT_NOT_FOUND => [
        'name' => Exception::ALERT_NOT_FOUND,
        'description' => 'Alert with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::ALERT_RESOLVED => [
        'name' => Exception::ALERT_RESOLVED,
        'description' => 'The alert has resolved. Only a firing alert can be acknowledged.',
        'code' => 400,
    ],
    Exception::ESCALATION_NOT_FOUND => [
        'name' => Exception::ESCALATION_NOT_FOUND,
        'description' => 'Escalation with the requested ID could not be found in this organization.',
        'code' => 404,
    ],
    Exception::ESCALATION_ALREADY_EXISTS => [
        'name' => Exception::ESCALATION_ALREADY_EXISTS,
        'description' => 'Escalation with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::ESCALATION_IN_USE => [
        'name' => Exception::ESCALATION_IN_USE,
        'description' => 'The escalation is used by a monitor. Move its monitors to another escalation or to `notify` roles first.',
        'code' => 409,
    ],
    Exception::ESCALATION_MEMBER_NOT_FOUND => [
        'name' => Exception::ESCALATION_MEMBER_NOT_FOUND,
        'description' => 'A step names a user who is not a member of the organization.',
        'code' => 400,
    ],
    Exception::KEY_NOT_FOUND => [
        'name' => Exception::KEY_NOT_FOUND,
        'description' => 'Key with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::KEY_ALREADY_EXISTS => [
        'name' => Exception::KEY_ALREADY_EXISTS,
        'description' => 'Key with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::KEY_CREATION_DENIED => [
        'name' => Exception::KEY_CREATION_DENIED,
        'description' => 'This request cannot create or change the key. A JWT cannot create or change keys, an API key cannot create another stored API key, and a key never gives out scopes it does not hold or an expiry later than its own. Authenticate with a session instead, or use the ephemeral key endpoint for a short-lived key within your key\'s grant.',
        'code' => 403,
    ],
    Exception::PLATFORM_NOT_FOUND => [
        'name' => Exception::PLATFORM_NOT_FOUND,
        'description' => 'Platform with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::PLATFORM_METHOD_UNSUPPORTED => [
        'name' => Exception::PLATFORM_METHOD_UNSUPPORTED,
        'description' => 'The requested platform has invalid type. Please use corresponding update method for the platform type.',
        'code' => 400,
    ],
    Exception::PLATFORM_ALREADY_EXISTS => [
        'name' => Exception::PLATFORM_ALREADY_EXISTS,
        'description' => 'This platform ID is already in use. Platform IDs must be unique across projects on the same Appwrite instance. Try a different ID.',
        'code' => 409,
    ],
    Exception::VARIABLE_NOT_FOUND => [
        'name' => Exception::VARIABLE_NOT_FOUND,
        'description' => 'Variable with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VARIABLE_ALREADY_EXISTS => [
        'name' => Exception::VARIABLE_ALREADY_EXISTS,
        'description' => 'Variable with the same ID already exists in this project. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::VARIABLE_CANNOT_UNSET_SECRET => [
        'name' => Exception::VARIABLE_CANNOT_UNSET_SECRET,
        'description' => 'Secret variables cannot be marked as non-secret. Please re-create the variable if this is your intention.',
        'code' => 400,
    ],
    Exception::VARIABLE_INVALID_KEY => [
        'name' => Exception::VARIABLE_INVALID_KEY,
        'description' => 'Variable key is not a valid environment variable name. Update or delete the variable, then retry the deployment.',
        'code' => 400,
    ],
    Exception::GRAPHQL_NO_QUERY => [
        'name' => Exception::GRAPHQL_NO_QUERY,
        'description' => 'Param "query" is not optional.',
        'code' => 400,
    ],
    Exception::GRAPHQL_TOO_MANY_QUERIES => [
        'name' => Exception::GRAPHQL_TOO_MANY_QUERIES,
        'description' => 'Too many queries.',
        'code' => 400,
    ],
    Exception::GRAPHQL_METHOD_UNSUPPORTED => [
        'name' => Exception::GRAPHQL_METHOD_UNSUPPORTED,
        'description' => 'GET requests only support GraphQL query operations.',
        'code' => 405,
    ],

    /** Migrations */
    Exception::MIGRATION_NOT_FOUND => [
        'name' => Exception::MIGRATION_NOT_FOUND,
        'description' => 'Migration with the requested ID could not be found. Please verify that the provided ID is correct and try again.',
        'code' => 404,
    ],
    Exception::MIGRATION_ALREADY_EXISTS => [
        'name' => Exception::MIGRATION_ALREADY_EXISTS,
        'description' => 'Migration with the requested ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::MIGRATION_IN_PROGRESS => [
        'name' => Exception::MIGRATION_IN_PROGRESS,
        'description' => 'Migration is already in progress. You can check the status of the migration in your Appwrite Console\'s "Settings" > "Migrations".',
        'code' => 409,
    ],
    Exception::MIGRATION_DATABASE_TYPE_UNSUPPORTED => [
        'name' => Exception::MIGRATION_DATABASE_TYPE_UNSUPPORTED,
        'description' => 'The specified database type is not supported for CSV import or export operations.',
        'code' => 400,
    ],
    Exception::MIGRATION_SOURCE_PROJECT_ID_REQUIRED => [
        'name' => Exception::MIGRATION_SOURCE_PROJECT_ID_REQUIRED,
        'description' => 'A source projectId is required for Appwrite migrations. Provide it in the migration credentials.',
        'code' => 400,
    ],
    Exception::MIGRATION_SOURCE_PROJECT_NOT_FOUND => [
        'name' => Exception::MIGRATION_SOURCE_PROJECT_NOT_FOUND,
        'description' => 'The source project for the provided projectId was not found. Verify the projectId and the API key has access to it.',
        'code' => 404,
    ],
    Exception::MIGRATION_SOURCE_UNAUTHORIZED => [
        'name' => Exception::MIGRATION_SOURCE_UNAUTHORIZED,
        'description' => 'The source API key cannot read the requested resources of the source project. Verify the projectId, the API key, and that the key has read scopes for every resource you are migrating.',
        'code' => 401,
    ],
    Exception::MIGRATION_SOURCE_TYPE_INVALID => [
        'name' => Exception::MIGRATION_SOURCE_TYPE_INVALID,
        'description' => 'The migration source type is invalid. Use one of the supported source types.',
        'code' => 400,
    ],
    Exception::MIGRATION_DESTINATION_TYPE_INVALID => [
        'name' => Exception::MIGRATION_DESTINATION_TYPE_INVALID,
        'description' => 'The migration destination type is invalid. Use one of the supported destination types.',
        'code' => 400,
    ],

    /** Realtime */
    Exception::REALTIME_MESSAGE_FORMAT_INVALID => [
        'name' => Exception::REALTIME_MESSAGE_FORMAT_INVALID,
        'description' => 'Message format is not valid.',
        'code' => 1003,
    ],
    Exception::REALTIME_POLICY_VIOLATION => [
        'name' => Exception::REALTIME_POLICY_VIOLATION,
        'description' => 'Policy violation.',
        'code' => 1008,
    ],
    Exception::REALTIME_TOO_MANY_MESSAGES => [
        'name' => Exception::REALTIME_TOO_MANY_MESSAGES,
        'description' => 'Too many messages.',
        'code' => 1013,
    ],
    Exception::REALTIME_TOO_MANY_CONNECTIONS => [
        'name' => Exception::REALTIME_TOO_MANY_CONNECTIONS,
        'description' => 'Too many open connections. Close an existing connection and try again.',
        'code' => 1013,
    ],
    Exception::MIGRATION_PROVIDER_ERROR => [
        'name' => Exception::MIGRATION_PROVIDER_ERROR,
        'description' => 'An error occurred on the provider\'s side. Please try again later.',
        'code' => 400,
    ],

    /** Health */
    Exception::HEALTH_QUEUE_SIZE_EXCEEDED => [
        'name' => Exception::HEALTH_QUEUE_SIZE_EXCEEDED,
        'description' => 'Queue size threshold hit.',
        'code' => 503,
        'publish' => false
    ],

    Exception::HEALTH_CERTIFICATE_EXPIRED => [
        'name' => Exception::HEALTH_CERTIFICATE_EXPIRED,
        'description' => 'The SSL certificate for the specified domain has expired and is no longer valid.',
        'code' => 404,
    ],

    Exception::HEALTH_INVALID_HOST => [
        'name' => Exception::HEALTH_INVALID_HOST,
        'description' => 'Failed to establish a connection to the specified domain. Please verify the domain name and ensure that the server is running and accessible.',
        'code' => 404,
    ],

    /** Providers */
    Exception::PROVIDER_NOT_FOUND => [
        'name' => Exception::PROVIDER_NOT_FOUND,
        'description' => 'Provider with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::PROVIDER_ALREADY_EXISTS => [
        'name' => Exception::PROVIDER_ALREADY_EXISTS,
        'description' => 'Provider with the requested ID already exists.',
        'code' => 409,
    ],
    Exception::PROVIDER_INCORRECT_TYPE => [
        'name' => Exception::PROVIDER_INCORRECT_TYPE,
        'description' => 'Provider with the requested ID is of the incorrect type.',
        'code' => 400,
    ],
    Exception::PROVIDER_MISSING_CREDENTIALS => [
        'name' => Exception::PROVIDER_MISSING_CREDENTIALS,
        'description' => 'Provider with the requested ID is missing credentials.',
        'code' => 400,
    ],

    /** Topics */
    Exception::TOPIC_NOT_FOUND => [
        'name' => Exception::TOPIC_NOT_FOUND,
        'description' => 'Topic with the request ID could not be found.',
        'code' => 404,
    ],
    Exception::TOPIC_ALREADY_EXISTS => [
        'name' => Exception::TOPIC_ALREADY_EXISTS,
        'description' => 'Topic with the request ID already exists.',
        'code' => 409,
    ],

    /** Subscribers */
    Exception::SUBSCRIBER_NOT_FOUND => [
        'name' => Exception::SUBSCRIBER_NOT_FOUND,
        'description' => 'Subscriber with the request ID could not be found.',
        'code' => 404,
    ],
    Exception::SUBSCRIBER_ALREADY_EXISTS => [
        'name' => Exception::SUBSCRIBER_ALREADY_EXISTS,
        'description' => 'Subscriber with the request ID already exists.',
        'code' => 409,
    ],

    /** Messages */
    Exception::MESSAGE_NOT_FOUND => [
        'name' => Exception::MESSAGE_NOT_FOUND,
        'description' => 'Message with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::MESSAGE_ALREADY_EXISTS => [
        'name' => Exception::MESSAGE_ALREADY_EXISTS,
        'description' => 'Message with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],
    Exception::MESSAGE_MISSING_TARGET => [
        'name' => Exception::MESSAGE_MISSING_TARGET,
        'description' => 'Message with the requested ID has no recipients (topics, users, targets, or emails).',
        'code' => 400,
    ],
    Exception::MESSAGE_ALREADY_SENT => [
        'name' => Exception::MESSAGE_ALREADY_SENT,
        'description' => 'Message with the requested ID has already been sent.',
        'code' => 400,
    ],
    Exception::MESSAGE_ALREADY_PROCESSING => [
        'name' => Exception::MESSAGE_ALREADY_PROCESSING,
        'description' => 'Message with the requested ID is already being processed.',
        'code' => 400,
    ],
    Exception::MESSAGE_ALREADY_FAILED => [
        'name' => Exception::MESSAGE_ALREADY_FAILED,
        'description' => 'Message with the requested ID has already failed.',
        'code' => 400,
    ],
    Exception::MESSAGE_ALREADY_SCHEDULED => [
        'name' => Exception::MESSAGE_ALREADY_SCHEDULED,
        'description' => 'Message with the requested ID has already been scheduled for delivery.',
        'code' => 400,
    ],
    Exception::MESSAGE_TARGET_NOT_EMAIL => [
        'name' => Exception::MESSAGE_TARGET_NOT_EMAIL,
        'description' => 'Message with the target ID is not an email target.',
        'code' => 400,
    ],
    Exception::MESSAGE_TARGET_NOT_SMS => [
        'name' => Exception::MESSAGE_TARGET_NOT_SMS,
        'description' => 'Message with the target ID is not an SMS target.',
        'code' => 400,
    ],
    Exception::MESSAGE_TARGET_NOT_PUSH => [
        'name' => Exception::MESSAGE_TARGET_NOT_PUSH,
        'description' => 'Message with the target ID is not a push target.',
        'code' => 400,
    ],
    Exception::MESSAGE_MISSING_SCHEDULE => [
        'name' => Exception::MESSAGE_MISSING_SCHEDULE,
        'description' => 'Message can not have status ' . MessageStatus::SCHEDULED . ' without a schedule.',
        'code' => 400,
    ],
    Exception::SCHEDULE_NOT_FOUND => [
        'name' => Exception::SCHEDULE_NOT_FOUND,
        'description' => 'Schedule with the requested ID could not be found.',
        'code' => 404,
    ],

    /** Targets */
    Exception::TARGET_PROVIDER_INVALID_TYPE => [
        'name' => Exception::TARGET_PROVIDER_INVALID_TYPE,
        'description' => 'Target has an invalid provider type.',
        'code' => 400,
    ],
    Exception::USER_ID_MISSING => [
        'name' => Exception::USER_ID_MISSING,
        'description' => 'When using account API key, make sure to pass x-appwrite-user header with your user ID.',
        'code' => 403,
    ],
    Exception::ORGANIZATION_ID_MISSING => [
        'name' => Exception::ORGANIZATION_ID_MISSING,
        'description' => 'When using organization API key, make sure to pass x-appwrite-organization header with your organization ID.',
        'code' => 403,
    ],
    Exception::ORGANIZATION_CREATION_PROHIBITED => [
        'name' => Exception::ORGANIZATION_CREATION_PROHIBITED,
        'description' => 'This self-hosted instance already has an organization. Ask an organization owner to invite you instead.',
        'code' => 403,
    ],
    Exception::PROJECT_ID_MISSING => [
        'name' => Exception::PROJECT_ID_MISSING,
        'description' => 'When using project API key, make sure to pass x-appwrite-project header with your project ID.',
        'code' => 403,
    ],
    Exception::MOCK_NUMBER_ALREADY_EXISTS => [
        'name' => Exception::MOCK_NUMBER_ALREADY_EXISTS,
        'description' => 'Mock number with the requested number already exists. Try again with a different number. or update OTP of existing mock number.',
        'code' => 409,
    ],
    Exception::MOCK_NUMBER_NOT_FOUND => [
        'name' => Exception::MOCK_NUMBER_NOT_FOUND,
        'description' => 'Mock number with the requested number could not be found.',
        'code' => 404,
    ],
    Exception::MOCK_NUMBER_LIMIT_EXCEEDED => [
        'name' => Exception::MOCK_NUMBER_LIMIT_EXCEEDED,
        'description' => 'The maximum number of mock phones for this project has been reached.',
        'code' => 400,
    ],

    /** Advisor */
    Exception::INSIGHT_NOT_FOUND => [
        'name' => Exception::INSIGHT_NOT_FOUND,
        'description' => 'Insight with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::INSIGHT_ALREADY_EXISTS => [
        'name' => Exception::INSIGHT_ALREADY_EXISTS,
        'description' => 'Insight with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],

    /** Reports */
    Exception::REPORT_NOT_FOUND => [
        'name' => Exception::REPORT_NOT_FOUND,
        'description' => 'Report with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::REPORT_ALREADY_EXISTS => [
        'name' => Exception::REPORT_ALREADY_EXISTS,
        'description' => 'Report with the requested ID already exists. Try again with a different ID or use ID.unique() to generate a unique ID.',
        'code' => 409,
    ],

    /** Videos */
    Exception::VIDEO_NOT_FOUND => [
        'name' => Exception::VIDEO_NOT_FOUND,
        'description' => 'Video with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_ALREADY_EXISTS => [
        'name' => Exception::VIDEO_ALREADY_EXISTS,
        'description' => 'A video with the same ID already exists in this project.',
        'code' => 409,
    ],
    Exception::VIDEO_NOT_VALID => [
        'name' => Exception::VIDEO_NOT_VALID,
        'description' => 'The requested file is not a valid video or audio file.',
        'code' => 400,
    ],
    Exception::VIDEO_PROFILE_NOT_FOUND => [
        'name' => Exception::VIDEO_PROFILE_NOT_FOUND,
        'description' => 'Video profile with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_PROFILE_ALREADY_EXISTS => [
        'name' => Exception::VIDEO_PROFILE_ALREADY_EXISTS,
        'description' => 'A video profile with the same ID, or the same width, height, bitrates, and codec, already exists.',
        'code' => 409,
    ],
    Exception::VIDEO_CODEC_DISABLED => [
        'name' => Exception::VIDEO_CODEC_DISABLED,
        'description' => 'The requested video codec is not enabled on this instance.',
        'code' => 400,
    ],
    Exception::VIDEO_CODEC_OUTPUT_UNSUPPORTED => [
        'name' => Exception::VIDEO_CODEC_OUTPUT_UNSUPPORTED,
        'description' => 'The requested output format is not supported for this video codec.',
        'code' => 400,
    ],
    Exception::VIDEO_RENDITION_NOT_FOUND => [
        'name' => Exception::VIDEO_RENDITION_NOT_FOUND,
        'description' => 'Video rendition with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_RENDITION_ALREADY_EXISTS => [
        'name' => Exception::VIDEO_RENDITION_ALREADY_EXISTS,
        'description' => 'A rendition with the same profile and output already exists for this video. Delete it before creating again.',
        'code' => 409,
    ],
    Exception::VIDEO_RENDITION_IN_PROGRESS => [
        'name' => Exception::VIDEO_RENDITION_IN_PROGRESS,
        'description' => 'Cannot delete a video or rendition while a rendition is still being encoded. Wait for the job to finish, or wait until a stuck rendition is older than the retention window.',
        'code' => 409,
    ],
    Exception::VIDEO_RENDITION_SEGMENT_NOT_FOUND => [
        'name' => Exception::VIDEO_RENDITION_SEGMENT_NOT_FOUND,
        'description' => 'Video rendition segment with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_CAPTION_NOT_FOUND => [
        'name' => Exception::VIDEO_CAPTION_NOT_FOUND,
        'description' => 'Video caption with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_CAPTION_NOT_VALID => [
        'name' => Exception::VIDEO_CAPTION_NOT_VALID,
        'description' => 'The requested file is not a valid caption file.',
        'code' => 400,
    ],
    Exception::VIDEO_CAPTION_IN_PROGRESS => [
        'name' => Exception::VIDEO_CAPTION_IN_PROGRESS,
        'description' => 'Cannot delete a caption while it is processing. Wait for the job to finish, or wait until a stuck caption is older than the retention window.',
        'code' => 409,
    ],
    Exception::VIDEO_CAPTION_SEGMENT_NOT_FOUND => [
        'name' => Exception::VIDEO_CAPTION_SEGMENT_NOT_FOUND,
        'description' => 'Video caption segment with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_THUMBNAIL_NOT_FOUND => [
        'name' => Exception::VIDEO_THUMBNAIL_NOT_FOUND,
        'description' => 'Video thumbnail with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::VIDEO_TIMELINES_NOT_FOUND => [
        'name' => Exception::VIDEO_TIMELINES_NOT_FOUND,
        'description' => 'Video timeline could not be found. The video may still be processing.',
        'code' => 404,
    ],
    Exception::VIDEO_TIMELINE_IN_PROGRESS => [
        'name' => Exception::VIDEO_TIMELINE_IN_PROGRESS,
        'description' => 'Cannot delete a video while its timeline is being generated. Wait for the job to finish, or wait until a stuck timeline is older than the retention window.',
        'code' => 409,
    ],

    /** Distribution */
    Exception::DISTRIBUTION_APP_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_APP_NOT_FOUND,
        'description' => 'Distribution app with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_TARGET_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_TARGET_NOT_FOUND,
        'description' => 'Distribution target with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_CONNECTION_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_CONNECTION_NOT_FOUND,
        'description' => 'Store connection with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_SIGNING_IDENTITY_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_SIGNING_IDENTITY_NOT_FOUND,
        'description' => 'Signing identity with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_BUILD_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_BUILD_NOT_FOUND,
        'description' => 'Build with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_ARTIFACT_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_ARTIFACT_NOT_FOUND,
        'description' => 'Artifact with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_RELEASE_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_RELEASE_NOT_FOUND,
        'description' => 'Release with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_SUBMISSION_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_SUBMISSION_NOT_FOUND,
        'description' => 'Submission with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_LISTING_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_LISTING_NOT_FOUND,
        'description' => 'Store listing with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_RUNNER_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_RUNNER_NOT_FOUND,
        'description' => 'Build runner with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_LEASE_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_LEASE_NOT_FOUND,
        'description' => 'Build lease with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::DISTRIBUTION_APP_ALREADY_EXISTS => [
        'name' => Exception::DISTRIBUTION_APP_ALREADY_EXISTS,
        'description' => 'Distribution app with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_TARGET_ALREADY_EXISTS => [
        'name' => Exception::DISTRIBUTION_TARGET_ALREADY_EXISTS,
        'description' => 'The app already has a target for this platform, or a target with the same ID already exists.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_RELEASE_ALREADY_EXISTS => [
        'name' => Exception::DISTRIBUTION_RELEASE_ALREADY_EXISTS,
        'description' => 'A release with the same version or ID already exists for this app.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_CONNECTION_ALREADY_EXISTS => [
        'name' => Exception::DISTRIBUTION_CONNECTION_ALREADY_EXISTS,
        'description' => 'Store connection with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_SIGNING_IDENTITY_ALREADY_EXISTS => [
        'name' => Exception::DISTRIBUTION_SIGNING_IDENTITY_ALREADY_EXISTS,
        'description' => 'Signing identity with the same ID already exists. Try again with a different ID.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_CONNECTION_IN_USE => [
        'name' => Exception::DISTRIBUTION_CONNECTION_IN_USE,
        'description' => 'The store connection is used by one or more targets. Remove it from those targets before deleting it.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_SIGNING_IDENTITY_IN_USE => [
        'name' => Exception::DISTRIBUTION_SIGNING_IDENTITY_IN_USE,
        'description' => 'The signing identity is used by one or more targets. Remove it from those targets before deleting it.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_TARGET_IN_USE => [
        'name' => Exception::DISTRIBUTION_TARGET_IN_USE,
        'description' => 'The target has a build or submission in progress. Cancel it or wait for it to finish before deleting the target.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_RELEASE_IN_USE => [
        'name' => Exception::DISTRIBUTION_RELEASE_IN_USE,
        'description' => 'The release has a submission in progress, in review or rolling out. Cancel it or wait for it to finish before deleting the release.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_ARTIFACT_IN_USE => [
        'name' => Exception::DISTRIBUTION_ARTIFACT_IN_USE,
        'description' => 'The artifact has a submission in progress, in review or rolling out. Cancel it or wait for it to finish before deleting the artifact.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_CONNECTION_INVALID => [
        'name' => Exception::DISTRIBUTION_CONNECTION_INVALID,
        'description' => 'The store connection credentials are invalid or were rejected by the store.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_SIGNING_IDENTITY_INVALID => [
        'name' => Exception::DISTRIBUTION_SIGNING_IDENTITY_INVALID,
        'description' => 'The signing identity is invalid. Check the certificate, key, profile or password and try again.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_ARTIFACT_INVALID => [
        'name' => Exception::DISTRIBUTION_ARTIFACT_INVALID,
        'description' => 'The uploaded artifact is not a valid IPA or AAB for this target.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_REPOSITORY_MISSING => [
        'name' => Exception::DISTRIBUTION_REPOSITORY_MISSING,
        'description' => 'The app has no connected repository, or the repository provider is not supported for builds.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_REFERENCE_NOT_FOUND => [
        'name' => Exception::DISTRIBUTION_REFERENCE_NOT_FOUND,
        'description' => 'The requested branch, commit or tag could not be found in the connected repository.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_VERSION_INVALID => [
        'name' => Exception::DISTRIBUTION_VERSION_INVALID,
        'description' => 'The version is invalid, or its version code has already been used on this target or track.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_TRACK_INVALID => [
        'name' => Exception::DISTRIBUTION_TRACK_INVALID,
        'description' => 'The requested track is not valid for the target store.',
        'code' => 400,
    ],
    Exception::DISTRIBUTION_BUILD_TRANSITION_INVALID => [
        'name' => Exception::DISTRIBUTION_BUILD_TRANSITION_INVALID,
        'description' => 'The build cannot move to the requested status from its current status.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID => [
        'name' => Exception::DISTRIBUTION_SUBMISSION_TRANSITION_INVALID,
        'description' => 'The submission cannot move to the requested status from its current status.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_ARTIFACT_NOT_READY => [
        'name' => Exception::DISTRIBUTION_ARTIFACT_NOT_READY,
        'description' => 'The artifact is not ready. Wait for processing to finish and try again.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_CHECK_FAILED => [
        'name' => Exception::DISTRIBUTION_CHECK_FAILED,
        'description' => 'Preflight checks found blocking issues. Resolve the reported issues and try again.',
        'code' => 409,
    ],
    Exception::DISTRIBUTION_RUNNER_UNAVAILABLE => [
        'name' => Exception::DISTRIBUTION_RUNNER_UNAVAILABLE,
        'description' => 'No build runner is available for this platform. Connect a runner and try again.',
        'code' => 503,
        'publish' => false,
    ],
    Exception::DISTRIBUTION_STORE_UNAVAILABLE => [
        'name' => Exception::DISTRIBUTION_STORE_UNAVAILABLE,
        'description' => 'The app store could not be reached or did not respond. Please try again later.',
        'code' => 502,
        'publish' => false,
    ],

    /** Reviews */
    Exception::REVIEW_NOT_FOUND => [
        'name' => Exception::REVIEW_NOT_FOUND,
        'description' => 'Review with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::REVIEW_LEARNING_NOT_FOUND => [
        'name' => Exception::REVIEW_LEARNING_NOT_FOUND,
        'description' => 'Learning with the requested ID could not be found.',
        'code' => 404,
    ],
    Exception::REVIEW_CHAT_NOT_FOUND => [
        'name' => Exception::REVIEW_CHAT_NOT_FOUND,
        'description' => 'No answer was queued for the requested comment on this repository and pull request.',
        'code' => 404,
    ],
    Exception::REVIEW_STATUS_INVALID => [
        'name' => Exception::REVIEW_STATUS_INVALID,
        'description' => 'The review has already ended and its status can no longer change.',
        'code' => 409,
    ],
    Exception::REVIEW_REPOSITORY_ALREADY_EXISTS => [
        'name' => Exception::REVIEW_REPOSITORY_ALREADY_EXISTS,
        'description' => 'Code review is already on for this repository in this project.',
        'code' => 409,
    ],
];
