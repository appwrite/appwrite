<?php

declare(strict_types=1);

namespace Utopia\Queue\Tests\E2E;

use PHPUnit\Framework\Attributes\DataProvider;
use Utopia\Queue\Broker\Redis;
use Utopia\Queue\Codec\Json;
use Utopia\Queue\Connection\Redis as Connection;
use Utopia\Queue\Message;
use Utopia\Queue\Queue;

/**
 * Recovery paths for the Redis broker: reap() reclaims claims stranded by a
 * dead worker, retry() requeues the failed list, and both park messages on the
 * dead queue once their attempt count is exhausted. Runs against real Redis.
 */
final class RedisBrokerRecoveryTest extends RedisTestCase
{
    private const string QUEUE = 'recovery';

    private Redis $broker;
    private Queue $queue;

    protected function setUp(): void
    {
        parent::setUp();
        $this->broker = new Redis($this->connection, $this->connection);
        $this->queue = new Queue(self::QUEUE, $this->namespace);
    }

    private function processingSize(): int
    {
        return $this->connection->listSize($this->namespace . '.processing.recovery');
    }

    private function deadSize(): int
    {
        return $this->connection->listSize($this->namespace . '.dead.recovery');
    }

    /**
     * The retry sweep's own list, on its own.
     *
     * getQueueSize(failedJobs: true) sums this with the dead and poison lists --
     * an operator asking what a queue could not get through means all three --
     * so proving a message *moved off* this list needs the list itself.
     */
    private function failedSize(): int
    {
        return $this->connection->listSize($this->namespace . '.failed.recovery');
    }

    private function backdate(string $pid, int $seconds): void
    {
        $key = $this->namespace . '.jobs.recovery.' . $pid;
        $codec = new Json();
        $job = $codec->decode((string) $this->connection->get($key));
        $job['timestamp'] -= $seconds;
        $this->connection->set($key, $codec->encode($job));
    }

    public function testReapRequeuesAStrandedClaim(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->assertSame(1, $this->processingSize(), 'the claim is on the processing list');
        $this->expire('.claims.*');

        $requeued = $this->broker->reap($this->queue, olderThan: 0);

        $this->assertSame(1, $requeued);
        $this->assertSame(0, $this->processingSize(), 'the stranded claim is reclaimed');
        $this->assertSame(1, $this->broker->getQueueSize($this->queue), 'the message is back on the queue');

        $retried = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $retried);
        $this->assertSame(['n' => 1], $retried->getPayload(), 'the payload survives the requeue');
        $this->assertSame(1, $retried->getAttempts(), 'the requeue is counted');
    }

    public function testReapLeavesClaimsYoungerThanTheCutoff(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $this->broker->receive($this->queue, 0);

        $requeued = $this->broker->reap($this->queue, olderThan: 3600);

        $this->assertSame(0, $requeued, 'a possibly in-flight claim is left alone');
        $this->assertSame(1, $this->processingSize());
    }

    public function testReapDropsLegacyClaimsWhosePayloadExpired(): void
    {
        // Pre-ownership-record deliveries could expire while processing.
        $this->connection->leftPush($this->namespace . '.processing.recovery', 'expired-legacy-pid');
        $requeued = $this->broker->reap($this->queue, olderThan: 0);
        $this->assertSame(0, $requeued);
        $this->assertSame(0, $this->processingSize(), 'the unrecoverable legacy claim is pruned');
        $this->assertSame(0, $this->broker->getQueueSize($this->queue));
    }

    public function testReapParksExhaustedClaimsOnTheDeadQueue(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);

        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertSame(0, $claimed->getAttempts());
        $this->expire('.claims.*');

        foreach ([1, 2] as $attempt) {
            $this->broker->reap($this->queue, olderThan: 0);
            $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
            $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
            $this->assertSame($attempt, $claimed->getAttempts());
            $this->expire('.claims.*');
        }

        $requeued = $this->broker->reap($this->queue, olderThan: 0, maxAttempts: 2);

        $this->assertSame(0, $requeued);
        $this->assertSame(0, $this->processingSize());
        $this->assertSame(1, $this->deadSize(), 'the exhausted claim is parked, not looped');
        $this->assertSame(0, $this->broker->getQueueSize($this->queue));
    }

    public function testRetryRequeuesARejectedMessageWithItsAttemptCount(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->broker->reject($this->queue, $claimed);
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->assertSame(1, $this->broker->getQueueSize($this->queue, failedJobs: true));

        $this->broker->retry($this->queue);

        $this->assertSame(0, $this->broker->getQueueSize($this->queue, failedJobs: true));
        $retried = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $retried);
        $this->assertSame(['n' => 1], $retried->getPayload());
        $this->assertSame(1, $retried->getAttempts());
    }

    public function testRetryParksExhaustedMessagesOnTheDeadQueue(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $claimed->setAttempts(3);
        $this->connection->set($this->namespace . '.jobs.recovery.' . $claimed->getPid(), new Json()->encode($claimed->asArray()));
        $this->broker->reject($this->queue, $claimed);

        $this->broker->retry($this->queue, maxAttempts: 3);

        $this->assertSame(0, $this->broker->getQueueSize($this->queue), 'nothing is requeued');
        $this->assertSame(0, $this->failedSize(), 'the sweep is done with it');
        $this->assertSame(1, $this->deadSize(), 'the exhausted message is parked');
        $this->assertSame(1, $this->broker->getQueueSize($this->queue, failedJobs: true), 'and it still counts as work this queue could not get through');
    }

    public function testRetrySkipsEntriesWhosePayloadExpired(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $this->broker->publish($this->queue, ['n' => 2]);
        $first = $this->broker->receive($this->queue, 0)[0] ?? null;
        $second = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $first);
        $this->broker->reject($this->queue, $first);
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $second);
        $this->broker->reject($this->queue, $second);
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $first);
        $this->connection->remove($this->namespace . '.jobs.recovery.' . $first->getPid());

        $this->broker->retry($this->queue);

        $this->assertSame(0, $this->broker->getQueueSize($this->queue, failedJobs: true), 'the expired entry does not block the sweep');
        $this->assertSame(1, $this->broker->getQueueSize($this->queue), 'the recoverable entry is requeued');
    }

    public function testRetryLeavesAJobThatFailsAgainToTheNextSweep(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $this->broker->reject($this->queue, $this->broker->receive($this->queue, 0)[0]);
        $connection = new class ($this->redis->getHost(), $this->redis->getPort()) extends Connection {
            public \Closure $fail;

            public function execute(string $script, array $keys, array $args): mixed
            {
                $result = parent::execute($script, $keys, $args);
                ($this->fail)();

                return $result;
            }
        };
        $connection->fail = function (): void {
            $this->broker->reject($this->queue, $this->broker->receive($this->queue, 0)[0]);
        };

        new Redis($connection, $connection)->retry($this->queue);
        $connection->close();

        $this->assertSame(1, $this->failedSize(), 'the job failed again');
        $this->broker->retry($this->queue);
        $this->assertSame(2, $this->broker->receive($this->queue, 0)[0]->getAttempts(), 'each sweep requeued it once');
    }

    public function testRetryParksEntriesOlderThanTheAgeGate(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->broker->reject($this->queue, $claimed);
        $this->backdate($claimed->getPid(), 3600);

        $this->broker->retry($this->queue, newerThan: 600);

        $this->assertSame(0, $this->broker->getQueueSize($this->queue), 'ancient work is not resurrected');
        $this->assertSame(0, $this->failedSize(), 'the sweep is done with it');
        $this->assertSame(1, $this->deadSize(), 'the ancient entry is parked for inspection');
        $this->assertSame(1, $this->broker->getQueueSize($this->queue, failedJobs: true), 'parking for inspection is not the same as nothing to inspect');
    }

    public function testReapParksClaimsOlderThanTheAgeGate(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->backdate($claimed->getPid(), 3600);
        $this->expire('.claims.*');

        $requeued = $this->broker->reap($this->queue, olderThan: 0, newerThan: 600);

        $this->assertSame(0, $requeued);
        $this->assertSame(0, $this->processingSize());
        $this->assertSame(1, $this->deadSize(), 'the ancient claim is parked, not re-run');
    }

    public function testReapToleratesAClaimSettledMidSweep(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(Message::class, $claimed);

        // The worker commits the claim as the sweep starts inspecting it.
        $settle = fn () => $this->broker->commit($this->queue, $claimed);
        $racing = new class (getenv('REDIS_HOST') ?: '127.0.0.1', (int) (getenv('REDIS_PORT') ?: 16379), $settle) extends Connection {
            public function __construct(string $host, int $port, private ?\Closure $settle)
            {
                parent::__construct($host, $port);
            }

            /** @return array<mixed>|string|null */
            #[\Override]
            public function get(string $key): array|string|null
            {
                $value = parent::get($key);
                if ($this->settle instanceof \Closure) {
                    ($this->settle)();
                    $this->settle = null;
                }
                return $value;
            }
        };

        $requeued = new Redis($racing, $racing)->reap($this->queue, olderThan: 0);

        $this->assertSame(0, $requeued);
        $this->assertSame(0, $this->processingSize(), 'the commit stands');
        $this->assertSame(0, $this->broker->getQueueSize($this->queue), 'no duplicate is enqueued');
    }

    public function testAHeartbeatedClaimIsNeverReaped(): void
    {
        // The failure the heartbeat exists to prevent: a job published long
        // before the cutoff, claimed by a live worker still running it. The
        // timestamp alone reads it as stranded; the claim key says otherwise.
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->backdate($claimed->getPid(), 3600);

        $requeued = $this->broker->reap($this->queue, olderThan: 0);

        $this->assertSame(0, $requeued, 'the live claim is left with its worker');
        $this->assertSame(1, $this->processingSize());
        $this->assertSame(0, $this->broker->getQueueSize($this->queue), 'no duplicate is enqueued');
    }

    public function testExtendRenewsHeartbeatWhileStillOwned(): void
    {
        // Heartbeat expiry permits recovery, but ownership lasts until actual takeover.
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->backdate($claimed->getPid(), 3600);
        $this->expire('.claims.*');

        $this->broker->extend($this->queue, $claimed);

        $this->assertSame(0, $this->broker->reap($this->queue, olderThan: 0));
        $this->broker->commit($this->queue, $claimed);
        $this->assertSame(0, $this->processingSize());
    }

    public function testMaintainReapsTheQueuesThisBrokerServed(): void
    {
        // reapAfter: 0 stands in for a fleet whose every worker heartbeats, so
        // a missing claim key alone marks the worker dead.
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0);
        $broker->publish($this->queue, ['n' => 1]);
        $claimed = $broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->expire('.claims.*');

        $broker->maintain();

        $this->assertSame(0, $this->processingSize(), 'the stranded claim is reclaimed by the sweep');
        $this->assertSame(1, $broker->getQueueSize($this->queue), 'the message is back on the queue');
    }

    /**
     * A processing list left behind by a release without the sweep holds claims
     * months old. The first sweep must park them, not run them all again.
     */
    public function testMaintainParksClaimsOlderThanReapMaxAge(): void
    {
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0, reapMaxAge: 600);
        $broker->publish($this->queue, ['n' => 1]);
        $claimed = $broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->backdate($claimed->getPid(), 3600);
        $this->expire('.claims.*');

        $broker->maintain();

        $this->assertSame(0, $this->processingSize());
        $this->assertSame(1, $this->deadSize(), 'the ancient claim is parked, not re-run');
        $this->assertSame(0, $broker->getQueueSize($this->queue));
    }

    public function testMaintainParksClaimsPastReapMaxAttempts(): void
    {
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0, reapMaxAttempts: 1);
        $broker->publish($this->queue, ['n' => 1]);
        $broker->receive($this->queue, 0);
        $this->expire('.claims.*');

        $broker->maintain();

        $claimed = $broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->assertSame(1, $claimed->getAttempts(), 'the first stranding is recovered');
        $this->expire('.claims.*');
        $this->expire('.reap-lock.*');

        $broker->maintain();

        $this->assertSame(0, $this->processingSize());
        $this->assertSame(1, $this->deadSize(), 'the exhausted claim is parked, not looped');
        $this->assertSame(0, $broker->getQueueSize($this->queue));
    }

    public function testTheReapLockAdmitsOneSweepPerInterval(): void
    {
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0);
        $broker->publish($this->queue, ['n' => 1]);
        $broker->receive($this->queue, 0);

        $broker->maintain();

        // The worker's claim expires while the fleet's sweep lock is held.
        $this->expire('.claims.*');
        $broker->maintain();
        $this->assertSame([], $broker->receive($this->queue, 0));

        $this->expire('.reap-lock.*');
        $broker->maintain();
        $this->assertCount(1, $broker->receive($this->queue, 0));
    }

    public function testMaintainSweepsNothingBeforeTheFirstConsume(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $this->broker->receive($this->queue, 0);
        $this->expire('.claims.*');
        $fresh = new Redis($this->connection, $this->connection, reapAfter: 0);

        $fresh->maintain();

        $this->assertSame([], $fresh->receive($this->queue, 0));
        $fresh->maintain();
        $this->assertCount(1, $fresh->receive($this->queue, 0));
    }

    public function testBoundedReapRecoversOldestClaimsFirst(): void
    {
        foreach (range(1, 6) as $n) {
            $this->broker->publish($this->queue, ['n' => $n]);
        }
        $this->broker->receive($this->queue, 0, 6);
        $this->expire('.claims.*');

        $this->assertSame(2, $this->broker->reap($this->queue, olderThan: 0, limit: 2, scan: 4));
        $recovered = $this->broker->receive($this->queue, 0, 6);
        $this->assertSame([1, 2], array_map(static fn (\Utopia\Queue\Message $m) => $m->getPayload()['n'], $recovered));
    }

    public function testMaintainTracksDistinctDottedQueueIdentities(): void
    {
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0);
        $queues = [new Queue('c', $this->namespace . '.a.b'), new Queue('b.c', $this->namespace . '.a')];
        foreach ($queues as $queue) {
            $broker->publish($queue, ['queue' => $queue->name]);
            $broker->receive($queue, 0);
        }
        $this->expire('*.claims.*');

        $broker->maintain();

        foreach ($queues as $queue) {
            $messages = $broker->receive($queue, 0);
            $this->assertCount(1, $messages);
            $this->assertSame(['queue' => $queue->name], $messages[0]->getPayload());
        }
    }
    public function testPooledMaintenanceRecoversAnExpiredClaim(): void
    {
        $broker = new Redis($this->connection, $this->connection, reapAfter: 0);
        $pool = new \Utopia\Pools\Pool(new \Utopia\Pools\Adapter\Stack(), 'recovery', 1, fn (): Redis => $broker, timeout: 0.0);
        $consumer = new \Utopia\Queue\Broker\Pool(consumer: $pool);
        $broker->publish($this->queue, ['n' => 1]);
        $this->assertCount(1, $consumer->receive($this->queue, 0));
        $this->expire('.claims.*');

        $consumer->maintain();

        $messages = $consumer->receive($this->queue, 0);
        $this->assertCount(1, $messages);
        $this->assertSame(['n' => 1], $messages[0]->getPayload());
        $consumer->commit($this->queue, $messages[0]);
        $this->assertSame([], $consumer->receive($this->queue, 0));
    }

    public function testBoundedReapAdvancesPastLiveClaimsAcrossBrokers(): void
    {
        foreach (range(1, 5) as $n) {
            $this->broker->publish($this->queue, ['n' => $n]);
        }
        $claims = $this->broker->receive($this->queue, 0, 5);

        foreach (\array_slice($claims, 0, 3) as $live) {
            $this->broker->extend($this->queue, $live);
        }

        foreach (\array_slice($claims, 3) as $expired) {
            $this->expire('.claims.' . self::QUEUE . '.' . $expired->getPid());
        }
        // Each window can be scanned by a different winner of the fleet lock.
        foreach ([0, 1, 1] as $recovered) {
            $broker = new Redis($this->connection, $this->connection);
            $this->assertSame($recovered, $broker->reap($this->queue, olderThan: 0, limit: 1, scan: 2));
        }
        $messages = $this->broker->receive($this->queue, 0, 5);
        $this->assertSame([4, 5], array_map(static fn (\Utopia\Queue\Message $message) => $message->getPayload()['n'], $messages));

        // After reaching the head, wrap back to claims that were live before.
        foreach ($messages as $message) {
            $this->broker->commit($this->queue, $message);
        }
        $this->expire('.claims.*');
        $this->assertSame(2, $this->broker->reap($this->queue, olderThan: 0, scan: 2));
    }

    public function testGrowingQueueDoesNotPreventRevisitingExpiredClaims(): void
    {
        foreach (range(1, 4) as $n) {
            $this->broker->publish($this->queue, ['n' => $n]);
        }
        $this->broker->receive($this->queue, 0, 4);
        $this->assertSame(0, $this->broker->reap($this->queue, olderThan: 0, scan: 2));
        $this->expire('.claims.*');

        $recovered = [];
        // Add faster than each sweep can scan; the cycle must still finish.
        foreach (range(1, 3) as $round) {
            foreach (range(1, 4) as $n) {
                $this->broker->publish($this->queue, ['new' => $round * 4 + $n]);
            }
            $this->broker->receive($this->queue, 0, 4);
            $broker = new Redis($this->connection, $this->connection);
            $broker->reap($this->queue, olderThan: 0, scan: 2);
            foreach ($broker->receive($this->queue, 0, 4) as $message) {
                $recovered[] = $message->getPayload()['n'];
                $broker->commit($this->queue, $message);
            }
        }
        sort($recovered);
        $this->assertSame([1, 2, 3, 4], $recovered);
    }

    /**
     * A claim that still has its owner record but whose payload is gone has
     * nothing left to requeue. The sweep used to throw on it -- before saving its
     * cursor -- so every sweep stopped at the same orphan and nothing behind it
     * was ever reaped (production: one error a minute per worker, for weeks).
     */
    public function testReapDropsAnOwnedClaimWhosePayloadIsGoneAndKeepsSweeping(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $this->broker->publish($this->queue, ['n' => 2]);
        $orphan = $this->broker->receive($this->queue, 0)[0] ?? null;
        $stranded = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(Message::class, $orphan);
        $this->assertInstanceOf(Message::class, $stranded);
        $this->expire('.claims.*');
        $this->connection->remove($this->namespace . '.jobs.recovery.' . $orphan->getPid());

        $requeued = $this->broker->reap($this->queue, olderThan: 0);

        $this->assertSame(1, $requeued, 'the sweep reaches the claim behind the orphan');
        $this->assertSame(0, $this->processingSize(), 'the orphan is dropped, not left to block the next sweep');
        $this->assertSame(1, $this->broker->getQueueSize($this->queue), 'only the recoverable message is back on the queue');
        $this->assertNull($this->connection->get($this->namespace . '.owners.recovery.' . $orphan->getPid()));
        $this->assertSame('0', $this->connection->get($this->namespace . '.stats.recovery.processing'));
    }

    /** A payload-less claim whose handler still heartbeats is that handler's to settle. */
    public function testReapLeavesAPayloadlessClaimWhoseHandlerIsAlive(): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(Message::class, $claimed);
        $this->connection->remove($this->namespace . '.jobs.recovery.' . $claimed->getPid());

        $this->assertSame(0, $this->broker->reap($this->queue, olderThan: 0));
        $this->assertSame(1, $this->processingSize(), 'a live handler keeps its claim');

        $this->broker->commit($this->queue, $claimed);
        $this->assertSame(0, $this->processingSize(), 'and settles it itself');
    }

    /**
     * @return \Iterator<string, array{string, ?int}>
     */
    public static function retryDestinationProvider(): \Iterator
    {
        yield 'ready queue' => ['queue', null];
        yield 'dead queue' => ['dead', 0];
    }

    #[DataProvider('retryDestinationProvider')]
    public function testRetryLeavesTheJobFailedWhenItsDestinationIsNotAList(string $destination, ?int $maxAttempts): void
    {
        $this->broker->publish($this->queue, ['n' => 1]);
        $claimed = $this->broker->receive($this->queue, 0)[0] ?? null;
        $this->assertInstanceOf(\Utopia\Queue\Message::class, $claimed);
        $this->broker->reject($this->queue, $claimed);
        $this->redis->set("{$this->namespace}.{$destination}.recovery", 'occupied');

        try {
            $this->broker->retry($this->queue, maxAttempts: $maxAttempts);
            $this->fail('A destination of the wrong type must surface');
        } catch (\RedisException $error) {
            $this->assertStringContainsString('WRONGTYPE', $error->getMessage());
        }

        $this->assertSame([$claimed->getPid()], $this->redis->lRange("{$this->namespace}.failed.recovery", 0, -1), 'the job is still failed');
    }
}
