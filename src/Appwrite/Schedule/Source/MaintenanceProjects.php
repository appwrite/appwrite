<?php

namespace Appwrite\Schedule\Source;

use Appwrite\Maintenance\Sweep;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Query;
use Utopia\Schedule\Changes;
use Utopia\Schedule\Clock;
use Utopia\Schedule\Clock\System as SystemClock;
use Utopia\Schedule\Source;
use Utopia\Schedule\Source\Entry;
use Utopia\Schedule\Source\Row;
use Utopia\Schedule\Trigger\Interval;

/**
 * Active projects in a region, each pinned to a deterministic second inside the maintenance period.
 *
 * Anchoring {@see Interval} at each project's hashed offset spreads the cohort evenly across every second
 * of the period instead of bursting every five minutes. Identical offsets share one immutable trigger via
 * {@see \WeakReference} and entries carry no payload (the worker reloads the project by id and verifies
 * its sequence), keeping memory well within the scheduler pod limit.
 */
final class MaintenanceProjects implements Source, Changes
{
    private const int LIMIT = 1000;

    /** @var array<int, \WeakReference<Interval>> */
    private array $triggers = [];

    /**
     * @param list<string> $subqueries project decode filters to skip; only id and sequence are read
     *
     * @throws \InvalidArgumentException when the interval is under one second
     */
    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly int $interval,
        private readonly string $region,
        private readonly int $inactivity = Sweep::INACTIVITY,
        private readonly array $subqueries = APP_PROJECTS_SUBQUERIES,
        private readonly Clock $clock = new SystemClock(),
    ) {
        if ($interval < 1) {
            throw new \InvalidArgumentException('Maintenance interval must be at least 1 second, got ' . $interval);
        }
    }

    #[\Override]
    public function snapshot(): iterable
    {
        foreach ($this->triggers as $offset => $reference) {
            if ($reference->get() === null) {
                unset($this->triggers[$offset]);
            }
        }

        $cutoff = new \DateTimeImmutable('@' . ($this->clock->now()->getTimestamp() - $this->inactivity));

        yield from $this->projects($cutoff);
    }

    #[\Override]
    public function since(\DateTimeImmutable $moment): iterable
    {
        yield from $this->projects($moment, trackActiveFrom: true);
    }

    #[\Override]
    public function make(Row $row): Entry
    {
        $offset = \abs(\crc32($row->id)) % $this->interval;
        $trigger = isset($this->triggers[$offset]) ? $this->triggers[$offset]->get() : null;

        if ($trigger === null) {
            $trigger = new Interval($this->interval, new \DateTimeImmutable('@' . $offset));
            $this->triggers[$offset] = \WeakReference::create($trigger);
        }

        return new Entry($trigger);
    }

    /**
     * @return iterable<Row>
     */
    private function projects(\DateTimeImmutable $accessedSince, bool $trackActiveFrom = false): iterable
    {
        $timezone = new \DateTimeZone(\date_default_timezone_get());
        // accessedAt is stored in the default timezone; convert unix-based moments before formatting.
        $since = \DateTime::createFromImmutable($accessedSince)->setTimezone($timezone);
        $formatted = DateTime::format($since);
        $select = $trackActiveFrom ? ['$id', '$sequence', 'accessedAt'] : ['$id', '$sequence'];

        $limit = self::LIMIT;
        $sum = $limit;
        $latest = null;

        while ($sum === $limit) {
            $queries = [
                Query::limit($limit),
                Query::equal('region', [$this->region]),
                Query::greaterThanEqual('accessedAt', $formatted),
                Query::orderAsc('$sequence'), // accessedAt can be updated during iteration
                Query::select($select),
            ];

            if ($latest !== null) {
                $queries[] = Query::cursorAfter($latest);
            }

            $projects = $this->dbForPlatform->skipFilters(
                fn () => $this->dbForPlatform->find('projects', $queries),
                $this->subqueries,
            );
            $sum = \count($projects);

            foreach ($projects as $project) {
                yield new Row(
                    id: $project->getId(),
                    version: (string) $project->getSequence(),
                    activeFrom: $trackActiveFrom ? $this->moment((string) $project->getAttribute('accessedAt', ''), $timezone) : null,
                );
            }

            $latest = \end($projects) ?: null;
        }
    }

    private function moment(string $stamp, \DateTimeZone $timezone): ?\DateTimeImmutable
    {
        if ($stamp === '') {
            return null;
        }

        try {
            return new \DateTimeImmutable($stamp, $timezone);
        } catch (\Throwable) {
            return null;
        }
    }
}
