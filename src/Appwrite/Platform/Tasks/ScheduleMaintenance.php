<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Maintenance\Cohort;
use Appwrite\Maintenance\Cycle;
use Appwrite\Maintenance\Loop;
use Appwrite\Maintenance\ProjectDispatcher;
use Appwrite\Schedule\Source\MaintenanceProjects;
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

/**
 * Schedules maintenance of the active projects. apps/task-schedule-maintenance schedules the inactive ones.
 */
class ScheduleMaintenance extends Action
{
    private const string POOL = 'lock';

    private const string KEY = 'schedule-maintenance-active-';

    private const string PERIOD = '86400';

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
            ->desc('Schedule maintenance for every active project, spread across a cycle')
            ->inject('dbForPlatform')
            ->inject('publisherForDeletes')
            ->inject('pools')
            ->inject('telemetry')
            ->callback($this->action(...));
    }

    /**
     * @throws \InvalidArgumentException when the interval is not a whole number of seconds of at least 1
     */
    public static function cycle(): Cycle
    {
        return Cycle::parse(System::getEnv('_APP_MAINTENANCE_INTERVAL', self::PERIOD));
    }

    public function action(
        Database $dbForPlatform,
        DeletePublisher $publisherForDeletes,
        Group $pools,
        Telemetry $telemetry,
    ): void {
        $loop = self::loop(self::cycle(), $dbForPlatform, $publisherForDeletes, $telemetry);

        // Stopping releases the claim once the running tick commits, so a rollout does not pause publishing for a lease.
        foreach (self::SIGNALS as $signal) {
            Process::signal($signal, $loop->stop(...));
        }

        $this->run($loop, $pools);

        // A listener keeps the event loop, and with it the process, alive.
        foreach (self::SIGNALS as $signal) {
            Process::signal($signal, null);
        }
    }

    public static function loop(
        Cycle $cycle,
        Database $dbForPlatform,
        DeletePublisher $publisherForDeletes,
        Telemetry $telemetry,
    ): Loop {
        // Kept across runs: a release at the end of a run can itself fail, and a new token would sit out the stale claim.
        $token = \gethostname() . ':' . \getmypid() . ':' . \bin2hex(\random_bytes(4));
        $source = new MaintenanceProjects($dbForPlatform, $cycle->period, System::getEnv('_APP_REGION', 'default'));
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

    public function run(Loop $loop, Group $pools): void
    {
        $key = self::KEY . System::getEnv('_APP_REGION', 'default');

        while (!$loop->stopped()) {
            try {
                $pools->get(self::POOL)->use(fn (\Redis $redis) => $loop->run(new RedisStore($redis, $key)));
            } catch (\Throwable $error) {
                Span::init('schedule.maintenance.error');
                Span::add('cohort', Cohort::Active->value);
                Span::current()?->finish(error: $error);

                Console::error('schedule maintenance (active): ' . $error->getMessage());
            }

            $loop->pause(self::BACKOFF);
        }
    }
}
