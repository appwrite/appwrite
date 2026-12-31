<?php

namespace Appwrite\Functions;

use Appwrite\Extend\Exception;
use Utopia\Config\Config;

/**
 * Where each runtime version is in its lifecycle: supported, deprecated,
 * frozen, migrated or removed. The schedule is a JSON object keyed by runtime
 * version:
 *
 *     {"node-16.0": {"deprecatedAt": "2026-12-22", "frozenAt": "2027-02-28",
 *                    "migratedAt": "2027-04-30", "replacement": "node-26"}}
 *
 * It ships with the server as app/config/runtime-stages.json, generated with
 * the docs from the dates they publish. `_APP_COMPUTE_RUNTIME_STAGES` decides
 * what it does: `enabled` reports the stages and enforces them, `announce`
 * only reports them (runtime lists, warnings, the console banner) and refuses
 * nothing, and `disabled`, the default, schedules nothing. A version without
 * an entry, or before its first date, is supported. Stages are evaluated at
 * the time given, so a scheduled date takes effect without a deploy.
 */
final readonly class RuntimeStages
{
    public const string SUPPORTED = 'supported';
    public const string DEPRECATED = 'deprecated';
    public const string FROZEN = 'frozen';
    public const string MIGRATED = 'migrated';
    public const string REMOVED = 'removed';

    /**
     * Each stage after supported, in order, with the schedule field that starts it.
     */
    private const array DATES = [
        self::DEPRECATED => 'deprecatedAt',
        self::FROZEN => 'frozenAt',
        self::MIGRATED => 'migratedAt',
        self::REMOVED => 'removedAt',
    ];

    /**
     * @param array<string, array{dates: array<string, \DateTimeImmutable>, replacement: ?string}> $schedule
     * @param bool $enforced false to report the stages without refusing anything
     */
    private function __construct(private array $schedule, private bool $enforced = true)
    {
    }

    public const string MODE_DISABLED = 'disabled';
    public const string MODE_ANNOUNCE = 'announce';
    public const string MODE_ENABLED = 'enabled';

    /**
     * The schedule for a `_APP_COMPUTE_RUNTIME_STAGES` mode: none when
     * `disabled` (or empty); otherwise the schedule file, where each version
     * in `$overrides` (same format, e.g. an early freeze for an exploited
     * vulnerability) replaces the file's entry, enforced when `enabled` and
     * only reported when `announce`. A missing file or an invalid value throws,
     * so a bad configuration stops the server from starting instead of
     * silently doing nothing.
     */
    public static function load(string $mode, string $file, string $overrides): self
    {
        if ($mode === '' || $mode === self::MODE_DISABLED) {
            return new self([]);
        }
        if ($mode !== self::MODE_ENABLED && $mode !== self::MODE_ANNOUNCE) {
            throw new \InvalidArgumentException("_APP_COMPUTE_RUNTIME_STAGES must be enabled, announce or disabled, not \"{$mode}\".");
        }

        $contents = \is_file($file) ? \file_get_contents($file) : false;
        if ($contents === false) {
            throw new \InvalidArgumentException("_APP_COMPUTE_RUNTIME_STAGES is {$mode}, but the schedule {$file} can't be read.");
        }

        return new self(\array_replace(
            self::fromJson($contents, \basename($file))->schedule,
            self::fromJson($overrides, '_APP_COMPUTE_RUNTIME_STAGES_OVERRIDES')->schedule,
        ), $mode === self::MODE_ENABLED);
    }

    /**
     * Whether stages are enforced (`enabled`), not only reported (`announce`).
     */
    public function enforced(): bool
    {
        return $this->enforced;
    }

    /**
     * Parses a schedule; `$source` names it in errors. An empty value schedules nothing.
     */
    public static function fromJson(string $json, string $source = 'runtime stage schedule'): self
    {
        if (\trim($json) === '') {
            return new self([]);
        }

        try {
            $entries = \json_decode($json, true, 8, JSON_THROW_ON_ERROR);
        } catch (\JsonException $error) {
            throw new \InvalidArgumentException("{$source} is not valid JSON: " . $error->getMessage(), previous: $error);
        }

        if (!\is_array($entries) || \array_is_list($entries) && $entries !== []) {
            throw new \InvalidArgumentException("{$source} must be an object keyed by runtime version.");
        }

        $schedule = [];
        foreach ($entries as $runtime => $entry) {
            if (!\is_array($entry)) {
                throw new \InvalidArgumentException("{$source}[{$runtime}] must be an object.");
            }

            $unknown = \array_diff(\array_keys($entry), [...\array_values(self::DATES), 'replacement']);
            if ($unknown !== []) {
                throw new \InvalidArgumentException("{$source}[{$runtime}] has unknown fields: " . \implode(', ', $unknown) . '.');
            }

            $dates = [];
            $previous = null;
            foreach (self::DATES as $stage => $field) {
                if (!isset($entry[$field])) {
                    continue;
                }

                $date = \is_string($entry[$field]) ? \DateTimeImmutable::createFromFormat('!Y-m-d', $entry[$field], new \DateTimeZone('UTC')) : false;
                if ($date === false || $date->format('Y-m-d') !== $entry[$field]) {
                    throw new \InvalidArgumentException("{$source}[{$runtime}].{$field} must be a date such as 2027-02-01.");
                }
                if ($previous !== null && $date < $previous) {
                    throw new \InvalidArgumentException("{$source}[{$runtime}].{$field} is earlier than the stage before it.");
                }

                $dates[$stage] = $previous = $date;
            }

            $replacement = $entry['replacement'] ?? null;
            if ($replacement !== null && (!\is_string($replacement) || $replacement === '' || $replacement === $runtime)) {
                throw new \InvalidArgumentException("{$source}[{$runtime}].replacement must name another runtime version.");
            }

            $schedule[(string) $runtime] = ['dates' => $dates, 'replacement' => $replacement];
        }

        return new self($schedule);
    }

    /**
     * The schedule this server was started with (`runtime-stages` in the config).
     */
    public static function current(): self
    {
        $stages = Config::getParam('runtime-stages');

        return $stages instanceof self ? $stages : new self([]);
    }

    /**
     * The stage a runtime version is in at a point in time.
     */
    public function stage(string $runtime, \DateTimeInterface $at): string
    {
        $current = self::SUPPORTED;
        foreach ($this->schedule[$runtime]['dates'] ?? [] as $stage => $date) {
            if ($date <= $at) {
                $current = $stage;
            }
        }

        return $current;
    }

    /**
     * Whether a runtime version has reached a stage, or one after it.
     */
    public function reached(string $runtime, string $stage, \DateTimeInterface $at): bool
    {
        $order = [self::SUPPORTED, ...\array_keys(self::DATES)];

        return \array_search($this->stage($runtime, $at), $order, true) >= \array_search($stage, $order, true);
    }

    /**
     * The date a runtime version enters a stage, if one is scheduled.
     */
    public function date(string $runtime, string $stage): ?\DateTimeImmutable
    {
        return $this->schedule[$runtime]['dates'][$stage] ?? null;
    }

    /**
     * The version a runtime version's resources move to at migration, if one is set.
     */
    public function replacement(string $runtime): ?string
    {
        return $this->schedule[$runtime]['replacement'] ?? null;
    }

    /**
     * Whether migration moves a resource on `$from` to `$to`, through each
     * migrated version's replacement. False when stages are only announced.
     */
    public function migrated(string $from, string $to, \DateTimeInterface $at): bool
    {
        $seen = [];
        while ($this->enforced && !isset($seen[$from]) && $this->reached($from, self::MIGRATED, $at)) {
            $seen[$from] = true;
            $from = $this->replacement($from);
            if ($from === null) {
                return false;
            }
            if ($from === $to) {
                return true;
            }
        }

        return false;
    }

    /**
     * The line a build on a deprecated version prints first, saying when such
     * builds stop. Null for any other stage, since a frozen version doesn't
     * build, unless stages are only announced: then a version past its freeze
     * date still builds, and says builds on it will soon be refused.
     */
    public function buildNotice(string $runtime, \DateTimeInterface $at, string $resourceType): ?string
    {
        $stage = $this->stage($runtime, $at);
        $replacement = $this->replacement($runtime);
        $docs = 'See https://appwrite.io/docs/products/' . ($resourceType === 'sites' ? 'sites/runtime-lifecycle' : 'functions/runtimes/lifecycle');

        // Announced stages refuse nothing, so a version past its freeze date still builds.
        if ($stage !== self::SUPPORTED && $stage !== self::DEPRECATED && !$this->enforced) {
            return 'Warning: runtime "' . $runtime . '" has reached its end of life and is frozen, so new builds on it will soon be refused. '
                . 'Switch to a supported version' . ($replacement === null ? '' : ', such as "' . $replacement . '"') . ', now. '
                . $docs;
        }

        if ($stage !== self::DEPRECATED) {
            return null;
        }

        $frozen = $this->date($runtime, self::FROZEN)?->format('F j, Y');

        return 'Warning: runtime "' . $runtime . '" has reached its end of life and is deprecated. '
            . ($frozen === null ? 'New builds on it will be refused once it is frozen. ' : 'From ' . $frozen . ', new builds on it will be refused. ')
            . 'Switch to a supported version' . ($replacement === null ? '' : ', such as "' . $replacement . '"') . ', before then. '
            . $docs;
    }

    /**
     * The versions in `$runtimes` that can still be picked at a point in time, in their order.
     *
     * @param array<string> $runtimes
     * @return list<string>
     */
    public function selectable(array $runtimes, \DateTimeInterface $at): array
    {
        // Announced stages refuse nothing, so every version can still be picked.
        if (!$this->enforced) {
            return \array_values($runtimes);
        }

        return \array_values(\array_filter($runtimes, fn (string $runtime): bool => !$this->reached($runtime, self::DEPRECATED, $at)));
    }

    /**
     * A default version for a new function or site: `$default` when it can be
     * picked, otherwise the newest version of the same runtime that can.
     *
     * @param array<string, array{key: string}> $catalog runtimes by version key, oldest version first
     * @param array<string> $enabled empty enables every runtime in the catalog
     */
    public function pick(string $default, array $catalog, array $enabled, \DateTimeInterface $at): string
    {
        $selectable = $this->selectable(empty($enabled) ? \array_keys($catalog) : $enabled, $at);
        if ($selectable === []) {
            return $default;
        }

        return Runtimes::resolve($default, $catalog, $selectable) ?? $default;
    }

    /**
     * The version detection suggests for a runtime, such as `node-26` for `node`: the newest
     * enabled one that can be picked, else the newest enabled, else the newest in the catalog.
     *
     * @param array<string, array{key: string}> $catalog runtimes by version key, oldest version first
     * @param array<string> $enabled empty enables every runtime in the catalog
     */
    public function latest(string $runtime, array $catalog, array $enabled, \DateTimeInterface $at): ?string
    {
        $selectable = $this->selectable(empty($enabled) ? \array_keys($catalog) : $enabled, $at);

        return ($selectable === [] ? null : Runtimes::latest($runtime, $catalog, $selectable))
            ?? Runtimes::latest($runtime, $catalog, $enabled)
            ?? Runtimes::latest($runtime, $catalog, []);
    }

    /**
     * The version to create a copied function or site on instead of each one in the catalog
     * that can't be picked (not enabled, or deprecated): its replacement, or else the newest
     * version of the same runtime that can be. A version with neither is left out.
     *
     * @param array<string, array{key: string}> $catalog runtimes by version key, oldest version first
     * @param array<string> $enabled empty enables every runtime in the catalog
     * @return array<string, string>
     */
    public function replacements(array $catalog, array $enabled, \DateTimeInterface $at): array
    {
        $selectable = $this->selectable(empty($enabled) ? \array_keys($catalog) : $enabled, $at);
        if ($selectable === []) {
            return [];
        }

        $replacements = [];
        foreach (\array_keys($catalog) as $runtime) {
            if (\in_array($runtime, $selectable, true)) {
                continue;
            }

            foreach ([$this->replacement($runtime), $runtime] as $candidate) {
                $target = $candidate === null ? null : Runtimes::resolve($candidate, $catalog, $selectable);
                if ($target !== null) {
                    $replacements[$runtime] = $target;
                    break;
                }
            }
        }

        return $replacements;
    }

    /**
     * Refuses picking a deprecated version for a new function or site, or
     * switching one to it. Refuses nothing when stages are only announced.
     *
     * @throws Exception
     */
    public function assertSelectable(string $runtime, \DateTimeInterface $at, string $resourceType): void
    {
        if ($this->enforced && $this->reached($runtime, self::DEPRECATED, $at)) {
            throw new Exception(Exception::FUNCTION_RUNTIME_DEPRECATED, $this->reason($runtime, $this->stage($runtime, $at), 'pick a supported version instead', $resourceType));
        }
    }

    /**
     * Refuses building on a frozen version. Refuses nothing when stages are
     * only announced.
     *
     * @throws Exception
     */
    public function assertBuildable(string $runtime, \DateTimeInterface $at, string $resourceType): void
    {
        if ($this->enforced && $this->reached($runtime, self::FROZEN, $at)) {
            throw new Exception(Exception::FUNCTION_RUNTIME_FROZEN, $this->reason($runtime, $this->stage($runtime, $at), 'switch to a supported version to build again', $resourceType));
        }
    }

    /**
     * @param string $resourceType `functions` or `sites`, for the lifecycle page to link
     */
    private function reason(string $runtime, string $stage, string $action, string $resourceType): string
    {
        $since = $this->date($runtime, $stage)?->format('F j, Y');
        $replacement = $this->replacement($runtime);

        return 'Runtime "' . $runtime . '" is ' . $stage . ($since === null ? '' : ' since ' . $since)
            . ' because it has reached its end of life. '
            . \ucfirst($replacement === null ? $action : $action . ', such as "' . $replacement . '"') . '.'
            . ' See https://appwrite.io/docs/products/' . ($resourceType === 'sites' ? 'sites/runtime-lifecycle' : 'functions/runtimes/lifecycle');
    }
}
