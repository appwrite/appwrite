<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\VCSGitea\VCSGiteaBase;
use Utopia\System\System;

/**
 * Seeds the k6 lease benchmark in tests/benchmarks/distribution: queued iOS leases need a Gitea
 * installation and an imported signing identity, which k6 cannot create. Runs only when
 * _APP_E2E_BENCHMARK_SEED names the file to write the seed to.
 */
final class BenchmarkSeedTest extends Scope
{
    use DistributionBase;
    use GiteaRepositories;
    use RunnersBase;
    use VCSGiteaBase;
    use ProjectCustom;
    use SideServer;

    private const int TARGETS = 4;

    private const int BUILDS = 120;

    public function testSeedBenchmark(): void
    {
        $path = System::getEnv('_APP_E2E_BENCHMARK_SEED', '');
        if ($path === '') {
            $this->markTestSkipped('The benchmark seed needs _APP_E2E_BENCHMARK_SEED set to the file the seed is written to.');
        }

        $targets = (int) System::getEnv('_APP_E2E_BENCHMARK_TARGETS', (string) self::TARGETS);
        $count = (int) System::getEnv('_APP_E2E_BENCHMARK_BUILDS', (string) self::BUILDS);
        $this->assertGreaterThan(0, $targets, '_APP_E2E_BENCHMARK_TARGETS must be a positive integer.');
        $this->assertGreaterThan(0, $count, '_APP_E2E_BENCHMARK_BUILDS must be a positive integer.');

        $prepared = [];
        for ($index = 0; $index < $targets; $index++) {
            $prepared[] = $this->prepareIosBuild();
        }

        $labels = \array_merge(...\array_map(fn (array $target): array => $target['labels'], $prepared));
        $runner = $this->enrol($labels);

        $builds = [];
        for ($index = 0; $index < $count; $index++) {
            $target = $prepared[$index % $targets];
            $build = $this->createIosBuild($target);
            $builds[] = ['appId' => $target['appId'], 'buildId' => $build['$id']];
        }

        foreach ($builds as $build) {
            $this->awaitDispatch($build['appId'], $build['buildId']);
        }

        $this->retire($runner);

        $seed = \json_encode([
            'endpoint' => $this->client->getEndpoint(),
            'projectId' => $this->getProject()['$id'],
            'key' => $this->getProject()['apiKey'],
            'runnerSecret' => $this->runnerSecret(),
            'labels' => $labels,
            'builds' => $builds,
        ], JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES);

        $this->assertSame(\strlen($seed), \file_put_contents($path, $seed), 'Writing the benchmark seed to ' . $path);
    }
}
