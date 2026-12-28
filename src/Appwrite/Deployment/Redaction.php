<?php

namespace Appwrite\Deployment;

use Utopia\Database\Document;

/**
 * Masks secret material in build output before it is stored.
 *
 * A build sees every variable in plaintext, including the ones marked secret
 * that no API returns, and its own short-lived API key. Build logs are readable
 * with only `functions.read` / `sites.read`, so a build that prints its
 * environment must not publish them.
 */
final class Redaction
{
    public const string MASK = '***';

    /** Shorter lines of a multi-line secret, such as a lone brace, are not masked on their own. */
    private const int MIN_LINE_LENGTH = 8;

    /** The characters of a JWT: base64url segments joined by dots. */
    private const string JWT_CHARACTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.';

    /** Logs stored instead of a build's output once its secrets cannot all be known. */
    public const string HIDDEN = 'Build logs are hidden: a secret variable was changed or deleted after this build started, so its value could not be masked.';

    /**
     * Identifies the secret variables a build receives without carrying their
     * values: their IDs and when each last changed. The build is submitted with
     * it, and redaction compares it with the variables it reads later; a
     * difference means a secret was rotated or deleted in between, and the old
     * value, which the build may still print, is no longer known.
     */
    public static function fingerprint(Document $resource): string
    {
        $secrets = [];
        foreach ([...$resource->getAttribute('varsProject', []), ...$resource->getAttribute('vars', [])] as $variable) {
            if ($variable instanceof Document && $variable->getAttribute('secret', false) === true) {
                $secrets[] = $variable->getId() . '@' . (string) $variable->getUpdatedAt();
            }
        }
        \sort($secrets);

        return \hash('sha256', \implode("\n", $secrets));
    }

    /**
     * The values of a function's or site's secret variables, its own and the
     * project's, as the build receives them.
     *
     * @return list<string>
     */
    public static function secrets(Document $resource): array
    {
        $secrets = [];
        foreach ([...$resource->getAttribute('varsProject', []), ...$resource->getAttribute('vars', [])] as $variable) {
            if (!$variable instanceof Document || $variable->getAttribute('secret', false) !== true) {
                continue;
            }
            $value = (string) $variable->getAttribute('value', '');
            if ($value !== '') {
                $secrets[] = $value;
            }
        }

        return \array_values(\array_unique($secrets));
    }

    /**
     * Replace each secret, longest first so one that contains another is masked
     * whole, then any build key. The lines of a multi-line secret are masked on
     * their own too, as they can arrive in separate log batches.
     *
     * @param array<string> $secrets
     */
    public static function redact(string $logs, array $secrets): string
    {
        foreach ($secrets as $secret) {
            if (\str_contains($secret, "\n")) {
                $lines = \array_map('trim', \explode("\n", $secret));
                \array_push($secrets, ...\array_filter($lines, static fn (string $line): bool => \strlen($line) >= self::MIN_LINE_LENGTH));
            }
        }

        $secrets = \array_values(\array_filter($secrets, static fn (string $secret): bool => $secret !== ''));
        \usort($secrets, static fn (string $a, string $b): int => \strlen($b) <=> \strlen($a));

        if ($secrets !== []) {
            $logs = \str_replace($secrets, self::MASK, $logs);
        }

        return self::redactBuildKeys($logs);
    }

    /**
     * Mask the build key Deployments mints, `ephemeral_` followed by a JWT. It is
     * new for every deployment, so it is matched by shape rather than by value.
     */
    private static function redactBuildKeys(string $logs): string
    {
        $prefix = API_KEY_EPHEMERAL . '_';
        $offset = 0;
        while (($start = \strpos($logs, $prefix, $offset)) !== false) {
            $token = \substr($logs, $start + \strlen($prefix), \strspn($logs, self::JWT_CHARACTERS, $start + \strlen($prefix)));
            // The first three segments are the key; dotted text printed right after it (`.json`) is not
            $segments = \array_slice(\explode('.', $token), 0, 3);
            if (\count($segments) !== 3 || \in_array('', $segments, true)) {
                $offset = $start + \strlen($prefix);
                continue;
            }
            $length = \strlen($prefix) + \strlen(\implode('.', $segments));
            $logs = \substr_replace($logs, self::MASK, $start, $length);
            $offset = $start + \strlen(self::MASK);
        }

        return $logs;
    }
}
