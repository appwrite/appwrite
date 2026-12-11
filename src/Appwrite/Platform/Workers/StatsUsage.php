<?php

namespace Appwrite\Platform\Workers;

use Appwrite\Detector\Detector;
use Appwrite\Event\Message\ProjectContext;
use Appwrite\Usage\Connection;
use Appwrite\Usage\Metrics;
use Swoole\Timer;
use Utopia\Console\Console;
use Utopia\Platform\Action;
use Utopia\Queue\Message;
use Utopia\Usage\Accumulator;
use Utopia\Usage\Usage;
use Utopia\UserAgent\UserAgent;

class StatsUsage extends Action
{
    /**
     * Messages fold into one batch, written this long after the batch opens.
     * Each ClickHouse insert is a new part sorted into every projection and
     * merged again later, so an insert per message kept small servers busy.
     * A stopping worker waits for the batch, so this stays under Docker's
     * 10 second stop timeout.
     */
    private const int FLUSH_DELAY_MS = 5_000;

    /**
     * How long a batch whose insert failed waits before the next attempt.
     * Until it is written, the worker refuses messages so they stay in the
     * queue instead of piling up in memory. Only the first retry runs on a
     * timer; later ones run on the next message after this delay, so a
     * stopping worker waits for at most one retry and stays under Docker's
     * stop timeout.
     */
    private const int RETRY_DELAY_MS = 5_000;

    /**
     * The open batch, one accumulator per minute of event time. A folded event
     * keeps the earliest time it absorbed, so events from different minutes
     * must not share one, or usage slides into an earlier minute, hour or day.
     *
     * @var array<int, Accumulator>
     */
    private array $accumulators = [];

    /**
     * Batches whose insert failed, kept for the next attempt.
     *
     * @var list<Accumulator>
     */
    private array $retained = [];

    private bool $retryScheduled = false;

    private float $failedAt = 0.0;

    public static function getName(): string
    {
        return 'stats-usage';
    }

    public function __construct()
    {
        $this
            ->desc('Stats usage worker')
            ->inject('message')
            ->inject('projectContext')
            ->inject('usageConnection')
            ->inject('usageMetrics')
            ->callback($this->action(...));
    }

    public function action(Message $message, ProjectContext $projectContext, Connection $usageConnection, Metrics $usageMetrics): void
    {
        if (!$usageConnection->isEnabled()) {
            return;
        }
        if (!$usageConnection->isReady()) {
            throw new \RuntimeException('Usage schema is not ready');
        }

        $payload = $message->getPayload();
        if ($payload === []) {
            throw new \RuntimeException('Missing payload');
        }

        if ($this->retained !== []) {
            if ((\microtime(true) - $this->failedAt) * 1000 >= self::RETRY_DELAY_MS) {
                $this->write();
            }
            if ($this->retained !== []) {
                throw new \RuntimeException('Usage events are not being written; refusing the message until the retained events are written');
            }
        }

        $tenant = $projectContext->sequence;
        if ($tenant === '') {
            Console::warning('Skipping usage event write: project has no sequence');
            return;
        }

        try {
            if ($this->accumulators === []) {
                // One-shot rather than a tick: a pending timer keeps the worker's
                // event loop alive only until it fires, so shutdown still writes it.
                Timer::after(self::FLUSH_DELAY_MS, $this->flush(...));
            }

            $projectId = (string) ($payload['project']['$id'] ?? '');
            $timestamp = $this->timestamp($payload, $message);
            $accumulator = $this->accumulators[\intdiv($timestamp->getTimestamp(), 60)] ??= new Accumulator($usageConnection->getUsage());

            foreach ($payload['metrics'] ?? [] as $metric) {
                $key = (string) ($metric['key'] ?? '');
                $value = (int) ($metric['value'] ?? 0);
                if (
                    $key === ''
                    || $value === 0
                    || ($value < 0 && !$usageMetrics->isNegative($key))
                    || $usageMetrics->isGauge($key)
                ) {
                    continue;
                }

                $resourceType = (string) ($metric['resourceType'] ?? '');
                $resourceId = (string) ($metric['resourceId'] ?? '');
                $resourceInternalId = (string) ($metric['resourceInternalId'] ?? '');
                $series = $usageMetrics->getSeries($key);

                if ($series !== null && ($resourceType === '' || $resourceType === 'project')) {
                    $resourceType = 'site';
                    $resourceId = '';
                    $resourceInternalId = '';
                }

                $projectScoped = $resourceType === '';
                $tags = [
                    'region' => $metric['region'] ?? '',
                    'path' => $metric['path'] ?? '',
                    'method' => $metric['method'] ?? '',
                    'status' => !empty($metric['status']) ? (string) $metric['status'] : '',
                    'service' => $metric['service'] ?? $usageMetrics->getService($key),
                    'resourceType' => $resourceType === '' ? 'project' : $resourceType,
                    'resourceId' => $resourceId !== '' ? $resourceId : ($projectScoped ? $projectId : ''),
                    'resourceInternalId' => $resourceInternalId !== '' ? $resourceInternalId : ($projectScoped ? $tenant : ''),
                    'teamId' => $metric['teamId'] ?? '',
                    'teamInternalId' => $metric['teamInternalId'] ?? '',
                    'country' => $metric['country'] ?? '',
                    'hostname' => $metric['hostname'] ?? '',
                    'ip' => $metric['ip'] ?? '',
                    'sdk' => $metric['sdk'] ?? '',
                    'sdkVersion' => $metric['sdkVersion'] ?? '',
                    'protocol' => $metric['protocol'] ?? '',
                    'accept' => $metric['accept'] ?? '',
                    'acceptLanguage' => $metric['acceptLanguage'] ?? '',
                    'queryKeys' => $metric['queryKeys'] ?? '',
                ];
                $tags = array_merge($this->resolveUserAgentTags((string) ($metric['userAgent'] ?? '')), $tags);
                $tags = array_filter($tags, static fn (mixed $value): bool => $value !== '' && $value !== null);

                $accumulator->collect(
                    $tenant,
                    $series ?? $key,
                    $value,
                    Usage::TYPE_EVENT,
                    $tags,
                    $timestamp,
                    allowNegative: $usageMetrics->isNegative($key),
                );
            }
        } catch (\Throwable $th) {
            Console::error('Failed to collect usage events: ' . $th->getMessage());
        }
    }

    private function flush(): void
    {
        $this->write();

        if ($this->retained === [] || $this->retryScheduled) {
            return;
        }

        $this->retryScheduled = true;
        Timer::after(self::RETRY_DELAY_MS, function (): void {
            $this->retryScheduled = false;
            $this->write();
        });
    }

    private function write(): void
    {
        // Detach first, so messages handled while the insert is in flight open the next batch.
        $accumulators = [...$this->retained, ...\array_values($this->accumulators)];
        $this->retained = [];
        $this->accumulators = [];

        foreach ($accumulators as $accumulator) {
            if ($accumulator->count() === 0) {
                continue;
            }

            try {
                if ($accumulator->flush()) {
                    continue;
                }
                Console::error('Usage event flush left entries unwritten');
            } catch (\Throwable $th) {
                Console::error('Failed to write usage events: ' . $th->getMessage());
            }

            // A failed batch stays in the accumulator, so the retry writes only what is left.
            $this->retained[] = $accumulator;
            $this->failedAt = \microtime(true);
        }
    }

    /** @return array<string, string> */
    protected function resolveUserAgentTags(string $userAgent): array
    {
        if ($userAgent === '') {
            return [];
        }

        try {
            if (UserAgent::parse($userAgent)->isBot()) {
                return [];
            }

            $detector = new Detector($userAgent);
            return array_filter(
                array_merge($detector->getOS(), $detector->getClient(), $detector->getDevice()),
                static fn (mixed $value): bool => $value !== null && $value !== '',
            );
        } catch (\Throwable) {
            return [];
        }
    }

    /** @param array<string, mixed> $payload */
    private function timestamp(array $payload, Message $message): \DateTime
    {
        try {
            if (!empty($payload['timestamp']) && is_scalar($payload['timestamp'])) {
                return new \DateTime((string) $payload['timestamp']);
            }
        } catch (\Throwable) {
        }

        return new \DateTime('@' . $message->getTimestamp());
    }
}
