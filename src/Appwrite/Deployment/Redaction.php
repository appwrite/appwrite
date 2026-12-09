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

    /**
     * The build key Deployments mints: `ephemeral_` followed by a JWT. It is new
     * for every deployment, so it is matched by shape rather than by value.
     */
    private const string EPHEMERAL_KEY = '/' . API_KEY_EPHEMERAL . '_[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+/';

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

        return \preg_replace(self::EPHEMERAL_KEY, self::MASK, $logs) ?? $logs;
    }
}
