<?php

declare(strict_types=1);

namespace Tests\Unit\Maintenance;

use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Maintenance\ProjectDispatcher;
use Appwrite\Schedule\Source\MaintenanceProjects;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Queue\Publisher\Synchronous;
use Utopia\Queue\Queue;
use Utopia\Schedule\Clock\Test as TestClock;
use Utopia\Schedule\Occurrence;
use Utopia\Schedule\Scheduler;
use Utopia\Schedule\Store\Memory as MemoryStore;

require_once __DIR__ . '/../../../app/init.php';

final class ProjectDispatcherTest extends TestCase
{
    private const string QUEUE = 'v1-deletes';

    private const string REGION = 'fra1';

    private \DateTimeImmutable $start;

    private TestClock $clock;

    private string|false $key;

    protected function setUp(): void
    {
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-key');

        $this->start = new \DateTimeImmutable('2026-03-02 06:00:00', new \DateTimeZone('UTC'));
        $this->clock = new TestClock($this->start);
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? '_APP_OPENSSL_KEY_V1' : '_APP_OPENSSL_KEY_V1=' . $this->key);
    }

    public function testActiveProjectsAreDispatchedSpreadAcrossThePeriodAndEvictedWhenInactive(): void
    {
        $interval = 60;
        $seed = [];
        for ($i = 1; $i <= 40; $i++) {
            $seed[] = ['active-' . $i, $i, $this->start->modify('-1 hour'), self::REGION];
        }
        $seed[] = ['inactive-1', 100, $this->start->modify('-40 days'), self::REGION];
        $seed[] = ['other-region', 101, $this->start->modify('-1 hour'), 'syd1'];

        $db = Projects::seed(new Memory(), $seed);
        $source = new MaintenanceProjects($db, $interval, self::REGION, clock: $this->clock);
        $queue = new QueuePublisher($this->clock, rate: 100.0);
        $dispatcher = new ProjectDispatcher(new DeletePublisher($queue, new Queue(self::QUEUE)));

        $scheduler = new Scheduler(
            source: $source,
            store: new MemoryStore(),
            tickSeconds: 1,
            syncSeconds: $interval,
            snapshotSeconds: $interval,
            recoverSeconds: $interval,
            leaseSeconds: 60,
            clock: $this->clock,
        );

        $end = $this->start->getTimestamp() + $interval;
        $this->runUntil($scheduler, $dispatcher, $end);

        $payloads = $queue->payloads(self::QUEUE);
        $ids = \array_map(fn (array $payload): string => (string) ($payload['project']['$id'] ?? ''), $payloads);
        $types = \array_values(\array_unique(\array_column($payloads, 'type')));
        $times = \array_unique(\array_map('intval', $queue->times(self::QUEUE)));

        $this->assertCount(40, $payloads);
        $this->assertSame([DELETE_TYPE_MAINTENANCE], $types);
        $this->assertNotContains('inactive-1', $ids);
        $this->assertNotContains('other-region', $ids);
        $this->assertGreaterThan(15, \count($times), 'dispatches spread across seconds rather than bursting on one tick');

        // Verify sequence is forwarded for worker stale-project protection.
        $sequencesById = [];
        foreach ($payloads as $payload) {
            $sequencesById[(string) $payload['project']['$id']] = (string) ($payload['project']['$sequence'] ?? '');
        }
        $this->assertSame('1', $sequencesById['active-1']);
        $this->assertSame('40', $sequencesById['active-40']);

        // Backdate active-1 past inactivity and run another full cycle: full snapshot evicts it.
        $db->skipFilters(fn (): Document => $db->updateDocument('projects', 'active-1', new Document([
            'accessedAt' => DateTime::format(\DateTime::createFromImmutable($this->start->modify('-40 days'))),
        ])), APP_PROJECTS_SUBQUERIES);

        $before = \count($queue->payloads(self::QUEUE));
        $scheduler->reconcile(true);
        $this->runUntil($scheduler, $dispatcher, $end + $interval);

        $secondCycle = \array_slice($queue->payloads(self::QUEUE), $before);
        $secondIds = \array_map(fn (array $payload): string => (string) ($payload['project']['$id'] ?? ''), $secondCycle);

        $this->assertCount(39, $secondCycle);
        $this->assertNotContains('active-1', $secondIds);
    }

    public function testLateDiscoveryInSyncGapIsCoveredOnNextTick(): void
    {
        $interval = 3600;
        // Pick a project id whose hashed offset lands inside (10s, 55s) past the hour.
        $lateId = '';
        $offset = 0;
        for ($i = 1; $i < 10000; $i++) {
            $candidate = 'late-' . $i;
            $candidateOffset = \abs(\crc32($candidate)) % $interval;
            if ($candidateOffset >= 15 && $candidateOffset <= 50) {
                $lateId = $candidate;
                $offset = $candidateOffset;
                break;
            }
        }
        $this->assertNotSame('', $lateId);

        $db = Projects::seed(new Memory(), []);
        $source = new MaintenanceProjects($db, $interval, self::REGION, clock: $this->clock);
        $queue = new QueuePublisher($this->clock, rate: 100.0);
        $dispatcher = new ProjectDispatcher(new DeletePublisher($queue, new Queue(self::QUEUE)));

        $scheduler = new Scheduler(
            source: $source,
            store: new MemoryStore(),
            tickSeconds: 1,
            syncSeconds: 60,
            snapshotSeconds: 3600,
            recoverSeconds: 300,
            leaseSeconds: 60,
            clock: $this->clock,
        );

        // Initial snapshot at 06:00:00 sees no projects; advance ticks past the project's hashed second.
        $scheduler->reconcile(true);
        $scheduler->tick();
        $scheduler->commit();

        // Project becomes active at 06:00:05 (before its hashed second $offset), but is not synced until 06:01:00.
        $activatedAt = $this->start->modify('+5 seconds');
        $db->skipValidation(function () use ($db, $lateId, $activatedAt): void {
            $db->skipFilters(fn (): Document => $db->createDocument('projects', new Document([
                '$id' => $lateId,
                '$sequence' => '99',
                'name' => $lateId,
                'region' => self::REGION,
                'accessedAt' => DateTime::format(\DateTime::createFromImmutable($activatedAt)->setTimezone(new \DateTimeZone(\date_default_timezone_get()))),
                'teamId' => 'team',
                'teamInternalId' => '1',
                'database' => 'database_db_' . self::REGION,
            ])), APP_PROJECTS_SUBQUERIES);
        });

        // Watermark advances past $offset before the next incremental sync at +60s.
        $this->clock->advance(55);
        $this->assertSame([], $scheduler->tick());
        $scheduler->commit();

        $this->clock->advance(5);
        $scheduler->reconcile();
        $occurrences = $scheduler->tick();
        $dispatcher($occurrences);
        $scheduler->commit();

        $this->assertCount(1, $occurrences);
        $this->assertSame($this->start->getTimestamp() + $offset, $occurrences[0]->due->getTimestamp());
        $this->assertSame(
            [$lateId],
            \array_map(fn (array $payload): string => (string) ($payload['project']['$id'] ?? ''), $queue->payloads(self::QUEUE)),
        );
    }

    public function testBackpressureSkipsDueBatchWhileDeletesQueueLagsAndResumesOnceDrained(): void
    {
        // Prefill 10 messages aged 120s (>= Sweep::LAG = 60s), draining at 1 msg/sec so queue clears in 10s.
        $queue = new QueuePublisher($this->clock, rate: 1.0, prefill: 10, age: 120);
        $dispatcher = new ProjectDispatcher(new DeletePublisher($queue, new Queue(self::QUEUE)));

        $dispatcher([
            new Occurrence('proj-1', $this->start, null, '1'),
            new Occurrence('proj-2', $this->start, null, '2'),
        ]);

        $this->assertSame([], $queue->payloads(self::QUEUE));

        // Advance past drain time so queue age drops to 0.
        $this->clock->advance(15);
        $dispatcher([
            new Occurrence('proj-3', $this->start->modify('+15 seconds'), null, '3'),
        ]);

        $this->assertSame(
            ['proj-3'],
            \array_map(fn (array $payload): string => (string) ($payload['project']['$id'] ?? ''), $queue->payloads(self::QUEUE)),
        );
    }

    public function testRefusedPublishThrowsAndRedeliveredBatchPublishesEachProjectOnce(): void
    {
        $queue = new QueuePublisher($this->clock, 0);
        $queue->refuse = 3; // Third publish fails after first two succeed.
        $dispatcher = new ProjectDispatcher(new DeletePublisher($queue, new Queue(self::QUEUE)));

        $batch = [
            new Occurrence('proj-a', $this->start, null, '1'),
            new Occurrence('proj-b', $this->start, null, '2'),
            new Occurrence('proj-c', $this->start, null, '3'),
            new Occurrence('proj-d', $this->start, null, '4'),
        ];

        $failed = null;
        try {
            $dispatcher($batch);
        } catch (\RuntimeException $error) {
            $failed = $error;
        }

        $this->assertInstanceOf(\RuntimeException::class, $failed);
        $this->assertSame(['proj-a', 'proj-b'], \array_map(fn (array $p): string => $p['project']['$id'], $queue->payloads(self::QUEUE)));

        // Redelivering the same batch after recovery publishes only the remaining projects.
        $queue->refuse = null;
        $dispatcher($batch);

        $this->assertSame(
            ['proj-a', 'proj-b', 'proj-c', 'proj-d'],
            \array_map(fn (array $p): string => $p['project']['$id'], $queue->payloads(self::QUEUE)),
        );
    }

    public function testUnreadableQueueAgeDoesNotStopDispatch(): void
    {
        $publisher = new class () implements Synchronous {
            /** @var list<array<string, mixed>> */
            public array $published = [];

            #[\Override]
            public function publish(Queue $queue, array $payload): bool
            {
                $this->published[] = $payload;
                return true;
            }

            #[\Override]
            public function publishMany(Queue $queue, array $payloads): bool
            {
                return true;
            }

            #[\Override]
            public function retry(Queue $queue, ?int $limit = null): void
            {
            }

            #[\Override]
            public function getQueueSize(Queue $queue, bool $failedJobs = false): int
            {
                return 0;
            }

            #[\Override]
            public function getQueueAge(Queue $queue): int
            {
                throw new \RuntimeException('broker probe failed');
            }

            #[\Override]
            public function getFailedCount(Queue $queue): int
            {
                return 0;
            }
        };

        $dispatcher = new ProjectDispatcher(new DeletePublisher($publisher, new Queue(self::QUEUE)));
        $dispatcher([new Occurrence('proj-1', $this->start, null, '7')]);

        $this->assertCount(1, $publisher->published);
        $this->assertSame('proj-1', $publisher->published[0]['project']['$id']);
        $this->assertSame('7', $publisher->published[0]['project']['$sequence']);
        $this->assertSame(DELETE_TYPE_MAINTENANCE, $publisher->published[0]['type']);
    }

    private function runUntil(Scheduler $scheduler, ProjectDispatcher $dispatcher, int $until): void
    {
        $scheduler->reconcile(true);

        while ($this->clock->now()->getTimestamp() <= $until) {
            $occurrences = $scheduler->tick();
            if ($occurrences !== []) {
                $dispatcher($occurrences);
            }
            $scheduler->commit();
            $this->clock->advance(1);
        }
    }
}
