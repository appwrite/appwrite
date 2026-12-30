<?php

namespace Appwrite\Security;

use Utopia\Telemetry\Adapter as Telemetry;

/**
 * Security counters for every API response: the credentials requests carry, the requests
 * refused and why, sign-in, sign-up and recovery attempts, and abuse limits.
 *
 * The Rust API records the same instruments with the same attributes
 * (`crates/appwrite/core/src/telemetry/security.rs`), so one query covers both. Every attribute
 * is a bounded enum or a route template: never a project, user, key, IP or raw path. Breakdowns
 * by those stay in the logs.
 */
final class Metrics
{
    /**
     * The credential headers by kind, in the order and with the names the Rust API uses for
     * `auth.scheme`. A kind names the header present, never its value.
     *
     * @var array<string, list<string>>
     */
    public const array CREDENTIALS = [
        'key' => ['x-appwrite-key'],
        'jwt' => ['x-appwrite-jwt'],
        'session' => ['x-appwrite-session', 'cookie', 'x-fallback-cookies'],
        'bearer' => ['authorization'],
    ];

    /** The statuses `http.server.denied` counts. */
    public const array DENIED_STATUSES = [401, 403, 429];

    public const string REASON_CREDENTIALS = 'credentials';
    public const string REASON_KEY = 'key';
    public const string REASON_SCOPE = 'scope';
    public const string REASON_PERMISSION = 'permission';
    public const string REASON_MFA = 'mfa';
    public const string REASON_BLOCKED = 'blocked';
    public const string REASON_DISABLED = 'disabled';
    public const string REASON_MISMATCH = 'mismatch';
    public const string REASON_FORBIDDEN = 'forbidden';
    public const string REASON_RATE_LIMIT = 'rate_limit';
    public const string REASON_WAF = 'waf';
    public const string REASON_OTHER = 'other';

    /**
     * Error types by the reason `http.server.denied` names. An error type not listed is `other`.
     *
     * @var array<string, string>
     */
    public const array REASONS = [
        'user_invalid_credentials' => self::REASON_CREDENTIALS,
        'user_invalid_token' => self::REASON_CREDENTIALS,
        'user_invalid_code' => self::REASON_CREDENTIALS,
        'user_passkey_invalid' => self::REASON_CREDENTIALS,
        'user_jwt_invalid' => self::REASON_CREDENTIALS,
        'user_oauth2_state_invalid' => self::REASON_CREDENTIALS,
        'user_oauth2_token_invalid' => self::REASON_CREDENTIALS,
        'user_oauth2_unauthorized' => self::REASON_CREDENTIALS,
        'token_expired' => self::REASON_CREDENTIALS,
        'team_invalid_secret' => self::REASON_CREDENTIALS,
        'transfer_invalid_secret' => self::REASON_CREDENTIALS,
        'api_key_expired' => self::REASON_KEY,
        'project_key_expired' => self::REASON_KEY,
        'account_key_expired' => self::REASON_KEY,
        'general_unauthorized_scope' => self::REASON_SCOPE,
        'user_unauthorized' => self::REASON_PERMISSION,
        'function_execute_permission_missing' => self::REASON_PERMISSION,
        'storage_file_not_public' => self::REASON_PERMISSION,
        'user_impersonation_read_only' => self::REASON_PERMISSION,
        'user_jwt_creation_denied' => self::REASON_PERMISSION,
        'key_creation_denied' => self::REASON_PERMISSION,
        'user_more_factors_required' => self::REASON_MFA,
        'user_challenge_required' => self::REASON_MFA,
        'user_reauthentication_required' => self::REASON_MFA,
        'user_blocked' => self::REASON_BLOCKED,
        'general_resource_blocked' => self::REASON_BLOCKED,
        'user_ip_not_whitelisted' => self::REASON_BLOCKED,
        'user_email_not_whitelisted' => self::REASON_BLOCKED,
        'user_anonymous_console_prohibited' => self::REASON_BLOCKED,
        'general_api_disabled' => self::REASON_DISABLED,
        'general_service_disabled' => self::REASON_DISABLED,
        'general_usage_disabled' => self::REASON_DISABLED,
        'general_unknown_origin' => self::REASON_MISMATCH,
        'team_invite_mismatch' => self::REASON_MISMATCH,
        'transfer_recipient_mismatch' => self::REASON_MISMATCH,
        'user_api_key_and_session_set' => self::REASON_MISMATCH,
        'user_jwt_and_cookie_set' => self::REASON_MISMATCH,
        'project_id_missing' => self::REASON_MISMATCH,
        'general_access_forbidden' => self::REASON_FORBIDDEN,
        'general_rate_limit_exceeded' => self::REASON_RATE_LIMIT,
        // An edition's firewall: its deny (and rate limit) and its challenge.
        'access_denied' => self::REASON_WAF,
        'waf_request_challenged' => self::REASON_WAF,
    ];

    /**
     * The routes `auth.attempts` counts, by `METHOD route`: what the attempt is
     * (`auth.operation`) and how the caller proves who they are (`auth.method`). OAuth2 is not
     * here: its routes redirect to the success and the failure URL alike, so the status does not
     * tell the outcome.
     *
     * @var array<string, array{0: string, 1: string}>
     */
    public const array ATTEMPTS = [
        'POST /v1/account' => ['signup', 'email_password'],
        'POST /v1/account/sessions/email' => ['session', 'email_password'],
        'POST /v1/account/sessions/anonymous' => ['session', 'anonymous'],
        'POST /v1/account/sessions/token' => ['session', 'token'],
        'PUT /v1/account/sessions/magic-url' => ['session', 'magic_url'],
        'PUT /v1/account/sessions/phone' => ['session', 'phone'],
        'POST /v1/account/sessions/id-token' => ['session', 'id_token'],
        'POST /v1/account/tokens/email' => ['token', 'email'],
        'POST /v1/account/tokens/magic-url' => ['token', 'magic_url'],
        'POST /v1/account/tokens/phone' => ['token', 'phone'],
        'PUT /v1/account/tokens/passkey' => ['token', 'passkey'],
        'PUT /v1/account/mfa/challenges' => ['mfa', 'challenge'],
        'POST /v1/account/recovery' => ['recovery', 'email'],
        'PUT /v1/account/recovery' => ['recovery_confirm', 'email'],
        'POST /v1/account/recovery/otp' => ['recovery', 'otp'],
        'PUT /v1/account/recovery/otp' => ['recovery_confirm', 'otp'],
    ];

    public function __construct(private readonly Telemetry $telemetry)
    {
    }

    /**
     * The kinds of credential a request carries, by header presence, joined with `+`
     * (`bearer`, `key+session`, ...), or `none`. At most 16 values.
     *
     * @param callable(string): bool $present Whether the request has the header, non-empty.
     */
    public static function authScheme(callable $present): string
    {
        $kinds = [];
        foreach (self::CREDENTIALS as $kind => $headers) {
            foreach ($headers as $header) {
                if ($present($header)) {
                    $kinds[] = $kind;
                    break;
                }
            }
        }

        return $kinds === [] ? 'none' : \implode('+', $kinds);
    }

    /** The reason `http.server.denied` names for an error type. */
    public static function reason(?string $errorType): string
    {
        return self::REASONS[$errorType ?? ''] ?? self::REASON_OTHER;
    }

    /**
     * What an answered request attempted, as `[auth.operation, auth.method]`, or null for a
     * route `auth.attempts` does not count.
     *
     * @return array{0: string, 1: string}|null
     */
    public static function attempt(string $method, ?string $route): ?array
    {
        if ($route === null) {
            return null;
        }

        return self::ATTEMPTS[\strtoupper($method) . ' ' . $route] ?? null;
    }

    /** An attempt's outcome by the status it was answered with. */
    public static function outcome(int $status): string
    {
        return match (true) {
            $status === 429 => 'limited',
            $status >= 500 => 'error',
            $status >= 400 => 'failure',
            default => 'success',
        };
    }

    /**
     * Records a request answered.
     *
     * @param string|null $route The matched route's template, null when none matched.
     * @param string $authScheme The kinds of credential it carried ({@see self::authScheme()}).
     * @param string|null $errorType The error type it was answered with, null for no error.
     */
    public function answered(string $method, ?string $route, int $status, string $authScheme, ?string $errorType): void
    {
        $method = \strtoupper($method);

        if ($route !== null && \str_starts_with($route, '/v1/')) {
            $this->telemetry
                ->createCounter('http.server.request.credentials', '{request}', 'API requests by the kinds of credential they carried')
                ->add(1, ['auth.scheme' => $authScheme]);
        }

        if (\in_array($status, self::DENIED_STATUSES, true)) {
            $this->telemetry
                ->createCounter('http.server.denied', '{request}', 'Requests refused with 401, 403 or 429, by reason')
                ->add(1, [
                    'reason' => self::reason($errorType),
                    'error.type' => $errorType ?? 'unknown',
                    'auth.scheme' => $authScheme,
                ]);
        }

        if ($errorType === 'general_rate_limit_exceeded') {
            $attributes = ['http.request.method' => $method];
            if ($route !== null) {
                $attributes['http.route'] = $route;
            }
            $this->telemetry
                ->createCounter('abuse.limited', '{request}', 'Requests refused by an abuse limit, by route')
                ->add(1, $attributes);
        }

        $attempt = self::attempt($method, $route);
        if ($attempt !== null) {
            $this->telemetry
                ->createCounter('auth.attempts', '{attempt}', 'Sign-in, sign-up and recovery attempts, by method and outcome')
                ->add(1, [
                    'auth.operation' => $attempt[0],
                    'auth.method' => $attempt[1],
                    'outcome' => self::outcome($status),
                ]);
        }
    }
}
