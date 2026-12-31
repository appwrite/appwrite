<?php

namespace Appwrite\Abuse;

use Appwrite\Utopia\Request;
use Utopia\Database\Document;
use Utopia\Emails\Email;
use Utopia\Http\Route;

/**
 * One rate limit a route declares in its `abuse` label: what the count is kept per, how many hits it may take in a
 * window, what counts as a hit, and who it counts for. Each limit carries its own numbers, so a network key never
 * inherits the tight limit meant for an account key, or the reverse. Nothing resets a limit before its window
 * ends, so no success can clear a count an attacker is running up.
 *
 * ```php
 * ->label('abuse', [
 *     Limit::failures(['projectId', 'url', 'param.email'], 10),
 *     Limit::failures(['projectId', 'url', 'ip'], 100),
 * ])
 * ```
 */
final readonly class Limit
{
    /**
     * What a count can be kept per, besides a request param (`param.<name>`).
     */
    public const array PARTS = ['projectId', 'userId', 'userAgent', 'ip', 'url', 'method', 'chunkId'];

    /**
     * @param list<string> $by
     */
    private function __construct(
        public array $by,
        public int $limit,
        public int $seconds,
        public bool $failures,
        public bool $everyone,
        public bool $successes = false,
    ) {
        if ($by === [] || $limit < 1 || $seconds < 1) {
            throw new \InvalidArgumentException('An abuse limit needs at least one part, a limit and a window of at least 1.');
        }

        // An unknown part would key every request the same, sharing one count across all callers.
        foreach ($by as $part) {
            if (! \in_array($part, self::PARTS, true) && (! \str_starts_with($part, 'param.') || $part === 'param.')) {
                throw new \InvalidArgumentException("Abuse limit part '{$part}' is not one of " . \implode(', ', self::PARTS) . ' or param.<name>.');
            }
        }

        // One abuse store serves every project on the instance, and a user id is project local and chosen by the
        // caller while an email or a phone number is the user's own, so the same value exists in other projects.
        // Without the project, a caller on any project spends the count of that account or address everywhere
        // else. A count also kept per ip only ever counts one caller's own requests, so it needs no project.
        $perCaller = \array_values(\array_filter($by, fn (string $part): bool => $part === 'userId' || \str_starts_with($part, 'param.')));
        if ($perCaller !== [] && ! \in_array('projectId', $by, true) && ! \in_array('ip', $by, true)) {
            throw new \InvalidArgumentException("An abuse limit kept per '" . \implode("', '", $perCaller) . "' must also be kept per 'projectId' or per 'ip'.");
        }
    }

    /**
     * Every request counts.
     *
     * @param list<string> $by
     */
    public static function attempts(array $by, int $limit, int $seconds = 3600, bool $everyone = false): self
    {
        return new self($by, $limit, $seconds, false, $everyone);
    }

    /**
     * Only requests that fail count: each reserves its hit on arrival, atomically, and a request that does not
     * fail gives it back. A busy shared IP is not punished for its successes, and a burst of concurrent requests
     * cannot overshoot.
     *
     * @param list<string> $by
     */
    public static function failures(array $by, int $limit, int $seconds = 3600, bool $everyone = false): self
    {
        return new self($by, $limit, $seconds, true, $everyone);
    }

    /**
     * Only requests that succeed count: each is refused once the window is full, and takes its hit only after it
     * succeeded, so a failed attempt (a weak password, a taken address) costs nothing. Concurrent requests are not
     * counted against each other until they finish, so a burst can overshoot by the requests in flight.
     *
     * @param list<string> $by
     */
    public static function successes(array $by, int $limit, int $seconds = 3600, bool $everyone = false): self
    {
        return new self($by, $limit, $seconds, false, $everyone, true);
    }

    /**
     * Does a request from this caller count against this limit? A caller trusted with throughput, an API key or a
     * privileged console caller, is exempt from the limits that only pace legitimate work. A limit that is the
     * only cap on guesses at a secret the request carries sets `everyone`, and then it counts for every caller:
     * a trusted caller is not trusted with the inbox or handset behind a verification code. Every route that
     * verifies such a secret must set it on each limit kept per a part the caller names, the account or the
     * challenge it points at; `tests/unit/Abuse/RoutesTest.php` holds the registered routes to that.
     */
    public function counts(bool $trusted): bool
    {
        return ! $trusted || $this->everyone;
    }

    /**
     * This limit's count key for one request, from the values() of that request. A part the request does not
     * carry is empty.
     *
     * @param array<string, string> $values
     */
    public function key(array $values): string
    {
        return \implode(',', \array_map(fn (string $part): string => $part . ':' . $this->value($part, $values), $this->by));
    }

    /**
     * A part naming several params, `param.a|b`, is kept per whichever of them the request carries, so a value
     * counts once under either name.
     *
     * @param array<string, string> $values
     */
    private function value(string $part, array $values): string
    {
        if (! \str_starts_with($part, 'param.')) {
            return $values[$part] ?? '';
        }

        foreach (\explode('|', \substr($part, \strlen('param.'))) as $name) {
            if (($values['param.' . $name] ?? '') !== '') {
                return $values['param.' . $name];
            }
        }

        return '';
    }

    /**
     * Every part a limit can be kept per, for one request.
     *
     * @param array<string, mixed> $pathParams
     * @return array<string, string>
     */
    public static function values(Route $route, Request $request, Document $project, Document $user, array $pathParams): array
    {
        $values = [
            'projectId' => (string) $project->getId(),
            'userId' => (string) $user->getId(),
            'userAgent' => (string) $request->getUserAgent(''),
            'ip' => self::network((string) $request->getIP()),
            'url' => $route->getPath(),
            'method' => (string) $request->getMethod(),
            'chunkId' => (string) $request->getContentRangeChunk(APP_LIMIT_UPLOAD_CHUNK_SIZE),
        ];

        // Path params are not part of the request input, and the query must not override them.
        foreach (\array_merge($request->getParams(), $pathParams) as $key => $value) {
            if (! empty($value)) {
                $value = (\is_array($value) || \is_object($value)) ? (string) \json_encode($value) : (string) $value;
                // Sign in matches emails, and directories match usernames, case-insensitively, so the limit must too. On
                // the console the aliases of one inbox (`a.lex+1@gmail.com`, `alex@gmail.com`) share a count too.
                $values['param.' . $key] = match ($key) {
                    'email' => $project->getId() === 'console' ? self::canonical(\strtolower($value)) : \strtolower($value),
                    'username' => \strtolower(\trim($value)),
                    default => $value,
                };
            }
        }

        return $values;
    }

    /**
     * The network an address counts under: an IPv4 address itself, or the /64 of an IPv6 address, as one IPv6
     * client holds the whole /64 and could use a new address for every request. Anything else counts as written.
     */
    private static function network(string $ip): string
    {
        $address = @\inet_pton($ip);
        if ($address === false) {
            return $ip;
        }
        // An IPv4 address seen through a dual-stack socket arrives as ::ffff:a.b.c.d.
        if (\strlen($address) === 16 && \str_starts_with($address, \str_repeat("\0", 10) . "\xff\xff")) {
            $address = \substr($address, 12);
        }
        if (\strlen($address) === 16) {
            return \inet_ntop(\substr($address, 0, 8) . \str_repeat("\0", 8)) . '/64';
        }

        return (string) \inet_ntop($address);
    }

    /**
     * The canonical form of an address, or the address as written when it has none: the route rejects an address
     * it cannot parse, and until then the address counts on its own.
     */
    private static function canonical(string $email): string
    {
        try {
            return (new Email($email))->getCanonical();
        } catch (\Throwable) {
            return $email;
        }
    }
}
