<?php

namespace Appwrite\Auth;

use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Message\Audit as AuditMessage;
use Appwrite\Utopia\Request;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Database\Document;
use Utopia\Http\Route;

/**
 * A sign-in, recovery or MFA attempt, and the audit of one that failed.
 *
 * Request scoped (the `authAttempt` resource). An action that looks an account up by what the
 * caller submitted sets it with setUser() as soon as it has found it, before checking any
 * password, secret or code. When the request then fails, the error hook audits the failure
 * against that account; when the account does not exist, against a keyed hash of what was
 * submitted. Never the submitted value itself, and never a password, secret, code or token.
 */
final class Attempt
{
    /**
     * Audit events of the routes whose failures are audited, as `<event>.failed`.
     */
    public const array EVENTS = [
        'session.create',
        'recovery.create',
        'recovery.update',
        'challenge.create',
        'challenges.update',
        'passkey.token.create',
    ];

    /**
     * Failures audited per project and IP in a window. The next one is audited once more, marked
     * `limited`, and the rest of the window's are dropped, so credential stuffing from one
     * address cannot flood the audit store.
     */
    public const int LIMIT = 10;

    /**
     * Length of that window, in seconds.
     */
    public const int WINDOW = 60;

    /**
     * Request params that name the account, hashed into the `identifier` detail, in order of preference.
     */
    private const array IDENTIFIERS = ['email', 'phone', 'userId'];

    private Document $user;

    public function __construct()
    {
        $this->user = new Document();
    }

    public function setUser(Document $user): void
    {
        $this->user = $user;
    }

    public function getUser(): Document
    {
        return $this->user;
    }

    /**
     * The event a failure of the route is audited as, or null when the route's failures are not audited.
     */
    public static function event(Route $route, int $code): ?string
    {
        $event = $route->getLabel('audits.event', '');
        if ($code < 400 || $code >= 500 || !\is_string($event) || !\in_array($event, self::EVENTS, true)) {
            return null;
        }

        return $event . '.failed';
    }

    /**
     * Key of the window that counts a project's failures from one IP.
     */
    public static function key(Document $project, string $ip): string
    {
        return 'audit-failures:' . $project->getId() . ':' . $ip;
    }

    /**
     * Counts a failure against its window, which is LIMIT + 1 wide: whether it is audited
     * (`true`), audited as the one that starts dropping the window's failures (`'limited'`), or
     * dropped (`false`).
     */
    public static function admit(TimeLimit $window): bool|string
    {
        $result = $window->check();
        if ($result->limited) {
            return false;
        }

        return $result->remaining === 0 ? 'limited' : true;
    }

    /**
     * Keyed hash of an identifier the caller submitted, scoped to the project, so that attempts
     * on one identifier can be grouped without storing it. Empty without a secret.
     */
    public static function hash(string $secret, Document $project, string $identifier): string
    {
        if ($secret === '' || $identifier === '') {
            return '';
        }

        $key = \hash_hmac('sha256', 'audit-identifier', $secret, true);

        return \hash_hmac('sha256', $project->getId() . "\0" . $identifier, $key);
    }

    /**
     * The audit of a failed attempt.
     *
     * @param Document $user The user behind the request (a session's, for MFA), or empty
     * @param bool|string $admitted What admit() answered: `'limited'` marks the event that starts dropping
     */
    public function failure(
        string $event,
        Route $route,
        Request $request,
        Document $project,
        Document $user,
        Document $impersonator,
        string $mode,
        string $error,
        int $code,
        string $secret,
        bool|string $admitted = true,
    ): AuditMessage {
        $account = $user->isEmpty() ? $this->user : $user;

        [$identifierType, $identifier] = $this->identifier($request, $project, $secret);

        if (!$account->isEmpty()) {
            // Only what names the account: its name and email would put what the caller submitted in the store.
            $actor = new Document([
                '$id' => $account->getId(),
                '$sequence' => $account->getSequence(),
                'type' => $account->getAttribute('type') ?: ($mode === APP_MODE_ADMIN ? ACTOR_TYPE_ADMIN : ACTOR_TYPE_USER),
            ]);
            $resource = 'user/' . $account->getId();
        } else {
            $actor = new Document([
                '$id' => '',
                'type' => ACTOR_TYPE_GUEST,
                'email' => 'guest.' . $project->getId() . '@service.' . $request->getHostname(),
                'name' => 'Guest',
            ]);
            $resource = $identifier !== '' ? 'identifier/' . $identifier : 'ip/' . $request->getIP();
        }

        // The details the route declares for every request (its `audits.data` label, as the audits shutdown hook
        // merges them), under the failure's. The sign-in method falls back to the route's `auth.type` label.
        $routeData = $route->getLabel('audits.data', []);
        $routeData = \is_array($routeData) ? $routeData : [];
        $method = $route->getLabel('auth.type', '');
        $routeData['method'] ??= \is_string($method) ? $method : '';

        $data = [
            'error' => $error,
            'code' => $code,
            'identifier' => $identifier,
            'identifierType' => $identifier !== '' ? $identifierType : '',
        ];
        if ($admitted === 'limited') {
            $data += ['limited' => true, 'limit' => self::LIMIT, 'window' => self::WINDOW];
        }

        return new AuditMessage(
            event: $event,
            project: $project,
            user: $actor,
            impersonatorUser: $impersonator,
            resource: $resource,
            mode: $mode,
            ip: $request->getIP(),
            userAgent: $request->getUserAgent(''),
            hostname: $request->getHostname(),
            sdk: \strtolower($request->getHeaderLine('x-sdk-name', '')),
            sdkVersion: $request->getHeaderLine('x-sdk-version', ''),
            data: AuditContext::filterData(\array_merge($routeData, $data)),
        );
    }

    /**
     * The first identifier param the caller sent, and its hash. Read from the request rather than
     * the route's params, as the Rust API does: whatever is sent is only ever kept hashed.
     *
     * @return array{0: string, 1: string}
     */
    private function identifier(Request $request, Document $project, string $secret): array
    {
        foreach (self::IDENTIFIERS as $name) {
            $value = $request->getParam($name, '');
            if (!\is_string($value) || \trim($value) === '') {
                continue;
            }
            // Emails are matched case-insensitively at sign-in, so `Ada@` and `ada@` group together.
            $value = $name === 'email' ? \strtolower(\trim($value)) : \trim($value);

            return [$name, self::hash($secret, $project, $value)];
        }

        return ['', ''];
    }
}
