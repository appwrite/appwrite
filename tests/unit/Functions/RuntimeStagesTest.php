<?php

declare(strict_types=1);

namespace Tests\Unit\Functions;

use Appwrite\Extend\Exception;
use Appwrite\Functions\RuntimeStages;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class RuntimeStagesTest extends TestCase
{
    private const string SCHEDULE = '{
        "node-16.0": {"deprecatedAt": "2026-12-22", "frozenAt": "2027-02-01", "migratedAt": "2027-04-01", "replacement": "node-26"},
        "python-3.9": {"deprecatedAt": "2026-12-22"}
    }';

    private static function at(string $date): \DateTimeImmutable
    {
        return new \DateTimeImmutable($date, new \DateTimeZone('UTC'));
    }

    /**
     * @return array<string, array{string, string, string}>
     */
    public static function stages(): array
    {
        return [
            'before the first date' => ['node-16.0', '2026-12-21T23:59:59', RuntimeStages::SUPPORTED],
            'on the deprecation date' => ['node-16.0', '2026-12-22T00:00:00', RuntimeStages::DEPRECATED],
            'the day before the freeze' => ['node-16.0', '2027-01-31T23:59:59', RuntimeStages::DEPRECATED],
            'on the freeze date' => ['node-16.0', '2027-02-01T00:00:00', RuntimeStages::FROZEN],
            'after migration' => ['node-16.0', '2027-06-01T00:00:00', RuntimeStages::MIGRATED],
            'only deprecation scheduled' => ['python-3.9', '2030-01-01T00:00:00', RuntimeStages::DEPRECATED],
            'not scheduled' => ['node-26', '2030-01-01T00:00:00', RuntimeStages::SUPPORTED],
        ];
    }

    #[DataProvider('stages')]
    public function testStage(string $runtime, string $at, string $stage): void
    {
        $this->assertSame($stage, RuntimeStages::fromJson(self::SCHEDULE)->stage($runtime, self::at($at)));
    }

    public function testEmptyScheduleSupportsEverything(): void
    {
        $stages = RuntimeStages::fromJson('');

        $this->assertSame(RuntimeStages::SUPPORTED, $stages->stage('node-16.0', self::at('2030-01-01')));
        $stages->assertSelectable('node-16.0', self::at('2030-01-01'), 'functions');
        $stages->assertBuildable('node-16.0', self::at('2030-01-01'), 'functions');
        $this->assertSame(RuntimeStages::SUPPORTED, RuntimeStages::fromJson('{}')->stage('node-16.0', self::at('2030-01-01')));
    }

    public function testDatesAndReplacement(): void
    {
        $stages = RuntimeStages::fromJson(self::SCHEDULE);

        $this->assertSame('2027-02-01T00:00:00+00:00', $stages->date('node-16.0', RuntimeStages::FROZEN)?->format(\DATE_ATOM));
        $this->assertNull($stages->date('node-16.0', RuntimeStages::REMOVED));
        $this->assertNull($stages->date('node-26', RuntimeStages::DEPRECATED));
        $this->assertSame('node-26', $stages->replacement('node-16.0'));
        $this->assertNull($stages->replacement('python-3.9'));
    }

    public function testDeprecatedVersionCannotBeSelectedButStillBuilds(): void
    {
        $stages = RuntimeStages::fromJson(self::SCHEDULE);
        $deprecated = self::at('2027-01-15');

        $stages->assertBuildable('node-16.0', $deprecated, 'functions');

        try {
            $stages->assertSelectable('node-16.0', $deprecated, 'sites');
            $this->fail('A deprecated version was selectable.');
        } catch (Exception $error) {
            $this->assertSame(Exception::FUNCTION_RUNTIME_DEPRECATED, $error->getType());
            $this->assertSame(400, $error->getCode());
            $this->assertStringContainsString('"node-16.0" is deprecated since December 22, 2026', $error->getMessage());
            $this->assertStringContainsString('"node-26"', $error->getMessage());
            $this->assertStringContainsString('/docs/products/sites/runtime-lifecycle', $error->getMessage());
        }
    }

    public function testFrozenVersionCannotBuild(): void
    {
        $stages = RuntimeStages::fromJson(self::SCHEDULE);

        try {
            $stages->assertBuildable('node-16.0', self::at('2027-02-01'), 'functions');
            $this->fail('A frozen version could build.');
        } catch (Exception $error) {
            $this->assertSame(Exception::FUNCTION_RUNTIME_FROZEN, $error->getType());
            $this->assertStringContainsString('"node-16.0" is frozen since February 1, 2027', $error->getMessage());
            $this->assertStringContainsString('/docs/products/functions/runtimes/lifecycle', $error->getMessage());
        }
    }

    public function testSelectableDropsDeprecatedVersions(): void
    {
        $stages = RuntimeStages::fromJson(self::SCHEDULE);

        $this->assertSame(['node-16.0', 'node-26'], $stages->selectable(['node-16.0', 'node-26'], self::at('2026-12-21')));
        $this->assertSame(['node-26'], $stages->selectable(['node-16.0', 'node-26'], self::at('2026-12-22')));
    }

    public function testAnnouncedStagesKeepEveryVersionSelectable(): void
    {
        $stages = RuntimeStages::load('announce', $this->schedule(), '');
        $catalog = ['node-16.0' => ['key' => 'node'], 'node-26' => ['key' => 'node']];

        $this->assertSame(['node-16.0', 'node-26'], $stages->selectable(['node-16.0', 'node-26'], self::at('2027-03-01')));
        $this->assertSame('node-16.0', $stages->pick('node-16.0', $catalog, [], self::at('2027-03-01')));
    }

    public function testPickMovesADeprecatedDefaultToTheNewestSelectableVersion(): void
    {
        $stages = RuntimeStages::fromJson('{"node-22": {"deprecatedAt": "2027-04-30"}, "node-26": {"deprecatedAt": "2029-04-30"}}');
        $catalog = ['node-22' => ['key' => 'node'], 'node-24' => ['key' => 'node'], 'node-26' => ['key' => 'node'], 'bun-1.3' => ['key' => 'bun']];
        $deprecated = self::at('2027-05-01');

        $this->assertSame('node-22', $stages->pick('node-22', $catalog, [], self::at('2027-04-29')));
        $this->assertSame('node-26', $stages->pick('node-22', $catalog, [], $deprecated));
        $this->assertSame('node-24', $stages->pick('node-22', $catalog, ['node-22', 'node-24', 'bun-1.3'], $deprecated));
        // Nothing of the same runtime can be picked: the default stays, and creating the site is refused.
        $this->assertSame('node-22', $stages->pick('node-22', $catalog, ['node-22', 'bun-1.3'], $deprecated));
    }

    public function testLatestSkipsDeprecatedVersions(): void
    {
        $stages = RuntimeStages::fromJson('{"node-24": {"deprecatedAt": "2027-04-30"}, "node-26": {"deprecatedAt": "2029-04-30"}}');
        $catalog = ['node-22' => ['key' => 'node'], 'node-24' => ['key' => 'node'], 'node-26' => ['key' => 'node'], 'bun-1.3' => ['key' => 'bun']];
        $deprecated = self::at('2027-05-01');

        $this->assertSame('node-26', $stages->latest('node', $catalog, [], $deprecated));
        $this->assertSame('node-24', $stages->latest('node', $catalog, ['node-22', 'node-24'], self::at('2027-04-29')));
        $this->assertSame('node-22', $stages->latest('node', $catalog, ['node-22', 'node-24'], $deprecated));
        // Nothing of the runtime can be picked: the newest enabled, then the newest in the catalog.
        $this->assertSame('node-24', $stages->latest('node', $catalog, ['node-24', 'bun-1.3'], $deprecated));
        $this->assertSame('node-26', $stages->latest('node', $catalog, ['bun-1.3'], $deprecated));
        $this->assertNull($stages->latest('deno', $catalog, [], $deprecated));
    }

    public function testReplacementsCoverEveryVersionThatCannotBePicked(): void
    {
        $stages = RuntimeStages::fromJson('{
            "node-16.0": {"deprecatedAt": "2026-12-22", "replacement": "node-26"},
            "node-18.0": {"deprecatedAt": "2026-12-22", "replacement": "node-24"},
            "python-3.8": {"deprecatedAt": "2026-12-22"},
            "deno-1.40": {"deprecatedAt": "2026-12-22"}
        }');
        $catalog = [
            'node-16.0' => ['key' => 'node'],
            'node-18.0' => ['key' => 'node'],
            'node-22' => ['key' => 'node'],
            'node-24' => ['key' => 'node'],
            'node-26' => ['key' => 'node'],
            'python-3.8' => ['key' => 'python'],
            'python-3.12' => ['key' => 'python'],
            'deno-1.40' => ['key' => 'deno'],
        ];
        $enabled = ['node-18.0', 'node-22', 'node-26', 'python-3.8', 'python-3.12'];

        // Before any deprecation only versions that aren't enabled are replaced; deno has nothing to move to.
        $this->assertSame(['node-16.0' => 'node-26', 'node-24' => 'node-26'], $stages->replacements($catalog, $enabled, self::at('2026-12-21')));
        // node-18.0's replacement isn't enabled, so it moves to the newest node that is.
        $this->assertSame([
            'node-16.0' => 'node-26',
            'node-18.0' => 'node-26',
            'node-24' => 'node-26',
            'python-3.8' => 'python-3.12',
        ], $stages->replacements($catalog, $enabled, self::at('2026-12-22')));
        $this->assertSame([], RuntimeStages::fromJson('')->replacements($catalog, [], self::at('2026-12-22')));
        $this->assertSame([], $stages->replacements($catalog, ['deno-1.40'], self::at('2026-12-22')));
        // Announced stages refuse nothing, so a deprecated version that is enabled stays.
        $this->assertSame(
            ['node-18.0' => 'node-22', 'node-24' => 'node-22', 'node-26' => 'node-22'],
            RuntimeStages::load('announce', $this->schedule(), '')->replacements($catalog, ['node-16.0', 'node-22', 'python-3.8', 'python-3.12'], self::at('2030-01-01')),
        );
    }

    public function testMigratedFollowsEachMigratedReplacement(): void
    {
        $stages = RuntimeStages::fromJson('{
            "node-16.0": {"migratedAt": "2027-04-30", "replacement": "node-20.0"},
            "node-20.0": {"migratedAt": "2027-10-31", "replacement": "node-26"},
            "python-3.8": {"migratedAt": "2027-04-30"},
            "php-8.0": {"migratedAt": "2027-04-30", "replacement": "php-8.1"},
            "php-8.1": {"migratedAt": "2027-04-30", "replacement": "php-8.0"}
        }');
        $first = self::at('2027-04-30');
        $second = self::at('2027-10-31');

        $this->assertFalse($stages->migrated('node-16.0', 'node-20.0', self::at('2027-04-29')));
        $this->assertTrue($stages->migrated('node-16.0', 'node-20.0', $first));
        $this->assertFalse($stages->migrated('node-16.0', 'node-26', $first));
        $this->assertTrue($stages->migrated('node-16.0', 'node-26', $second));
        $this->assertTrue($stages->migrated('node-16.0', 'node-20.0', $second));
        $this->assertFalse($stages->migrated('node-26', 'node-16.0', $second));
        $this->assertFalse($stages->migrated('node-16.0', 'node-22', $second));
        $this->assertFalse($stages->migrated('node-16.0', 'node-16.0', $second));
        $this->assertFalse($stages->migrated('python-3.8', 'python-3.12', $first));
        $this->assertFalse($stages->migrated('php-8.0', 'php-8.2', $first));
        $this->assertFalse(RuntimeStages::load('announce', $this->schedule(), '')->migrated('node-16.0', 'node-26', self::at('2030-01-01')));
    }

    public function testLoadIsEmptyUnlessEnabled(): void
    {
        $file = $this->schedule();

        foreach (['', 'disabled'] as $mode) {
            $this->assertSame(RuntimeStages::SUPPORTED, RuntimeStages::load($mode, $file, '')->stage('node-16.0', self::at('2030-01-01')));
        }
        $this->assertSame(RuntimeStages::MIGRATED, RuntimeStages::load('enabled', $file, '')->stage('node-16.0', self::at('2030-01-01')));
    }

    public function testAnnounceReportsStagesWithoutRefusingAnything(): void
    {
        $stages = RuntimeStages::load('announce', $this->schedule(), '');
        $frozen = self::at('2027-03-01');

        $this->assertFalse($stages->enforced());
        $this->assertSame(RuntimeStages::FROZEN, $stages->stage('node-16.0', $frozen));
        $this->assertSame('node-26', $stages->replacement('node-16.0'));
        $stages->assertSelectable('node-16.0', $frozen, 'functions');
        $stages->assertBuildable('node-16.0', $frozen, 'sites');

        $this->assertTrue(RuntimeStages::load('enabled', $this->schedule(), '')->enforced());
    }

    public function testOverridesReplaceTheFilesEntryForAVersion(): void
    {
        $stages = RuntimeStages::load('enabled', $this->schedule(), '{"node-22": {"deprecatedAt": "2027-01-01", "frozenAt": "2027-01-15"}, "python-3.9": {}}');

        $this->assertSame(RuntimeStages::FROZEN, $stages->stage('node-22', self::at('2027-01-15')));
        // An empty override takes a version off the schedule.
        $this->assertSame(RuntimeStages::SUPPORTED, $stages->stage('python-3.9', self::at('2030-01-01')));
        $this->assertSame('node-26', $stages->replacement('node-16.0'));
    }

    public function testLoadRefusesAnUnknownModeAndAMissingFile(): void
    {
        foreach ([['enable', $this->schedule()], ['enabled', '/nonexistent/runtime-stages.json'], ['announce', '/nonexistent/runtime-stages.json']] as [$mode, $file]) {
            try {
                RuntimeStages::load($mode, $file, '');
                $this->fail("Loading with {$mode} and {$file} succeeded.");
            } catch (\InvalidArgumentException $error) {
                $this->assertStringContainsString('_APP_COMPUTE_RUNTIME_STAGES', $error->getMessage());
            }
        }
    }

    public function testShippedScheduleIsValid(): void
    {
        // Enforcement loads this file at boot, and refuses to start when it's missing or invalid.
        $stages = RuntimeStages::load('enabled', __DIR__ . '/../../../app/config/runtime-stages.json', '');

        $this->assertSame(RuntimeStages::SUPPORTED, $stages->stage('node-26', self::at('2027-01-01')));
        $this->assertSame(RuntimeStages::FROZEN, $stages->stage('node-16.0', self::at('2027-02-28')));
    }

    private function schedule(): string
    {
        $file = \tempnam(\sys_get_temp_dir(), 'runtime-stages');
        \file_put_contents($file, self::SCHEDULE);

        return $file;
    }

    public function testAnnouncedBuildNoticeOnAFrozenVersion(): void
    {
        $stages = RuntimeStages::load('announce', $this->schedule(), '');

        $this->assertSame(
            'Warning: runtime "node-16.0" has reached its end of life and is frozen, so new builds on it will soon be refused. Switch to a supported version, such as "node-26", now. See https://appwrite.io/docs/products/functions/runtimes/lifecycle',
            $stages->buildNotice('node-16.0', self::at('2027-03-01'), 'functions'),
        );
        $this->assertStringContainsString('is deprecated', (string) $stages->buildNotice('node-16.0', self::at('2027-01-15'), 'functions'));
        $this->assertNull($stages->buildNotice('node-26', self::at('2027-03-01'), 'functions'));
    }

    public function testBuildNoticeOnlyWhileDeprecated(): void
    {
        $stages = RuntimeStages::fromJson(self::SCHEDULE);

        $this->assertNull($stages->buildNotice('node-16.0', self::at('2026-12-21'), 'functions'));
        $this->assertSame(
            'Warning: runtime "node-16.0" has reached its end of life and is deprecated. From February 1, 2027, new builds on it will be refused. Switch to a supported version, such as "node-26", before then. See https://appwrite.io/docs/products/sites/runtime-lifecycle',
            $stages->buildNotice('node-16.0', self::at('2027-01-15'), 'sites'),
        );
        $this->assertStringContainsString('once it is frozen', (string) $stages->buildNotice('python-3.9', self::at('2027-01-15'), 'functions'));
        $this->assertStringContainsString('/docs/products/functions/runtimes/lifecycle', (string) $stages->buildNotice('python-3.9', self::at('2027-01-15'), 'functions'));
        // Frozen versions don't build, so there is nothing to warn about.
        $this->assertNull($stages->buildNotice('node-16.0', self::at('2027-02-01'), 'functions'));
        $this->assertNull($stages->buildNotice('node-26', self::at('2027-01-15'), 'functions'));
    }

    /**
     * @return array<string, array{string}>
     */
    public static function invalidSchedules(): array
    {
        return [
            'not JSON' => ['{node'],
            'a list' => ['["node-16.0"]'],
            'entry not an object' => ['{"node-16.0": "2027-02-01"}'],
            'unknown field' => ['{"node-16.0": {"frozen": "2027-02-01"}}'],
            'not a date' => ['{"node-16.0": {"frozenAt": "February"}}'],
            'a date and time' => ['{"node-16.0": {"frozenAt": "2027-02-01T00:00:00Z"}}'],
            'impossible date' => ['{"node-16.0": {"frozenAt": "2027-02-30"}}'],
            'out of order' => ['{"node-16.0": {"deprecatedAt": "2027-03-01", "frozenAt": "2027-02-01"}}'],
            'replacement is itself' => ['{"node-16.0": {"replacement": "node-16.0"}}'],
            'replacement not a string' => ['{"node-16.0": {"replacement": 26}}'],
        ];
    }

    #[DataProvider('invalidSchedules')]
    public function testInvalidScheduleIsRefused(string $json): void
    {
        $this->expectException(\InvalidArgumentException::class);

        RuntimeStages::fromJson($json);
    }
}
