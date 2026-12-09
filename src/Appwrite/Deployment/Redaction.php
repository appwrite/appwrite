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

    /** The characters of a JWT: base64url segments joined by dots. */
    private const string JWT_CHARACTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_.';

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
     * whole, then any build key.
     *
     * @param array<string> $secrets
     */
    public static function redact(string $logs, array $secrets): string
    {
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
