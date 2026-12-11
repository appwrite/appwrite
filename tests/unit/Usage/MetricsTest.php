<?php

declare(strict_types=1);

namespace Tests\Unit\Usage;

use Appwrite\Usage\Metrics;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class MetricsTest extends TestCase
{
    private function metrics(): Metrics
    {
        return new Metrics([
            'metrics' => [
                'files' => ['gauge' => true],
                'sites.requests' => ['series' => 'network.requests'],
                'realtime.connections' => ['negative' => true],
            ],
            'services' => [
                'files' => 'storage',
                'network' => 'network',
            ],
        ]);
    }

    public function testGaugeIsOnlyAMetricRegisteredAsOne(): void
    {
        $metrics = $this->metrics();

        $this->assertTrue($metrics->isGauge('files'));
        $this->assertFalse($metrics->isGauge('sites.requests'));
        $this->assertFalse($metrics->isGauge('files.storage'));
        $this->assertFalse($metrics->isGauge('unregistered'));
    }

    public function testSeriesIsNullUnlessTheMetricIsWrittenUnderAnother(): void
    {
        $metrics = $this->metrics();

        $this->assertSame('network.requests', $metrics->getSeries('sites.requests'));
        $this->assertNull($metrics->getSeries('files'));
        $this->assertNull($metrics->getSeries('unregistered'));
    }

    public function testNegativeIsOnlyAMetricRegisteredAsOne(): void
    {
        $metrics = $this->metrics();

        $this->assertTrue($metrics->isNegative('realtime.connections'));
        $this->assertFalse($metrics->isNegative('files'));
        $this->assertFalse($metrics->isNegative('unregistered'));
    }

    public function testServiceComesFromTheFirstSegment(): void
    {
        $metrics = $this->metrics();

        $this->assertSame('storage', $metrics->getService('files'));
        $this->assertSame('storage', $metrics->getService('files.storage'));
        $this->assertSame('network', $metrics->getService('network.requests'));
        $this->assertSame('', $metrics->getService('sites.requests'));
        $this->assertSame('', $metrics->getService(''));
    }

    public function testEmptyRegistryKnowsNoMetric(): void
    {
        $metrics = new Metrics([]);

        $this->assertFalse($metrics->isGauge('files'));
        $this->assertNull($metrics->getSeries('files'));
        $this->assertFalse($metrics->isNegative('files'));
        $this->assertSame('', $metrics->getService('files'));
    }

    /**
     * @param array<mixed> $registry
     */
    #[DataProvider('provideMalformedRegistries')]
    public function testMalformedRegistryIsRejected(array $registry, string $message): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        new Metrics($registry);
    }

    /**
     * @return array<string, array{array<mixed>, string}>
     */
    public static function provideMalformedRegistries(): array
    {
        return [
            'unknown section' => [['gauges' => []], "Unknown usage metric registry section 'gauges'"],
            'metrics not a map' => [['metrics' => 'files'], "section 'metrics' must be a map"],
            'metric not a map' => [['metrics' => ['files' => true]], "Usage metric 'files' must be a map"],
            'unknown field' => [['metrics' => ['files' => ['guage' => true]]], "unknown field 'guage'"],
            'gauge not a boolean' => [['metrics' => ['files' => ['gauge' => 'yes']]], "invalid 'gauge'"],
            'negative not a boolean' => [['metrics' => ['files' => ['negative' => 1]]], "invalid 'negative'"],
            'series empty' => [['metrics' => ['files' => ['series' => '']]], "invalid 'series'"],
            'services not a map' => [['services' => 'storage'], "section 'services' must be a map"],
            'service not a string' => [['services' => ['files' => ['storage']]], "segment 'files' has an invalid service"],
        ];
    }

    public function testShippedRegistryIsWellFormed(): void
    {
        $registry = \yaml_parse_file(__DIR__ . '/../../../app/config/usage/metrics.yaml');

        $this->assertIsArray($registry);
        $this->assertInstanceOf(Metrics::class, new Metrics($registry));
    }
}
