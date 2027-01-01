<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Event\Message\Messaging as MessagingMessage;
use Appwrite\Event\Publisher\Messaging as MessagingPublisher;
use Appwrite\Locking\Locks;
use Appwrite\Schedule\Source;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Platform\Action;
use Utopia\Pools\Group;
use Utopia\Schedule\Occurrence;
use Utopia\Schedule\Scheduler;
use Utopia\Schedule\Source\Row;
use Utopia\Schedule\Store\Redis as ClaimStore;
use Utopia\Span\Span;
use Utopia\System\System;
use Utopia\Telemetry\Adapter as Telemetry;

class ScheduleMessages extends Action
{
    public const UPDATE_TIMER = 3; // seconds between reconciliations

    private Locks $locks;

    public function __construct()
    {
        $this
            ->desc('Execute messages scheduled in Appwrite')
            ->inject('publisherForMessaging')
            ->inject('getIsResourceBlocked')
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('telemetry')
            ->inject('locks')
            ->inject('pools')
            ->callback($this->action(...));
    }

    public static function getName(): string
    {
        return 'schedule-messages';
    }

    public function action(MessagingPublisher $publisherForMessaging, callable $getIsResourceBlocked, Database $dbForPlatform, callable $getProjectDB, Telemetry $telemetry, Locks $locks, Group $pools): void
    {
        $this->locks = $locks;

        $source = new Source\Messages($dbForPlatform, $getProjectDB, $getIsResourceBlocked);

        // A Redis failure ends the loop that holds the connection; the pool drops it.
        $pools->get('lock')->use(function (\Redis $redis) use ($source, $telemetry, $publisherForMessaging, $dbForPlatform, $getIsResourceBlocked): void {
            $scheduler = new Scheduler(
                source: $source,
                store: new ClaimStore($redis, self::getName() . ':' . System::getEnv('_APP_REGION', 'default')),
                syncSeconds: self::UPDATE_TIMER,
                telemetry: $telemetry,
                onError: function (\Throwable $error, ?Row $row = null): void {
                    Span::init('schedule.messages.reconcile');
                    if ($row?->data instanceof Document) {
                        Span::add('project.id', (string) $row->data->getAttribute('projectId'));
                        Span::add('resource.id', (string) $row->data->getAttribute('resourceId'));
                        Span::add('schedule.id', $row->data->getId());
                    }
                    Span::current()?->finish(error: $error);
                },
            );

            $scheduler->run(fn (array $occurrences): null => $this->dispatch($occurrences, $publisherForMessaging, $dbForPlatform, $getIsResourceBlocked));
        });

        Span::init('schedule.messages.stopped');
        Span::current()?->finish(error: new \RuntimeException('Scheduler loop returned'));
    }

    protected function updateProjectAccess(Document $project, Database $dbForPlatform): void
    {
        if ($project->isEmpty() || $project->getId() === 'console') {
            return;
        }

        $accessedAt = $project->getAttribute('accessedAt', 0);
        if (DateTime::formatTz(DateTime::addSeconds(new \DateTime(), -APP_PROJECT_ACCESS)) > $accessedAt) {
            $now = DateTime::now();

            // Concurrent occurrences each carry their own project snapshot, so
            // every one of them reads the same stale accessedAt and would write
            // it. The lock keeps that to one write, as the request path does.
            $this->locks->withLock(
                'lock:platform:projects:'.$project->getId().':accessedAt',
                APP_PROJECT_ACCESS,
                function () use ($dbForPlatform, $project, $now): void {
                    // updateDocument never uses cache, so skip the subqueries.
                    $dbForPlatform->skipFilters(
                        fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                            'accessedAt' => $now
                        ])),
                        APP_PROJECTS_SUBQUERIES
                    );
                }
            );

            $project->setAttribute('accessedAt', $now);
        }
    }

    /**
     * @param list<Occurrence> $occurrences
     */
    private function dispatch(array $occurrences, MessagingPublisher $publisherForMessaging, Database $dbForPlatform, callable $getIsResourceBlocked): null
    {
        $batch = \count($occurrences);

        foreach (\array_values($occurrences) as $index => $occurrence) {
            $schedule = $occurrence->payload;

            Span::init('schedule.messages.enqueue');
            $error = null;

            try {
                Span::add('project.id', $schedule['project']->getId());
                Span::add('schedule.id', $schedule['$id'] ?? '');
                Span::add('message.id', (string) ($schedule['resourceId'] ?? ''));
                Span::add('occurrence.due', $occurrence->due->format('c'));
                Span::add('occurrence.late', \round(\microtime(true) - (float) $occurrence->due->format('U.u'), 3));
                Span::add('occurrence.batch', $batch);
                Span::add('occurrence.index', $index);

                // The schedule can outlive the project snapshot used to register it.
                $project = $dbForPlatform->skipFilters(
                    fn () => $dbForPlatform->getDocument('projects', $schedule['project']->getId()),
                    \array_diff(APP_PROJECTS_SUBQUERIES, ['subQueryBlocks'])
                );
                if ($project->isEmpty() || $project->getSequence() !== $schedule['project']->getSequence()) {
                    Span::add('message.skipped', 'project_not_found');
                    continue;
                }
                if ($getIsResourceBlocked($project, RESOURCE_TYPE_MESSAGES, $schedule['resourceId'])) {
                    Span::add('message.skipped', 'resource_blocked');
                    continue;
                }

                $this->updateProjectAccess($project, $dbForPlatform);

                $publisherForMessaging->enqueue(new MessagingMessage(
                    type: MESSAGE_SEND_TYPE_EXTERNAL,
                    project: $schedule['project'],
                    messageId: $schedule['resourceId'],
                ));

                $dbForPlatform->deleteDocument('schedules', $schedule['$id']);
            } catch (\Throwable $th) {
                $error = $th;
            } finally {
                Span::current()?->finish(error: $error);
            }
        }

        return null;
    }
}
