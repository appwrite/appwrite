<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\Maintenance as MaintenancePublisher;
use Appwrite\Maintenance\Cohort;
use Appwrite\Maintenance\Cycle;
use Appwrite\Maintenance\Dispatcher;
use Appwrite\Maintenance\Loop;
use Appwrite\Maintenance\ProjectDispatcher;
use Appwrite\Schedule\Source\MaintenanceProjects;
use Swoole\Coroutine;
use Swoole\Coroutine\WaitGroup;
use Swoole\Process;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Platform\Action;
use Utopia\Pools\Group;
use Utopia\Schedule\Scheduler;
use Utopia\Schedule\Store;
use Utopia\Schedule\Store\Redis as RedisStore;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;

class ScheduleMaintenance extends Action
{
    private const string POOL = 'lock';

    private const string KEY = 'schedule-maintenance-';

    private const string PERIOD = '86400';

    private const string INACTIVE_PERIOD = '604800';

    private const int SYNC = 60;

    private const int SNAPSHOT = 3600;

    private const int BACKOFF = 60;

    private const array SIGNALS = [SIGTERM, SIGINT];

    public static function getName(): string
    {
        return 'schedule-maintenance';
    }

    public function __construct()
    {
        $this
            ->desc('Schedule maintenance for every project, spread across each cohort\'s cycle')
            ->inject('dbForPlatform')
            ->inject('publisherForDeletes')
            ->inject('publisherForMaintenance')
            ->inject('pools')
            ->inject('telemetry')
            ->callback($this->action(...));
    }

    /**
     * The cohorts this process schedules. The Rust scheduler (apps/task-schedule-maintenance) can publish the inactive
     * one from the same claim, so _APP_MAINTENANCE_INACTIVE_LOOP=disabled leaves it to that one alone.
     *
     * @return list<Cohort>
     */
    public static function cohorts(): array
    {
        if (System::getEnv('_APP_MAINTENANCE_INACTIVE_LOOP', 'enabled') === 'disabled') {
            return [Cohort::Active];
        }

        return Cohort::cases();
    }

    /**
     * Active projects come round once per _APP_MAINTENANCE_INTERVAL, inactive ones once per
     * _APP_MAINTENANCE_INACTIVE_INTERVAL.
     *
     * @throws \InvalidArgumentException when the interval is not a whole number of seconds of at least 1
     */
    public static function cycle(Cohort $cohort): Cycle
    {
        return Cycle::parse(match ($cohort) {
            Cohort::Active => System::getEnv('_APP_MAINTENANCE_INTERVAL', self::PERIOD),
            Cohort::Inactive => System::getEnv('_APP_MAINTENANCE_INACTIVE_INTERVAL', self::INACTIVE_PERIOD),
        });
    }

    public function action(
        Database $dbForPlatform,
        DeletePublisher $publisherForDeletes,
        MaintenancePublisher $publisherForMaintenance,
        Group $pools,
        Telemetry $telemetry,
    ): void {
        $loops = [];
        foreach (self::cohorts() as $cohort) {
            $loops[] = [
                $cohort,
                self::loop($cohort, self::cycle($cohort), $dbForPlatform, $publisherForDeletes, $publisherForMaintenance, $telemetry),
            ];
        }

        // Stopping releases the claims once the running ticks commit, so a rollout does not pause publishing for a lease.
        foreach (self::SIGNALS as $signal) {
            Process::signal($signal, function () use ($loops): void {
                foreach ($loops as [, $loop]) {
                    $loop->stop();
                }
            });
        }

        $group = new WaitGroup();
        foreach ($loops as [$cohort, $loop]) {
            $group->add();
            Coroutine::create(function () use ($group, $cohort, $loop, $pools): void {
                try {
                    $this->run($loop, $cohort, $pools);
                } finally {
                    $group->done();
                }
            });
        }
        $group->wait();

        // A listener keeps the event loop, and with it the process, alive.
        foreach (self::SIGNALS as $signal) {
            Process::signal($signal, null);
        }
    }

    public static function loop(
        Cohort $cohort,
        Cycle $cycle,
        Database $dbForPlatform,
        DeletePublisher $publisherForDeletes,
        MaintenancePublisher $publisherForMaintenance,
        Telemetry $telemetry,
    ): Loop {
        $region = System::getEnv('_APP_REGION', 'default');
        // Kept across runs: a release at the end of a run can itself fail, and a new token would sit out the stale claim.
        $token = \gethostname() . ':' . \getmypid() . ':' . \bin2hex(\random_bytes(4));

        if ($cohort === Cohort::Active) {
            $source = new MaintenanceProjects($dbForPlatform, $cycle->period, $region);
            $dispatcher = new ProjectDispatcher($publisherForDeletes);

            return new Loop(
                factory: fn (Store $store): Scheduler => new Scheduler(
                    source: $source,
                    store: $store,
                    tickSeconds: Cycle::TICK,
                    syncSeconds: \min($cycle->period, self::SYNC),
                    snapshotSeconds: \min($cycle->period, self::SNAPSHOT),
                    recoverSeconds: \min($cycle->period, Cycle::INTERVAL),
                    leaseSeconds: Cycle::LEASE,
                    token: $token,
                    telemetry: $telemetry,
                    onError: function (\Throwable $error): void {
                        Span::init('schedule.maintenance.reconcile');
                        Span::add('cohort', Cohort::Active->value);
                        Span::current()?->finish(error: $error);

                        Console::error('schedule maintenance (active): ' . $error->getMessage());
                    },
                ),
                handler: $dispatcher(...),
            );
        }

        $dispatcher = new Dispatcher($publisherForMaintenance, $cycle, $region, $cohort);

        return new Loop(
            factory: fn (Store $store): Scheduler => $cycle->scheduler($store, $token, $telemetry),
            handler: $dispatcher(...),
        );
    }

    public function run(Loop $loop, Cohort $cohort, Group $pools): void
    {
        // Each cohort keeps its own watermark and leader claim. The inactive cohort keeps the key it had alone.
        $key = self::KEY . ($cohort === Cohort::Inactive ? '' : $cohort->value . '-') . System::getEnv('_APP_REGION', 'default');

        while (!$loop->stopped()) {
            try {
                $pools->get(self::POOL)->use(fn (\Redis $redis) => $loop->run(new RedisStore($redis, $key)));
            } catch (\Throwable $error) {
                Span::init('schedule.maintenance.error');
                Span::add('cohort', $cohort->value);
                Span::current()?->finish(error: $error);

                Console::error('schedule maintenance (' . $cohort->value . '): ' . $error->getMessage());
            }

            $loop->pause(self::BACKOFF);
        }
    }
}
