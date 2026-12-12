<?php

namespace Appwrite\Usage;

/**
 * The usage metric registry: what the usage pipeline knows about a metric
 * beyond its name. It is read from `app/config/usage/metrics.yaml`, which
 * documents each field.
 */
final class Metrics
{
    private const array FIELDS = ['gauge', 'series', 'negative'];

    /** @var array<string, array{gauge?: bool, series?: string, negative?: bool}> */
    private array $metrics = [];

    /** @var array<string, string> */
    private array $services = [];

    /**
     * @param array<mixed> $registry The registry file, parsed.
     *
     * @throws \InvalidArgumentException When the registry is not in the shape its file documents.
     */
    public function __construct(array $registry)
    {
        foreach (\array_keys($registry) as $section) {
            if ($section !== 'metrics' && $section !== 'services') {
                throw new \InvalidArgumentException("Unknown usage metric registry section '{$section}'");
            }
        }

        $metrics = $registry['metrics'] ?? [];
        if (!\is_array($metrics)) {
            throw new \InvalidArgumentException("Usage metric registry section 'metrics' must be a map");
        }
        foreach ($metrics as $name => $metric) {
            $name = (string) $name;
            if (!\is_array($metric)) {
                throw new \InvalidArgumentException("Usage metric '{$name}' must be a map");
            }
            foreach ($metric as $field => $value) {
                if (!\in_array($field, self::FIELDS, true)) {
                    throw new \InvalidArgumentException("Usage metric '{$name}' has an unknown field '{$field}'");
                }
                $valid = $field === 'series' ? \is_string($value) && $value !== '' : \is_bool($value);
                if (!$valid) {
                    throw new \InvalidArgumentException("Usage metric '{$name}' has an invalid '{$field}'");
                }
            }
            $this->metrics[$name] = $metric;
        }

        $services = $registry['services'] ?? [];
        if (!\is_array($services)) {
            throw new \InvalidArgumentException("Usage metric registry section 'services' must be a map");
        }
        foreach ($services as $segment => $service) {
            $segment = (string) $segment;
            if (!\is_string($service) || $service === '') {
                throw new \InvalidArgumentException("Usage metric segment '{$segment}' has an invalid service");
            }
            $this->services[$segment] = $service;
        }
    }

    /**
     * Whether the metric is a resource count or size that is recounted, so
     * an event for it is not written.
     */
    public function isGauge(string $metric): bool
    {
        return $this->metrics[$metric]['gauge'] ?? false;
    }

    /**
     * The metric this one's events are written under instead of its own
     * name, or null when they are written under its own.
     */
    public function getSeries(string $metric): ?string
    {
        return $this->metrics[$metric]['series'] ?? null;
    }

    /**
     * Whether the metric's events may carry a negative value.
     */
    public function isNegative(string $metric): bool
    {
        return $this->metrics[$metric]['negative'] ?? false;
    }

    /**
     * The service of an event of this metric that names none; empty when
     * the metric's first segment belongs to no service.
     */
    public function getService(string $metric): string
    {
        return $this->services[\explode('.', $metric)[0]] ?? '';
    }
}
