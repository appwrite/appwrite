<?php

namespace Appwrite\Maintenance;

use Appwrite\Event\Message\Delete as DeleteMessage;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Schedule\Occurrence;
use Utopia\Span\Span;

/**
 * Scheduler handler that enqueues active-project maintenance straight onto the deletes queue.
 *
 * When the deletes queue is backed up past the lag ceiling, due batches are skipped rather than piled onto an
 * overloaded queue: maintenance is idempotent and every project comes round again next cycle.
 */
final class ProjectDispatcher
{
    /** The latest due second already published, and the project ids published within it. */
    private int $watermark = 0;

    /** @var array<string, true> */
    private array $published = [];

    public function __construct(
        private readonly DeletePublisher $publisher,
        private readonly int $lag = Sweep::LAG,
    ) {
    }

    /**
     * @param list<Occurrence> $occurrences
     *
     * @throws \RuntimeException when a project is not published, so the tick is not committed and is delivered again
     */
    public function __invoke(array $occurrences): void
    {
        $pending = [];
        foreach ($occurrences as $occurrence) {
            $due = $occurrence->due->getTimestamp();
            if ($due < $this->watermark || ($due === $this->watermark && isset($this->published[$occurrence->id]))) {
                continue;
            }

            $pending[] = $occurrence;
        }

        if ($pending === []) {
            return;
        }

        // The age probe is advisory: if the broker cannot answer it, proceed to enqueue (which will surface real broker failures).
        try {
            $age = $this->publisher->getAge();
            if ($age >= $this->lag) {
                Span::init('schedule.maintenance.backpressure');
                Span::add('maintenance.deletes_age', $age);
                Span::add('occurrence.batch', \count($pending));
                Span::current()?->finish();

                Console::info('maintenance: skipped ' . \count($pending) . ' active project(s) due at ' . $pending[0]->due->getTimestamp() . ' while deletes wait ' . $age . 's');

                return;
            }
        } catch (\Throwable $error) {
            Console::warning('maintenance: could not read deletes queue age: ' . $error->getMessage());
        }

        foreach ($pending as $occurrence) {
            $due = $occurrence->due->getTimestamp();
            if ($due > $this->watermark) {
                $this->watermark = $due;
                $this->published = [];
            }

            $published = $this->publisher->enqueue(new DeleteMessage(
                project: new Document([
                    '$id' => $occurrence->id,
                    '$sequence' => $occurrence->version,
                ]),
                type: DELETE_TYPE_MAINTENANCE,
            ));

            if ($published === false) {
                throw new \RuntimeException('Failed to enqueue maintenance for project ' . $occurrence->id);
            }

            $this->published[$occurrence->id] = true;
        }
    }
}
