<?php

namespace Utopia\Migration\Sources;

use Utopia\Migration\Exception;
use Utopia\Migration\RateLimitedException;
use Utopia\Migration\Resources\Analytics\Breakdown;
use Utopia\Migration\Resources\Analytics\Browsers;
use Utopia\Migration\Resources\Analytics\Channels;
use Utopia\Migration\Resources\Analytics\Cities;
use Utopia\Migration\Resources\Analytics\Countries;
use Utopia\Migration\Resources\Analytics\Devices;
use Utopia\Migration\Resources\Analytics\EntryPages;
use Utopia\Migration\Resources\Analytics\EventNames;
use Utopia\Migration\Resources\Analytics\ExitPages;
use Utopia\Migration\Resources\Analytics\Hostnames;
use Utopia\Migration\Resources\Analytics\OperatingSystems;
use Utopia\Migration\Resources\Analytics\Pages;
use Utopia\Migration\Resources\Analytics\Regions;
use Utopia\Migration\Resources\Analytics\Sources;
use Utopia\Migration\Resources\Analytics\UtmCampaigns;
use Utopia\Migration\Resources\Analytics\UtmContents;
use Utopia\Migration\Resources\Analytics\UtmMediums;
use Utopia\Migration\Resources\Analytics\UtmSources;
use Utopia\Migration\Resources\Analytics\UtmTerms;
use Utopia\Migration\Resources\Analytics\Visitors;
use Utopia\Migration\Source;
use Utopia\Migration\Sources\Analytics\Mapping;
use Utopia\Migration\Transfer;
use Utopia\Migration\Warning;
use Utopia\Psr7\ContentType;

/**
 * Daily aggregates from the Plausible Stats API v2.
 *
 * @phpstan-import-type Row from Breakdown
 */
class Plausible extends Source
{
    public const ENDPOINT = 'https://plausible.io';

    /**
     * Values kept per day per dimension, by visitors. The rest are dropped with a warning.
     */
    public const TOP_VALUES = 5_000;

    private const PAGE_SIZE = 10_000;

    /**
     * Microseconds between requests. Plausible's burst limit is 60 requests per 10 seconds.
     */
    private const REQUEST_INTERVAL = 200_000;

    /**
     * Seconds a request may wait on 429s before the import fails.
     */
    private const RETRY_LIMIT = 60;

    /**
     * Plausible sends no Retry-After, and its burst window is 10 seconds.
     */
    private const RETRY_DEFAULT = 10;

    /**
     * Retry hint once waiting gives up: Plausible's hourly limit resets within the hour.
     */
    private const RETRY_HOURLY = 3600;

    /**
     * Resource class to Plausible dimension. The totals have no dimension.
     */
    private const DIMENSIONS = [
        Visitors::class => '',
        Pages::class => 'event:page',
        EntryPages::class => 'visit:entry_page',
        ExitPages::class => 'visit:exit_page',
        Sources::class => 'visit:source',
        UtmSources::class => 'visit:utm_source',
        UtmMediums::class => 'visit:utm_medium',
        UtmCampaigns::class => 'visit:utm_campaign',
        Countries::class => 'visit:country',
        // Live stores region names, not codes
        Regions::class => 'visit:region_name',
        Cities::class => 'visit:city_name',
        Devices::class => 'visit:device',
        Browsers::class => 'visit:browser',
        OperatingSystems::class => 'visit:os',
        EventNames::class => 'event:name',
        Hostnames::class => 'event:hostname',
        Channels::class => 'visit:channel',
        UtmContents::class => 'visit:utm_content',
        UtmTerms::class => 'visit:utm_term',
    ];

    private const SESSION_METRICS = ['visitors', 'visits', 'pageviews', 'events', 'bounce_rate', 'visit_duration'];

    /**
     * Plausible refuses session metrics with event dimensions.
     */
    private const EVENT_METRICS = ['visitors', 'pageviews', 'events'];

    /**
     * Not custom events: pageviews are their own type and engagement is internal.
     */
    private const VIEW_EVENTS = ['pageview', 'engagement'];

    /**
     * Plausible refuses event metrics with entry and exit pages.
     */
    private const PAGE_SESSION_METRICS = ['visitors', 'visits', 'bounce_rate', 'visit_duration'];

    private float $requestedAt = 0;

    private Mapping $mapping;

    /**
     * @param string $startDate First day to import, `Y-m-d`
     * @param string $endDate Last day to import, `Y-m-d`
     * @param array<string, string> $cursors Type to the first day, `Y-m-d`, not yet handed over
     */
    public function __construct(
        string $key,
        private readonly string $siteId,
        string $endpoint = self::ENDPOINT,
        private readonly string $startDate = '',
        private readonly string $endDate = '',
        private array $cursors = [],
        ?Mapping $mapping = null,
    ) {
        $this->endpoint = \rtrim($endpoint, '/');
        $this->mapping = $mapping ?? new Mapping();
        $this->headers = [
            'Content-Type' => ContentType::JSON,
            'Authorization' => 'Bearer '.$key,
        ];
    }

    public static function getName(): string
    {
        return 'Plausible';
    }

    /**
     * Type to the first day not yet handed over. A type moves past a chunk only once the
     * destination has returned from that chunk's batch, or at once when the chunk is empty.
     *
     * @return array<string, string>
     */
    public function getCursors(): array
    {
        return $this->cursors;
    }

    /**
     * @return array<string>
     */
    public static function getSupportedResources(): array
    {
        return Transfer::GROUP_ANALYTICS_RESOURCES;
    }

    /**
     * Days with visitors, for every requested type. Also the connection test.
     *
     * @throws \Exception
     */
    public function report(array $resources = [], array $resourceIds = []): array
    {
        // One query seeds every type: a query per dimension would spend 19 of the hourly 600
        $response = $this->query([
            'metrics' => ['visitors'],
            'date_range' => [$this->startDate, $this->endDate],
            'dimensions' => ['time:day'],
        ]);

        /** @var array<array{dimensions: array<string>, metrics: array<int>}> $results */
        $results = $response['results'] ?? [];
        $days = [];
        foreach ($results as $result) {
            if (($result['metrics'][0] ?? 0) > 0) {
                $days[] = $result['dimensions'][0];
            }
        }

        $report = [];
        foreach (\array_keys(self::DIMENSIONS) as $class) {
            $type = $class::getName();
            if (empty($resources) || \in_array($type, $resources, true)) {
                // A resumed type counts only the days from its cursor, so pending drains
                $cursor = $this->cursors[$type] ?? '';
                $report[$type] = \count(\array_filter($days, fn (string $day) => $day >= $cursor));
            }
        }

        return $report;
    }

    protected function exportGroupAnalytics(int $batchSize, array $resources): void
    {
        foreach (self::DIMENSIONS as $class => $dimension) {
            $type = $class::getName();
            if (!\in_array($type, $resources, true)) {
                continue;
            }

            try {
                $this->exportDimension($class, $dimension);
            } catch (RateLimitedException $e) {
                // Not recorded as an error: the caller saves the cursors and runs again later
                throw $e;
            } catch (\Throwable $e) {
                $this->addError(new Exception(
                    $type,
                    Transfer::GROUP_ANALYTICS,
                    message: $e->getMessage(),
                    code: $e->getCode() ?: Exception::CODE_INTERNAL,
                    previous: $e,
                ));

                // Every remaining type would fail the same way, each after its own retries
                if (\in_array($e->getCode(), [Exception::CODE_UNAUTHORIZED, 402, Exception::CODE_FORBIDDEN], true)) {
                    return;
                }
            }
        }
    }

    /**
     * Queries one dimension by day, a month at a time in ascending order, and hands each
     * month over as one batch with one resource per day.
     *
     * @param class-string<Breakdown> $class
     * @throws \Exception
     */
    private function exportDimension(string $class, string $dimension): void
    {
        $type = $class::getName();
        $metrics = match (true) {
            \str_starts_with($dimension, 'event:') => self::EVENT_METRICS,
            \in_array($dimension, ['visit:entry_page', 'visit:exit_page'], true) => self::PAGE_SESSION_METRICS,
            default => self::SESSION_METRICS,
        };

        $from = new \DateTimeImmutable(\max($this->startDate, $this->cursors[$type] ?? ''));
        $end = new \DateTimeImmutable($this->endDate);

        while ($from <= $end) {
            $to = \min($from->modify('last day of this month'), $end);

            /** @var array<string, array<string, Row>> $days */
            $days = [];
            $dropped = [];
            $offset = 0;

            do {
                $response = $this->query([
                    'metrics' => $metrics,
                    'date_range' => [$from->format('Y-m-d'), $to->format('Y-m-d')],
                    'dimensions' => $dimension === '' ? ['time:day'] : ['time:day', $dimension],
                    'filters' => [],
                    'order_by' => [['time:day', 'asc'], ['visitors', 'desc']],
                    'pagination' => ['limit' => self::PAGE_SIZE, 'offset' => $offset],
                ]);
                /** @var array<array{dimensions: array<string|null>, metrics: array<int|float|null>}> $results */
                $results = $response['results'] ?? [];

                foreach ($results as $result) {
                    // Filtered here, as an is_not filter on event:name empties the whole breakdown
                    if ($dimension === 'event:name' && \in_array($result['dimensions'][1] ?? null, self::VIEW_EVENTS, true)) {
                        continue;
                    }

                    $date = (string) $result['dimensions'][0];
                    $values = \array_combine($metrics, $result['metrics']);
                    $value = $dimension === '' ? '' : $this->mapping->map($type, (string) ($result['dimensions'][1] ?? ''));
                    $visits = (int) ($values['visits'] ?? 0);

                    $row = [
                        'value' => $value,
                        'visitors' => (int) ($values['visitors'] ?? 0),
                        'visits' => $visits,
                        'pageviews' => (int) ($values['pageviews'] ?? 0),
                        'events' => (int) ($values['events'] ?? 0),
                        // bounce_rate is a percentage and visit_duration an average, in seconds
                        'bounces' => (int) \round((float) ($values['bounce_rate'] ?? 0) / 100 * $visits),
                        'visit_duration' => (int) \round((float) ($values['visit_duration'] ?? 0) * $visits),
                    ];

                    // Values that map to one (Twitter and X) are summed, so the day keeps one row each
                    if (isset($days[$date][$value])) {
                        foreach (['visitors', 'visits', 'pageviews', 'events', 'bounces', 'visit_duration'] as $metric) {
                            $days[$date][$value][$metric] += $row[$metric];
                        }
                        continue;
                    }

                    if (\count($days[$date] ?? []) >= self::TOP_VALUES) {
                        $dropped[$date] = ($dropped[$date] ?? 0) + 1;
                        continue;
                    }

                    $days[$date][$value] = $row;
                }

                $offset += self::PAGE_SIZE;
            } while (\count($results) === self::PAGE_SIZE);

            // One batch per chunk, so the destination can replace a chunk whole on a retry
            if (!empty($days)) {
                $breakdowns = [];
                foreach ($days as $date => $rows) {
                    $breakdowns[] = new $class((string) $date, \array_values($rows), $from->format('Y-m-d'), $to->format('Y-m-d'));
                }
                $this->callback($breakdowns);
            }

            if (!empty($dropped)) {
                $this->addWarning(new Warning(
                    $type,
                    Transfer::GROUP_ANALYTICS,
                    'Kept the top '.self::TOP_VALUES.' values a day by visitors and dropped '.\array_sum($dropped).' more on '.\count($dropped).' days, from '.\array_key_first($dropped).' to '.\array_key_last($dropped).'.',
                ));
            }

            $from = $to->modify('+1 day');
            $this->cursors[$type] = $from->format('Y-m-d');
        }
    }

    /**
     * @param array<string, mixed> $body
     * @return array<mixed>
     * @throws \Exception
     */
    private function query(array $body): array
    {
        $waited = 0;

        while (true) {
            $elapsed = (int) ((\microtime(true) - $this->requestedAt) * 1_000_000);
            if ($elapsed < self::REQUEST_INTERVAL) {
                \usleep(self::REQUEST_INTERVAL - $elapsed);
            }
            $this->requestedAt = \microtime(true);

            $headers = [];

            try {
                $response = $this->call('POST', '/api/v2/query', [], ['site_id' => $this->siteId, ...$body], $headers);
            } catch (\Exception $error) {
                $status = (int) $error->getCode();
                // At least a second each, so a Retry-After of 0 cannot retry forever
                $wait = \is_numeric($headers['retry-after'] ?? null) ? \max(1, (int) $headers['retry-after']) : self::RETRY_DEFAULT;

                if ($status === Exception::CODE_RATE_LIMITED && $waited + $wait <= self::RETRY_LIMIT) {
                    $waited += $wait;
                    \sleep($wait);
                    continue;
                }

                $decoded = \json_decode($error->getMessage(), true);
                $reason = \is_array($decoded) && \is_string($decoded['error'] ?? null) ? $decoded['error'] : $error->getMessage();

                if ($status === Exception::CODE_RATE_LIMITED) {
                    throw new RateLimitedException(
                        Transfer::GROUP_ANALYTICS,
                        Transfer::GROUP_ANALYTICS,
                        'Plausible rate limit reached and it did not clear within '.self::RETRY_LIMIT.' seconds. The import resumes from where it stopped: '.$reason,
                        \max($wait, self::RETRY_HOURLY),
                        $error,
                    );
                }

                throw new \Exception(match ($status) {
                    Exception::CODE_UNAUTHORIZED => 'Plausible refused the API key or the site ID. Check the key, and that the site "'.$this->siteId.'" belongs to its account: '.$reason,
                    402, Exception::CODE_FORBIDDEN => 'The Plausible account has no Stats API access. On Plausible Cloud, the Stats API is a Business plan feature: '.$reason,
                    Exception::CODE_NOT_FOUND => 'Plausible has no site "'.$this->siteId.'": '.$reason,
                    default => 'Plausible request failed: '.$reason,
                }, $status, $error);
            }

            if (!\is_array($response)) {
                throw new \Exception('Plausible returned a response that is not JSON. Check the instance URL.', Exception::CODE_INTERNAL);
            }

            return $response;
        }
    }

    protected function exportGroupAuth(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupDatabases(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupStorage(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupFunctions(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupMessaging(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupSites(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupIntegrations(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupBackups(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupProjects(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }

    protected function exportGroupDomains(int $batchSize, array $resources): void
    {
        throw new \Exception('Not Implemented');
    }
}
