<?php

namespace Appwrite\Usage;

use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Utopia\Config\Config;
use Utopia\Database\Document;

/**
 * Emits build usage/billing metrics for a completed deployment. Shared by the
 * Jobs worker and the Builds worker, so a build is counted identically whether
 * it finished on the jobs-service or failed before reaching it.
 */
final class Build
{
    /**
     * Record the metrics for a terminal deployment (status 'ready' or 'failed')
     * onto the usage context and publish them.
     */
    public static function publish(
        Context $usage,
        Document $resource,
        Document $deployment,
        Document $project,
        UsagePublisher $publisherForUsage,
    ): void {
        $spec = Config::getParam('specifications')[$resource->getAttribute('buildSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT)];
        $cpus = (int) ($spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT);
        $memory = (int) ($spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT);
        $resourceType = $deployment->getAttribute('resourceType');
        $buildDuration = (int) $deployment->getAttribute('buildDuration', 0) * 1000;
        $mbSeconds = (int) ($memory * $deployment->getAttribute('buildDuration', 0) * $cpus);

        // Without a start stamp buildDuration falls back to wall clock since the
        // deployment was created, which would bill queue wait as build compute.
        if (empty($deployment->getAttribute('buildStartedAt'))) {
            $buildDuration = 0;
            $mbSeconds = 0;
        }

        // Per-resource breakdown travels as resource dimensions on the Context
        // instead of per-{resourceInternalId} metric-name templates.
        $usage
            ->setResource(rtrim($resourceType, 's'))
            ->setResourceId($resource->getId())
            ->setResourceInternalId((string) $resource->getSequence());

        switch ($deployment->getAttribute('status')) {
            case 'ready':
                $usage
                    ->addMetric(METRIC_BUILDS_SUCCESS, 1) // per project
                    ->addMetric(METRIC_BUILDS_COMPUTE_SUCCESS, $buildDuration)
                    ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_SUCCESS), 1) // per resource type
                    ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_COMPUTE_SUCCESS), $buildDuration);
                break;
            case 'failed':
                $usage
                    ->addMetric(METRIC_BUILDS_FAILED, 1) // per project
                    ->addMetric(METRIC_BUILDS_COMPUTE_FAILED, $buildDuration)
                    ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_FAILED), 1) // per resource type
                    ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_COMPUTE_FAILED), $buildDuration);
                break;
        }

        $usage
            ->addMetric(METRIC_BUILDS, 1) // per project
            ->addMetric(METRIC_BUILDS_STORAGE, $deployment->getAttribute('buildSize', 0))
            ->addMetric(METRIC_BUILDS_COMPUTE, $buildDuration)
            ->addMetric(METRIC_BUILDS_MB_SECONDS, $mbSeconds)
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS), 1) // per resource type
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_STORAGE), $deployment->getAttribute('buildSize', 0))
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_COMPUTE), $buildDuration)
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_MB_SECONDS), $mbSeconds);

        if (! $usage->isEmpty()) {
            $publisherForUsage->enqueue(new UsageMessage(
                project: $project,
                metrics: $usage->getMetrics(),
                reduce: $usage->getReduce()
            ));
            $usage->reset();
        }
    }

    /**
     * Record compute a failed build accrued after it was published: it is
     * published at its exit so a lost complete cannot leave it unbilled, and its
     * output upload runs until the complete. The build itself was counted then,
     * so only the extra seconds are.
     */
    public static function publishExtension(
        Context $usage,
        Document $resource,
        Document $deployment,
        Document $project,
        UsagePublisher $publisherForUsage,
        int $seconds,
    ): void {
        // As in publish(), a build without a start stamp bills no compute.
        if ($seconds <= 0 || empty($deployment->getAttribute('buildStartedAt'))) {
            return;
        }

        $spec = Config::getParam('specifications')[$resource->getAttribute('buildSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT)];
        $cpus = (int) ($spec['cpus'] ?? APP_COMPUTE_CPUS_DEFAULT);
        $memory = (int) ($spec['memory'] ?? APP_COMPUTE_MEMORY_DEFAULT);
        $resourceType = $deployment->getAttribute('resourceType');
        $buildDuration = $seconds * 1000;
        $mbSeconds = $memory * $seconds * $cpus;

        $usage
            ->setResource(rtrim($resourceType, 's'))
            ->setResourceId($resource->getId())
            ->setResourceInternalId((string) $resource->getSequence())
            ->addMetric(METRIC_BUILDS_COMPUTE_FAILED, $buildDuration)
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_COMPUTE_FAILED), $buildDuration)
            ->addMetric(METRIC_BUILDS_COMPUTE, $buildDuration)
            ->addMetric(METRIC_BUILDS_MB_SECONDS, $mbSeconds)
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_COMPUTE), $buildDuration)
            ->addMetric(str_replace(['{resourceType}'], [$resourceType], METRIC_RESOURCE_TYPE_BUILDS_MB_SECONDS), $mbSeconds);

        $publisherForUsage->enqueue(new UsageMessage(
            project: $project,
            metrics: $usage->getMetrics(),
            reduce: $usage->getReduce()
        ));
        $usage->reset();
    }
}
