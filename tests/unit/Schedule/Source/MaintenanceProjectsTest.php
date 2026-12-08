<?php

declare(strict_types=1);

namespace Tests\Unit\Schedule\Source;

use Appwrite\Maintenance\Sweep;
use Appwrite\Schedule\Source\MaintenanceProjects;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Maintenance\Projects;
use Utopia\Database\Adapter\Memory;
use Utopia\Schedule\Clock\Test as TestClock;
use Utopia\Schedule\Source\Row;
use Utopia\Schedule\Trigger\Interval;
use Utopia\Schedule\Trigger\Shifted;

require_once __DIR__ . '/../../../../app/init.php';

final class MaintenanceProjectsTest extends TestCase
{
    private const string REGION = 'fra1';

    private \DateTimeImmutable $now;

    private TestClock $clock;

    private string|false $key;

    protected function setUp(): void
    {
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-key');

        $this->now = new \DateTimeImmutable('2026-03-02 12:00:00', new \DateTimeZone('UTC'));
        $this->clock = new TestClock($this->now);
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? '_APP_OPENSSL_KEY_V1' : '_APP_OPENSSL_KEY_V1=' . $this->key);
    }

    public function testSnapshotListsOnlyActiveProjectsInRegionWithSequenceVersion(): void
    {
        $db = Projects::seed(new Memory(), [
            ['active-fresh', 10, $this->now->modify('-1 hour'), self::REGION],
            ['active-edge', 20, $this->now->modify('-' . Sweep::INACTIVITY . ' seconds'), self::REGION],
            ['inactive-old', 30, $this->now->modify('-' . (Sweep::INACTIVITY + 1) . ' seconds'), self::REGION],
            ['inactive-null', 40, null, self::REGION],
            ['other-region', 50, $this->now->modify('-1 hour'), 'syd1'],
        ]);

        $source = new MaintenanceProjects($db, 3600, self::REGION, clock: $this->clock);
        $rows = \iterator_to_array($source->snapshot(), false);

        $this->assertSame(['active-fresh', 'active-edge'], \array_map(fn (Row $row): string => $row->id, $rows));
        $this->assertSame(['10', '20'], \array_map(fn (Row $row): string => $row->version, $rows));
        $this->assertSame([null, null], \array_map(fn (Row $row): ?\DateTimeImmutable => $row->activeFrom, $rows));
    }

    public function testSinceListsOnlyProjectsAccessedAtOrAfterMoment(): void
    {
        $exactAt = $this->now->modify('-1 minute');
        $newerAt = $this->now->modify('-10 seconds');

        $db = Projects::seed(new Memory(), [
            ['earlier', 1, $this->now->modify('-2 minutes'), self::REGION],
            ['exact', 2, $exactAt, self::REGION],
            ['newer', 3, $newerAt, self::REGION],
            ['other-region', 4, $newerAt, 'nyc3'],
        ]);

        $source = new MaintenanceProjects($db, 3600, self::REGION, clock: $this->clock);
        $rows = \iterator_to_array($source->since($exactAt), false);

        $this->assertSame(['exact', 'newer'], \array_map(fn (Row $row): string => $row->id, $rows));
        $this->assertSame(
            [$exactAt->getTimestamp(), $newerAt->getTimestamp()],
            \array_map(fn (Row $row): ?int => $row->activeFrom?->getTimestamp(), $rows),
        );
    }

    public function testSnapshotPaginatesBeyondOnePage(): void
    {
        $seed = [];
        for ($i = 1; $i <= 1050; $i++) {
            $seed[] = ['project-' . $i, $i, $this->now->modify('-5 minutes'), self::REGION];
        }

        $db = Projects::seed(new Memory(), $seed);
        $source = new MaintenanceProjects($db, 3600, self::REGION, clock: $this->clock);
        $rows = \iterator_to_array($source->snapshot(), false);

        $this->assertCount(1050, $rows);
        $this->assertSame('project-1', $rows[0]->id);
        $this->assertSame('project-1050', $rows[1049]->id);
    }

    public function testMakeSpreadsProjectsDeterministicallyMatchesShiftedAndSharesTriggers(): void
    {
        $interval = 60;
        $db = Projects::seed(new Memory(), []);
        $source = new MaintenanceProjects($db, $interval, self::REGION, clock: $this->clock);
        $other = new MaintenanceProjects($db, $interval, self::REGION, clock: $this->clock);

        $start = new \DateTimeImmutable('2026-03-02 06:00:00 UTC');
        $end = $start->modify('+' . $interval . ' seconds');

        $entriesByOffset = [];
        $distinctDues = [];

        for ($i = 1; $i <= 120; $i++) {
            $id = 'project-' . $i;
            $row = new Row(id: $id, version: (string) $i);
            $entry = $source->make($row);
            $repeat = $other->make($row);

            $this->assertNull($entry->payload);

            $dues = $entry->trigger->occurrencesBetween($start, $end);
            $expected = (new Shifted(new Interval($interval), \abs(\crc32($id)) % $interval))->occurrencesBetween($start, $end);

            $this->assertCount(1, $dues);
            $this->assertSame($expected[0]->getTimestamp(), $dues[0]->getTimestamp());
            $this->assertSame($dues[0]->getTimestamp(), $repeat->trigger->occurrencesBetween($start, $end)[0]->getTimestamp());

            $offset = \abs(\crc32($id)) % $interval;
            if (isset($entriesByOffset[$offset])) {
                $this->assertSame($entriesByOffset[$offset]->trigger, $entry->trigger, 'projects sharing an offset reuse one Interval instance');
            } else {
                $entriesByOffset[$offset] = $entry;
            }

            $distinctDues[$dues[0]->getTimestamp()] = true;
        }

        $this->assertGreaterThan(30, \count($distinctDues), 'projects spread across seconds instead of clumping on one slot');
    }

    public function testIntervalUnderOneSecondIsRefused(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new MaintenanceProjects(Projects::seed(new Memory(), []), 0, self::REGION);
    }
}
