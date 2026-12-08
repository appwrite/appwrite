<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Appwrite\Distribution\Builds;
use Appwrite\Distribution\Leases;
use Appwrite\Extend\Exception;
use Appwrite\Tests\Async\Exceptions\Critical;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Document;
use Utopia\System\System;

final class DrillsTest extends Scope
{
    use BuildsBase {
        testCreateBuildWithoutRepository as private;
        testGetUnknownBuild as private;
    }
    use DistributionBase;
    use GiteaRepositories;
    use MockStores;
    use ProjectCustom;
    use RunnersBase;
    use SideServer;

    private const int VARIANT = 6;
    private const int STALL_SECONDS = 25;
    private const int PUBLISHED_TIMEOUT_MS = 360_000;
    private const int START_TIMEOUT_MS = 60_000;
    private const string SOCKET = '/var/run/docker.sock';
    private const string WORKER = 'appwrite-worker-distribution-submissions';
    private const string COMBINED_WORKER = 'appwrite-worker';
    private const int DELETE_TIMEOUT_MS = 120_000;
    private const int QUIET_WINDOW = 20_000;
    private const string JOB_EVENT = 'orchestrator.job.';
    private const int IPA_BYTES = 1024;
    private const string FIXTURE_IMAGE = 'appwrite/distribution-fixture:test';

    /**
     * A lease that stops being extended expires after Leases::TTL, and the next reconcile tick acts on it.
     */
    private const int EXPIRY_TIMEOUT_MS = Leases::TTL * 1000 + 2 * self::RECONCILE_TICK + 60_000;

    private const int REVIEW_VARIANT = 36;
    private const int REVOKED_VARIANT = 37;
    private const string EXPIRED_IPA = 'io.appwrite.distribution.ios.expired.ipa';
    private const array EXEMPT = ['usesNonExemptEncryption' => 'false'];
    private const int UPLOAD_TIMEOUT_MS = 180_000;

    /**
     * Covers the first retry: a 60 s backoff, then up to 2 minutes until the reconcile tick that runs it.
     */
    private const int RETRY_TIMEOUT_MS = 360_000;

    /**
     * PUBLISHED_TIMEOUT_MS must cover the takeover: the first reconcile tick after the 90 s upload claim (Submissions::CLAIM) expires can come up to 2 minutes later, so the worst case publishes about 240 s after the upload starts.
     */
    public function testUploadNotRepeatedAfterWorkerKill(): void
    {
        if (System::getEnv('_APP_E2E_DRILLS', '') !== 'enabled' || !\file_exists(self::SOCKET)) {
            $this->markTestSkipped('The worker kill drill needs _APP_E2E_DRILLS=enabled and the Docker socket at ' . self::SOCKET . '.');
        }

        $prepared = $this->prepareGoogleRelease(self::VARIANT);
        $appId = $prepared['appId'];
        $before = $this->googleUploads($prepared['identifier']);
        $this->stallGoogleUpload($prepared['identifier'], self::STALL_SECONDS);

        $created = $this->createSubmission($appId, [
            'releaseId' => $prepared['releaseId'],
            'targetId' => $prepared['targetId'],
            'artifactId' => $prepared['artifactId'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $submissionId = $created['body']['$id'];

        $this->assertEventually(function () use ($prepared, $before): void {
            $this->assertSame($before['completed'] + 1, $this->googleUploads($prepared['identifier'])['completed']);
        }, 180_000, 250);

        $worker = $this->docker('GET', '/containers/' . self::WORKER . '/json') === 200 ? self::WORKER : self::COMBINED_WORKER;

        $this->assertSame(204, $this->docker('POST', '/containers/' . $worker . '/kill'), 'Killing ' . $worker);
        $this->assertEventually(function () use ($worker): void {
            $this->assertContains($this->docker('POST', '/containers/' . $worker . '/start'), [204, 304], 'Starting ' . $worker);
        }, self::START_TIMEOUT_MS, 1_000);

        /**
         * Test for SUCCESS
         */
        $published = $this->awaitSubmission($appId, $submissionId, 'published', self::PUBLISHED_TIMEOUT_MS);
        $this->assertSame('settled', $published['step']);

        $after = $this->googleUploads($prepared['identifier']);
        $this->assertSame($before['sessions'] + 1, $after['sessions'], 'The upload opened a second session after the worker was killed.');
        $this->assertSame($before['completed'] + 1, $after['completed'], 'The bundle was uploaded twice.');
        $this->assertSame($before['bytes'] + $prepared['signedSize'], $after['bytes'], 'Bytes were sent again after the worker was killed.');
    }

    /**
     * A runner resends a batch whose answer it lost, and the orchestrator retries a
     * callback it could not confirm. Neither changes a finished build or meters it again.
     */
    public function testDuplicateCallbacksApplyOnce(): void
    {
        $this->requireGitea();
        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);

        try {
            $leased = $this->leaseBuild($prepared, $runner);
            $lease = $leased['lease'];
            $buildId = $leased['build']['$id'];
            $closing = $this->closing($lease, $this->outcome($prepared, $leased['build'], $leased['ipa']));
            $this->assertSame(204, $this->postEvents($runner, $lease, [...$this->opening($lease), ...$closing])['headers']['status-code']);
            $ready = $this->awaitBuild($appId, $buildId, ['ready']);
            $this->assertSame($leased['artifactId'], $ready['artifactId']);

            $android = $this->prepareBuild();
            $created = $this->createBuild($android['appId'], ['targetId' => $android['targetId']]);
            $this->assertSame(202, $created['headers']['status-code'], \json_encode($created['body']));
            $built = $this->awaitBuild($android['appId'], $created['body']['$id'], ['ready']);
            $this->assertNotSame('', $built['artifactId']);
            $jobId = Builds::id(
                new Document(['$sequence' => $this->projectInternalId($lease)]),
                new Document(['$id' => $built['$id']]),
                Builds::STAGE_BUILD,
                $built['attempt'],
            );

            /**
             * Test for SUCCESS
             */
            $resent = $this->postEvents($runner, $lease, $closing);
            $this->assertSame(204, $resent['headers']['status-code'], 'A batch resent after the build finished is acknowledged.');
            $renumbered = $this->postEvents($runner, $lease, $this->closing($lease, $this->outcome($prepared, $leased['build'], $leased['ipa'])));
            $this->assertSame(204, $renumbered['headers']['status-code'], 'The same events under new ids are acknowledged.');

            $chunk = $this->uploadChunk($runner, $lease, $leased['ipa'], 0, \strlen($leased['ipa']), $leased['artifactId']);
            $this->assertSame(404, $chunk['headers']['status-code'], 'A chunk resent after the build finished stores nothing.');
            $this->assertSame('distribution_lease_not_found', $chunk['body']['type']);

            $replays = [
                $this->jobEvent('exit', $jobId, $built, ['exitCode' => 0, 'reason' => null, 'image' => self::FIXTURE_IMAGE, 'durationSeconds' => 1.0]),
                $this->jobEvent('artifact', $jobId, $built, ['artifactId' => 'output', 'artifactType' => 'upload', 'status' => 'success', 'durationSeconds' => 0.1]),
                $this->jobEvent('complete', $jobId, $built),
            ];
            foreach ([...$replays, ...$replays, $this->jobEvent('complete', $jobId, $built)] as $replay) {
                $this->replay($replay);
            }

            $marker = 'Replayed ' . \uniqid();
            $this->replay($this->jobEvent('log', $jobId, $built, ['lines' => [$marker], 'stream' => 'stdout']));
            $this->assertEventually(function () use ($android, $built, $marker): void {
                $this->assertCount(1, $this->markedLogs($android['appId'], $built['$id'], $marker), 'The replays name the build job: its log still applies.');
            }, 60_000, 1_000);

            $this->assertSettled(
                fn (): array => [
                    'lease' => [...$this->state($appId, $buildId, $leased['artifactId']), 'artifacts' => $this->artifactTotal($appId)],
                    'android' => [...$this->state($android['appId'], $built['$id'], $built['artifactId']), 'artifacts' => $this->artifactTotal($android['appId'])],
                ],
                [
                    'lease' => [...$this->ready($leased['artifactId']), 'artifacts' => 1],
                    'android' => [...$this->ready($built['artifactId']), 'artifacts' => 1],
                ],
                [$appId => [1, 0], $android['appId'] => [1, 0]],
                'A duplicate callback changes nothing',
            );
        } finally {
            $this->retire($runner);
        }
    }

    /**
     * Every ordering of a lease's events joins into the same finished build.
     */
    public function testOutOfOrderCallbacksConverge(): void
    {
        $this->requireGitea();
        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);

        try {
            $leased = $this->leaseBuild($prepared, $runner);
            $lease = $leased['lease'];
            $buildId = $leased['build']['$id'];
            [$exit, $result, $output, $complete] = $this->closing($lease, $this->outcome($prepared, $leased['build'], $leased['ipa']));

            foreach ([[$complete], [$exit], $this->opening($lease), [$result, $output]] as $batch) {
                $posted = $this->postEvents($runner, $lease, $batch);
                $this->assertSame(204, $posted['headers']['status-code'], \json_encode($posted['body']));
            }

            /**
             * Test for SUCCESS
             */
            $ready = $this->awaitBuild($appId, $buildId, ['ready']);
            $this->assertSame($leased['artifactId'], $ready['artifactId']);
            $this->assertNotEmpty($ready['endedAt']);

            $late = $this->postEvents($runner, $lease, [$this->leaseEvent($lease, 'start')]);
            $this->assertSame(204, $late['headers']['status-code']);

            $this->assertSettled(
                fn (): array => [...$this->state($appId, $buildId, $leased['artifactId']), 'artifacts' => $this->artifactTotal($appId)],
                [...$this->ready($leased['artifactId']), 'artifacts' => 1],
                [$appId => [1, 0]],
                'Out-of-order events converge on one terminal state',
            );
        } finally {
            $this->retire($runner);
        }
    }

    /**
     * The runner reported a clean exit and its IPA, then went away before its complete
     * event arrived. Once its lease expires, reconcile finishes the build in its place.
     * Waits out Leases::TTL, so it runs locally only.
     */
    public function testLostCompleteIsFinishedByReconcile(): void
    {
        if (System::getEnv('_APP_E2E_DRILLS', '') !== 'enabled') {
            $this->markTestSkipped('The lost complete drill waits out a lease and needs _APP_E2E_DRILLS=enabled.');
        }

        $this->requireGitea();
        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);

        try {
            $leased = $this->leaseBuild($prepared, $runner);
            $lease = $leased['lease'];
            $buildId = $leased['build']['$id'];
            $closing = $this->closing($lease, $this->outcome($prepared, $leased['build'], $leased['ipa']));
            $this->assertSame('complete', \array_pop($closing)['type']);

            $posted = $this->postEvents($runner, $lease, [...$this->opening($lease), ...$closing]);
            $this->assertSame(204, $posted['headers']['status-code'], \json_encode($posted['body']));

            $this->assertStays(
                fn (): bool => \in_array($this->getBuild($appId, $buildId)['body']['status'], ['waiting', 'processing', 'building'], true),
                true,
                'Without its complete event the build waits for its lease to expire',
                self::QUIET_WINDOW,
            );

            /**
             * Test for SUCCESS
             */
            $ready = $this->awaitBuild($appId, $buildId, ['ready'], self::EXPIRY_TIMEOUT_MS);
            $this->assertSame($leased['artifactId'], $ready['artifactId']);
            $this->assertSame($this->timestamp($lease['expiresAt']), $this->timestamp($ready['endedAt']), 'A build that lost its complete event ended when its lease expired, not at the reconcile that found it.');
            $this->assertSame(1, $ready['attempt'], 'A build whose runner finished is not queued again.');

            $this->assertSettled(
                fn (): array => $this->state($appId, $buildId, $leased['artifactId']),
                $this->ready($leased['artifactId']),
                [$appId => [1, 0]],
                'Reconcile finishes the build once',
            );
        } finally {
            $this->retire($runner);
        }
    }

    /**
     * A runner that stops extending its lease mid-build is gone: reconcile queues the
     * build again for its next attempt. Waits out Leases::TTL, so it runs locally only.
     */
    public function testExpiredLeaseIsRequeued(): void
    {
        if (System::getEnv('_APP_E2E_DRILLS', '') !== 'enabled') {
            $this->markTestSkipped('The lease expiry drill waits out a lease and needs _APP_E2E_DRILLS=enabled.');
        }

        $this->requireGitea();
        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);
        $buildId = '';

        try {
            $build = $this->createIosBuild($prepared, ['versionName' => '1.0.' . \random_int(1, 999999)]);
            $buildId = $build['$id'];
            $first = $this->awaitLease($runner);
            $this->assertSame($buildId, $first['buildId']);
            $this->assertSame(1, $first['attempt']);
            $this->assertSame(204, $this->postEvents($runner, $first, $this->opening($first))['headers']['status-code']);

            /**
             * Test for SUCCESS
             */
            $this->assertEventually(function () use ($appId, $buildId): void {
                $requeued = $this->getBuild($appId, $buildId)['body'];
                if (\in_array($requeued['status'], ['ready', 'failed', 'canceled'], true)) {
                    throw new Critical('The expired lease ended the build ' . $requeued['status'] . ': ' . $requeued['errorCode']);
                }

                $this->assertSame(2, $requeued['attempt'], 'The expired lease has not been queued again yet.');
            }, self::EXPIRY_TIMEOUT_MS, 5_000);

            $this->assertSame(200, $this->beat($runner, 'online')['headers']['status-code']);
            $second = $this->awaitLease($runner);
            $this->assertSame($buildId, $second['buildId'], 'The next attempt is queued for a runner.');
            $this->assertSame(2, $second['attempt']);
            $this->assertNotSame($first['leaseId'], $second['leaseId']);

            $current = $this->getBuild($appId, $buildId)['body'];
            $this->assertSame('processing', $current['status']);
            $this->assertSame('', $current['errorCode']);

            /**
             * Test for FAILURE
             */
            $stale = $this->extend($runner, $first);
            $this->assertSame(200, $stale['headers']['status-code'], \json_encode($stale['body']));
            $this->assertTrue($stale['body']['canceled'], 'The lease of an attempt the build no longer runs tells its runner to stop.');

            $dropped = $this->postEvents($runner, $first, [$this->leaseEvent($first, 'exit', $this->exitData(0))]);
            $this->assertSame(204, $dropped['headers']['status-code'], 'Events of the expired attempt are acknowledged and dropped.');
            $this->assertSame(2, $this->getBuild($appId, $buildId)['body']['attempt']);
        } finally {
            if ($buildId !== '') {
                $this->cancelBuild($appId, $buildId);
            }
            $this->retire($runner);
        }
    }

    /**
     * Cancel serialises with the worker on the build lock, so either one wins. Whichever
     * does, the build ends once, keeps its artifact only when ready, and is metered once.
     */
    public function testCancelRacingACallback(): void
    {
        $this->requireGitea();
        $prepared = $this->prepareIosBuild();
        $appId = $prepared['appId'];
        $runner = $this->enrol($prepared['labels']);

        try {
            $first = $this->leaseBuild($prepared, $runner);
            $lease = $first['lease'];
            $this->assertSame(204, $this->postEvents($runner, $lease, $this->opening($lease))['headers']['status-code']);
            $this->assertSame(200, $this->cancel($appId, $first['build']['$id']), 'A building build is canceled.');
            $late = $this->postEvents($runner, $lease, $this->closing($lease, $this->outcome($prepared, $first['build'], $first['ipa'])));
            $this->assertSame(204, $late['headers']['status-code'], 'Events after the cancel are acknowledged.');

            $second = $this->leaseBuild($prepared, $runner);
            $lease = $second['lease'];
            $closed = $this->postEvents($runner, $lease, [...$this->opening($lease), ...$this->closing($lease, $this->outcome($prepared, $second['build'], $second['ipa']))]);
            $this->assertSame(204, $closed['headers']['status-code']);
            $races = [
                'cancel then complete' => [$first, 200],
                'complete then cancel' => [$second, $this->cancel($appId, $second['build']['$id'])],
            ];

            /**
             * Test for SUCCESS
             */
            $expected = [];
            $ready = 0;
            foreach ($races as $race => [$leased, $canceled]) {
                $this->assertContains($canceled, [200, 409], $race);
                $status = $canceled === 200 ? 'canceled' : 'ready';
                $this->awaitBuild($appId, $leased['build']['$id'], [$status]);

                if ($status === 'ready') {
                    $ready++;
                    $expected[$race] = $this->ready($leased['artifactId']);
                } else {
                    $expected[$race] = ['status' => 'canceled', 'errorCode' => 'build_canceled', 'artifactId' => '', 'artifact' => 'invalid'];
                }
            }

            $this->assertSettled(
                fn (): array => \array_map(
                    fn (array $race): array => $this->state($appId, $race[0]['build']['$id'], $race[0]['artifactId']),
                    $races,
                ),
                $expected,
                [$appId => [$ready, \count($races) - $ready]],
                'A build ends once, whichever of cancel and complete came first',
            );
        } finally {
            $this->retire($runner);
        }
    }

    private function requireGitea(): void
    {
        if (empty(System::getEnv('_APP_VCS_GITEA_CLIENT_ID')) || empty(System::getEnv('_APP_VCS_GITEA_CLIENT_SECRET'))) {
            $this->markTestSkipped('Gitea VCS is not configured.');
        }
    }

    /**
     * An iOS build whose lease the runner holds, with its IPA uploaded and no event sent yet.
     *
     * @param array{appId: string, targetId: string} $prepared
     * @param array{runnerId: string, token: string, labels: list<string>} $runner
     * @return array{build: array<string, mixed>, lease: array<string, mixed>, ipa: string, artifactId: string}
     */
    private function leaseBuild(array $prepared, array $runner): array
    {
        $build = $this->createIosBuild($prepared, ['versionName' => '1.0.' . \random_int(1, 999999)]);
        $lease = $this->awaitLease($runner);
        $this->assertSame($build['$id'], $lease['buildId']);
        $ipa = \random_bytes(self::IPA_BYTES);

        return [
            'build' => $build,
            'lease' => $lease,
            'ipa' => $ipa,
            'artifactId' => $this->upload($runner, $lease, $ipa),
        ];
    }

    /**
     * The status code of a cancel, retried while the worker holds the build lock.
     */
    private function cancel(string $appId, string $buildId): int
    {
        $status = 0;

        $this->assertEventually(function () use ($appId, $buildId, &$status): void {
            $canceled = $this->updateBuildStatus($appId, $buildId, 'canceled');
            $status = $canceled['headers']['status-code'];
            $this->assertNotSame(429, $status, 'The build is busy.');

            if ($status === 409) {
                $this->assertSame('distribution_build_transition_invalid', $canceled['body']['type']);
            }
        }, 60_000, 1_000);

        return $status;
    }

    /**
     * @return array{status: string, errorCode: string, artifactId: string, artifact: string}
     */
    private function state(string $appId, string $buildId, string $artifactId): array
    {
        $build = $this->getBuild($appId, $buildId);
        $this->assertSame(200, $build['headers']['status-code']);
        $artifact = $this->getArtifact($appId, $artifactId);

        return [
            'status' => $build['body']['status'],
            'errorCode' => $build['body']['errorCode'],
            'artifactId' => $build['body']['artifactId'],
            'artifact' => $artifact['headers']['status-code'] === 200 ? $artifact['body']['status'] : '',
        ];
    }

    private function artifactTotal(string $appId): int
    {
        $artifacts = $this->client->call(Client::METHOD_GET, '/distribution/apps/' . $appId . '/artifacts', $this->headers());
        $this->assertSame(200, $artifacts['headers']['status-code']);

        return $artifacts['body']['total'];
    }

    /**
     * Holds past another reconcile tick: the state read, and each app's builds metered once
     * as [succeeded, failed] once usage is flushed. Usage is skipped on a stack without stats.
     *
     * @param array<string, array{int, int}> $metered
     */
    private function assertSettled(callable $read, mixed $expected, array $metered, string $message): void
    {
        $usage = System::getEnv('_APP_USAGE_STATS', 'enabled') !== 'disabled';
        $headers = $usage ? $this->usageHeaders() : [];
        $totals = [];
        foreach ($metered as $appId => [$succeeded, $failed]) {
            $totals[$appId] = $usage ? [
                METRIC_DISTRIBUTION_BUILDS => $succeeded + $failed,
                METRIC_DISTRIBUTION_BUILDS_SUCCESS => $succeeded,
                METRIC_DISTRIBUTION_BUILDS_FAILED => $failed,
            ] : [];
        }

        $meter = function () use ($usage, $headers, $totals): array {
            $read = [];
            foreach ($totals as $appId => $metrics) {
                $read[$appId] = $usage ? $this->usageTotals($headers, $appId, \array_keys($metrics)) : [];
            }

            return $read;
        };

        $this->assertEventually(function () use ($meter, $totals): void {
            $this->assertSame($totals, $meter());
        }, 180_000, 2_000);

        $this->assertStays(
            fn (): array => ['state' => $read(), 'usage' => $meter()],
            ['state' => $expected, 'usage' => $totals],
            $message,
            self::RECONCILE_TICK,
        );
    }

    /**
     * @return array{status: string, errorCode: string, artifactId: string, artifact: string}
     */
    private function ready(string $artifactId): array
    {
        return ['status' => 'ready', 'errorCode' => '', 'artifactId' => $artifactId, 'artifact' => 'ready'];
    }

    /**
     * The lease token carries the project's internal ID in the clear, which the build job's ID is derived from.
     *
     * @param array<string, mixed> $lease
     */
    private function projectInternalId(array $lease): string
    {
        $parts = \explode('.', (string) $lease['token']);
        $this->assertCount(5, $parts);
        $this->assertTrue(\ctype_digit($parts[2]));

        return $parts[2];
    }

    /**
     * A build-plane callback of the build's job, as the orchestrator sends it.
     *
     * @param array<string, mixed> $build
     * @param array<string, mixed> $data
     * @return array<string, mixed>
     */
    private function jobEvent(string $type, string $jobId, array $build, array $data = []): array
    {
        return [
            'specversion' => '1.0',
            'type' => self::JOB_EVENT . $type,
            'source' => '/orchestrator',
            'subject' => $jobId,
            'id' => $jobId . '-' . \hrtime(true),
            'time' => \gmdate('Y-m-d\TH:i:s\Z'),
            'datacontenttype' => 'application/json',
            'data' => [
                ...$data,
                'jobId' => $jobId,
                'meta' => [
                    'projectId' => $this->getProject()['$id'],
                    'appId' => $build['appId'],
                    'buildId' => $build['$id'],
                    'stage' => Builds::STAGE_BUILD,
                    'attempt' => (string) $build['attempt'],
                ],
            ],
        ];
    }

    /**
     * @param array<string, mixed> $event
     */
    private function replay(array $event): void
    {
        $replayed = $this->client->call(Client::METHOD_POST, '/distribution/events?project=' . $this->getProject()['$id'], [
            'content-type' => 'application/json',
            'x-signature-256' => 'sha256=' . \hash_hmac('sha256', (string) \json_encode($event), $this->buildPlaneSecret()),
        ], $event);
        $this->assertSame(204, $replayed['headers']['status-code'], $event['type'] . ': ' . \json_encode($replayed['body']));
    }

    /**
     * Runs in a project of its own, because deleting the project is the drill.
     */
    public function testProjectDeletedMidBuild(): void
    {
        if (System::getEnv('_APP_E2E_DRILLS', '') !== 'enabled' || !\file_exists(self::SOCKET)) {
            $this->markTestSkipped('The project delete drill needs _APP_E2E_DRILLS=enabled and the Docker socket at ' . self::SOCKET . '.');
        }

        $shared = self::$project;
        self::$project = $this->getProject(true);
        $project = self::$project;
        $runner = null;
        $deleted = false;

        try {
            $android = $this->prepareBuild();
            $this->createAppVariable($android['appId'], 'FIXTURE_SLEEP_SECONDS', '300');
            $created = $this->createBuild($android['appId'], ['targetId' => $android['targetId']]);
            $this->assertSame(202, $created['headers']['status-code'], \json_encode($created['body']));
            $androidBuildId = $created['body']['$id'];
            $this->awaitBuild($android['appId'], $androidBuildId, ['building']);
            $this->assertNotSame([], $this->jobContainers($androidBuildId), 'The Android build runs in a job container.');

            $ios = $this->prepareIosBuild();
            $runner = $this->enrol($ios['labels']);
            $iosBuildId = $this->createIosBuild($ios)['$id'];
            $lease = $this->awaitLease($runner);
            $this->assertSame($iosBuildId, $lease['buildId']);
            $opened = $this->postEvents($runner, $lease, $this->opening($lease));
            $this->assertSame(204, $opened['headers']['status-code'], \json_encode($opened['body']));
            $this->awaitBuild($ios['appId'], $iosBuildId, ['processing', 'building']);

            $root = APP_STORAGE_DISTRIBUTION . '/app-' . $project['$id'];
            $this->assertDirectoryExists($root, 'The Android build writes its output under the project storage root.');

            $removed = $this->client->call(Client::METHOD_DELETE, '/projects/' . $project['$id'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $project['$id'],
                'x-appwrite-key' => $project['apiKey'],
            ]);
            $this->assertSame(204, $removed['headers']['status-code'], \json_encode($removed['body']));
            $deleted = true;

            /**
             * Test for SUCCESS
             */
            $this->assertEventually(function () use ($androidBuildId): void {
                $this->assertSame([], $this->jobContainers($androidBuildId), 'The job of the deleted project is still running.');
            }, self::DELETE_TIMEOUT_MS, 2_000);

            $this->assertEventually(function () use ($root): void {
                \clearstatcache();
                $this->assertDirectoryDoesNotExist($root, 'The storage root of the deleted project remains.');
            }, self::DELETE_TIMEOUT_MS, 2_000);

            $this->assertStays(fn (): int => $this->claim($runner)['headers']['status-code'], 204, 'The lease of the deleted project is queued again.', self::QUIET_WINDOW);

            /**
             * Test for FAILURE
             */
            $late = [
                'build plane exit' => $this->postBuildEvent($project['$id'], $android['appId'], $androidBuildId),
                'lease extend' => $this->extend($runner, $lease),
                'lease source' => $this->source($runner, $lease),
                'lease events' => $this->postEvents($runner, $lease, [$this->leaseEvent($lease, 'log', ['lines' => ['late'], 'stream' => 'stdout'])]),
                'lease requeue' => $this->requeue($runner, $lease),
            ];
            foreach ($late as $call => $response) {
                $this->assertContains($response['headers']['status-code'], [204, 401, 404], 'A late ' . $call . ' call answered ' . $response['headers']['status-code'] . ': ' . \json_encode($response['body']));
            }
        } finally {
            if ($runner !== null) {
                $this->retire($runner);
            }
            if (!$deleted) {
                $this->client->call(Client::METHOD_DELETE, '/projects/' . $project['$id'], [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $project['$id'],
                    'x-appwrite-key' => $project['apiKey'],
                ]);
            }
            self::$project = $shared;
        }
    }

    /**
     * A signed build-plane exit for the build, as a job killed by the delete would send it.
     *
     * @return array<string, mixed>
     */
    private function postBuildEvent(string $projectId, string $appId, string $buildId): array
    {
        $jobId = 'dist-' . \bin2hex(\random_bytes(20));
        $event = [
            'specversion' => '1.0',
            'type' => 'orchestrator.job.exit',
            'source' => '/orchestrator',
            'subject' => $jobId,
            'id' => $jobId . '-' . \hrtime(true),
            'time' => \gmdate('Y-m-d\TH:i:s\Z'),
            'datacontenttype' => 'application/json',
            'data' => [
                'jobId' => $jobId,
                'exitCode' => 137,
                'reason' => null,
                'image' => 'appwrite/distribution-fixture:test',
                'durationSeconds' => 1.0,
                'meta' => [
                    'projectId' => $projectId,
                    'appId' => $appId,
                    'buildId' => $buildId,
                    'stage' => 'build',
                    'attempt' => '1',
                ],
            ],
        ];

        return $this->client->call(Client::METHOD_POST, '/distribution/events?project=' . $projectId, [
            'content-type' => 'application/json',
            'x-signature-256' => 'sha256=' . \hash_hmac('sha256', (string) \json_encode($event), $this->buildPlaneSecret()),
        ], $event);
    }

    /**
     * The running orchestrator containers of the build's job.
     *
     * @return list<string>
     */
    private function jobContainers(string $buildId): array
    {
        [$status, $body] = $this->dockerRequest('GET', '/containers/json?filters=' . \rawurlencode((string) \json_encode(['name' => ['job-dist-']])));
        $this->assertSame(200, $status, $body);

        $containers = [];
        foreach (\json_decode($body, true) as $container) {
            [$status, $inspected] = $this->dockerRequest('GET', '/containers/' . $container['Id'] . '/json');
            if ($status !== 200) {
                continue;
            }

            if (\in_array('DISTRIBUTION_BUILD_ID=' . $buildId, \json_decode($inspected, true)['Config']['Env'] ?? [], true)) {
                $containers[] = $container['Names'][0] ?? $container['Id'];
            }
        }

        return $containers;
    }

    public function testChangesAlreadyInReviewAreRetried(): void
    {
        $prepared = $this->prepareGoogleRelease(self::REVIEW_VARIANT);
        $appId = $prepared['appId'];
        $before = $this->googleUploads($prepared['identifier']);
        $this->seedGoogleReview($prepared['identifier'], inReview: true);

        $created = $this->createSubmission($appId, [
            'releaseId' => $prepared['releaseId'],
            'targetId' => $prepared['targetId'],
            'artifactId' => $prepared['artifactId'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $submissionId = $created['body']['$id'];

        $retrying = $this->awaitSubmissionWhere($appId, $submissionId, fn (array $submission): bool => $submission['attempt'] > 0);

        /**
         * Test for SUCCESS
         */
        $this->assertSame('processed', $retrying['step'], 'The commit, not the upload, is what waits for the review.');
        $this->assertNotEmpty($retrying['retryAt']);
        $this->assertGreaterThan(\strtotime($created['body']['$createdAt']), \strtotime($retrying['retryAt']));
        $this->assertSame('', $retrying['errorCode']);

        $this->seedGoogleReview($prepared['identifier'], inReview: false);

        $published = $this->awaitSubmission($appId, $submissionId, 'published', self::RETRY_TIMEOUT_MS);
        $this->assertSame('settled', $published['step']);
        $this->assertSame('', $published['errorCode']);

        $after = $this->googleUploads($prepared['identifier']);
        $this->assertSame($before['sessions'] + 1, $after['sessions'], 'The retry opened another upload session.');
        $this->assertSame($before['completed'] + 1, $after['completed'], 'The retry uploaded the bundle again.');
    }

    public function testConnectionRevokedMidSubmission(): void
    {
        $prepared = $this->prepareGoogleRelease(self::REVOKED_VARIANT);
        $appId = $prepared['appId'];
        $before = $this->googleUploads($prepared['identifier']);
        $this->stallGoogleUpload($prepared['identifier'], self::STALL_SECONDS);

        $created = $this->createSubmission($appId, [
            'releaseId' => $prepared['releaseId'],
            'targetId' => $prepared['targetId'],
            'artifactId' => $prepared['artifactId'],
            'track' => 'internal',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $submissionId = $created['body']['$id'];

        $this->assertEventually(function () use ($prepared, $before): void {
            $this->assertSame($before['completed'] + 1, $this->googleUploads($prepared['identifier'])['completed']);
        }, self::UPLOAD_TIMEOUT_MS, 250);

        $this->rotateGoogleServiceAccount($prepared['email']);

        /**
         * Test for SUCCESS
         */
        $failed = $this->awaitSubmission($appId, $submissionId, 'failed');
        $this->assertSame(Exception::DISTRIBUTION_CONNECTION_INVALID, $failed['errorCode']);
        $this->assertStringContainsString('Invalid JWT Signature', (string) $failed['errorMessage']);
        $this->assertSame('processed', $failed['step'], 'The submission failed after the stalled upload finished, on the next store call.');

        $connection = $this->client->call(Client::METHOD_GET, '/distribution/connections/' . $prepared['connectionId'], $this->headers());
        $this->assertSame(200, $connection['headers']['status-code']);
        $this->assertSame('invalid', $connection['body']['status']);
        $this->assertStringContainsString('Invalid JWT Signature', (string) $connection['body']['error']);

        $after = $this->googleUploads($prepared['identifier']);
        $this->assertSame($before['completed'] + 1, $after['completed'], 'The bundle was uploaded more than once.');
    }

    public function testExpiredProfileSubmissionIsRefused(): void
    {
        $prepared = $this->prepareAppleRelease(['configuration' => self::EXEMPT], self::EXPIRED_IPA);
        $appId = $prepared['appId'];

        $created = $this->createSubmission($appId, [
            'releaseId' => $prepared['releaseId'],
            'targetId' => $prepared['targetId'],
            'artifactId' => $prepared['artifactId'],
            'track' => 'testflight',
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(201, $created['headers']['status-code']);

        $failed = $this->awaitSubmission($appId, $created['body']['$id'], 'failed');
        $this->assertSame(Exception::DISTRIBUTION_CHECK_FAILED, $failed['errorCode']);
        $this->assertStringContainsString('The provisioning profile of the artifact expired on 2025-01-01', (string) $failed['errorMessage']);
        $this->assertSame('', $failed['step'], 'The submission went past the preflight.');
        $this->assertArrayNotHasKey('buildUploadId', $failed['external'], 'The expired archive was uploaded.');
    }

    /**
     * @param callable(array<string, mixed>): bool $condition
     * @return array<string, mixed>
     */
    private function awaitSubmissionWhere(string $appId, string $submissionId, callable $condition): array
    {
        $submission = [];

        $this->assertEventually(function () use ($appId, $submissionId, $condition, &$submission): void {
            $fetched = $this->getSubmission($appId, $submissionId);
            $this->assertSame(200, $fetched['headers']['status-code']);
            $submission = $fetched['body'];

            if (\in_array($submission['status'], ['failed', 'rejected', 'canceled'], true)) {
                throw new Critical('Submission ' . $submissionId . ' ended ' . $submission['status'] . ': ' . $submission['errorCode'] . ' ' . $submission['errorMessage']);
            }

            $this->assertTrue($condition($submission), 'Submission ' . $submissionId . ' is ' . $submission['status'] . ' at step ' . $submission['step'] . ', attempt ' . $submission['attempt'] . '.');
        }, self::UPLOAD_TIMEOUT_MS, 1000);

        return $submission;
    }

    private function docker(string $method, string $path): int
    {
        return $this->dockerRequest($method, $path)[0];
    }

    /**
     * @return array{int, string} Status and body
     */
    private function dockerRequest(string $method, string $path): array
    {
        $curl = \curl_init('http://localhost' . $path);
        \curl_setopt_array($curl, [
            CURLOPT_UNIX_SOCKET_PATH => self::SOCKET,
            CURLOPT_CUSTOMREQUEST => $method,
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_TIMEOUT => 60,
        ]);

        $body = \curl_exec($curl);
        $this->assertNotFalse($body, 'Docker ' . $method . ' ' . $path . ': ' . \curl_error($curl));

        return [\curl_getinfo($curl, CURLINFO_RESPONSE_CODE), (string) $body];
    }
}
