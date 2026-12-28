<?php

namespace Appwrite\Functions;

/**
 * Picks runtime versions from the ones a server enables, newest first, so a
 * default that isn't enabled never falls back to an end-of-life version.
 */
final class Runtimes
{
    /**
     * @return list<string> the runtimes in a comma-separated allowlist; empty enables every runtime
     */
    public static function allowList(string $value): array
    {
        return \array_values(\array_filter(\array_map(\trim(...), \explode(',', $value))));
    }

    /**
     * The newest enabled version of a runtime, such as `node-26` for `node`.
     *
     * @param array<string, array{key: string}> $catalog runtimes by version key, oldest version first
     * @param array<string> $enabled empty enables every runtime
     */
    public static function latest(string $runtime, array $catalog, array $enabled): ?string
    {
        $latest = null;

        foreach ($catalog as $key => $config) {
            if ($config['key'] === $runtime && (empty($enabled) || \in_array($key, $enabled, true))) {
                $latest = $key;
            }
        }

        return $latest;
    }

    /**
     * `$version` when it's enabled, otherwise the newest enabled version of the same runtime.
     *
     * @param array<string, array{key: string}> $catalog runtimes by version key, oldest version first
     * @param array<string> $enabled empty enables every runtime
     */
    public static function resolve(string $version, array $catalog, array $enabled): ?string
    {
        if (empty($enabled) || \in_array($version, $enabled, true)) {
            return $version;
        }

        if (!isset($catalog[$version])) {
            return null;
        }

        return self::latest($catalog[$version]['key'], $catalog, $enabled);
    }
}
