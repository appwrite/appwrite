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
     * The runtimes each allowlist enables or, when one is empty, the ones the JSON file at
     * `$file` lists for it: `{"functions": {"node": ["22", "24"]}, "sites": {"static": ["1"]}}`.
     * An empty list enables every runtime, so a file that can't give one is an error.
     *
     * @return array{functions: list<string>, sites: list<string>}
     */
    public static function enabled(string $functions, string $sites, string $file): array
    {
        $enabled = ['functions' => self::allowList($functions), 'sites' => self::allowList($sites)];
        if ($file === '' || ($enabled['functions'] !== [] && $enabled['sites'] !== [])) {
            return $enabled;
        }

        $contents = \is_readable($file) ? \file_get_contents($file) : false;
        if ($contents === false) {
            throw new \RuntimeException("Can't read the enabled runtimes file {$file}.");
        }
        $lists = \json_decode($contents, true, 512, JSON_THROW_ON_ERROR);

        foreach ($enabled as $kind => $list) {
            if ($list !== []) {
                continue;
            }
            $runtimes = \is_array($lists) ? ($lists[$kind] ?? null) : null;
            if (!\is_array($runtimes) || $runtimes === []) {
                throw new \RuntimeException("{$file} must map \"{$kind}\" to each runtime's enabled versions.");
            }
            foreach ($runtimes as $runtime => $versions) {
                if (!\is_array($versions) || $versions === []) {
                    throw new \RuntimeException("{$file} lists no versions for {$kind} runtime \"{$runtime}\".");
                }
                foreach ($versions as $version) {
                    if (!\is_string($version) || $version === '') {
                        throw new \RuntimeException("{$file} lists an invalid version for {$kind} runtime \"{$runtime}\".");
                    }
                    $enabled[$kind][] = $runtime . '-' . $version;
                }
            }
        }

        return $enabled;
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
