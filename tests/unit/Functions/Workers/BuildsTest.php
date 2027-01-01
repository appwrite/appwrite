<?php

declare(strict_types=1);

namespace Tests\Unit\Functions\Workers;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Compute\Specification;
use Appwrite\Platform\Modules\Functions\Workers\Builds;
use Appwrite\Usage\Context;
use Appwrite\Vcs\Factory as VcsFactory;
use OpenRuntimes\Orchestrator\Exception\ApiException;
use OpenRuntimes\Orchestrator\Jobs;
use PHPUnit\Framework\Attributes\TestWith;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Tests\Unit\Locking\FakeLocks;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;
use Utopia\Queue\Message;
use Utopia\VCS\Adapter\Git;

final class BuildsTest extends TestCase
{
    #[TestWith(['canceled', 0, 'template'])]
    #[TestWith(['waiting', 0])]
    #[TestWith(['waiting', 0, 'processing'])]
    #[TestWith(['waiting', 0, 'retry'])]
    #[TestWith(['canceled', 1, 'checkout'])]
    #[TestWith(['waiting', 0, 'project-deployment-build'])]
    #[TestWith(['failed', 1, 'lock'])]
    #[TestWith(['failed', 0, 'callback'])]
    #[TestWith(['failed', 1, 'release'])]
    #[TestWith(['failed', 1, 'claim-timeout'])]
    #[TestWith(['failed', 0, 'claim-callback'])]
    #[TestWith(['failed', 1, 'different-build'])]
    #[TestWith(['failed', 1, 'unavailable'])]
    #[TestWith(['failed', 0, 'artifact'])]
    #[TestWith(['failed', 0, 'exit'])]
    #[TestWith(['failed', 1, 'root'])]
    #[TestWith(['failed', 1])]
    #[TestWith(['canceled', 1])]
    #[TestWith(['canceled', 1, 'unconfirmed'])]
    public function testTemplateBuildOutcomeAndUsage(string $status, int $publications, ?string $jobId = null): void
    {
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'buildSpecification' => Specification::S_1VCPU_512MB,
            'runtime' => array_key_first(Config::getParam('runtimes-v2')),
        ]);
        if ($jobId === 'root') {
            $function->setAttribute('providerRootDirectory', '../outside');
        }
        $deployment = new Document([
            '$id' => 'deployment',
            '$sequence' => '1',
            'resourceType' => 'functions',
            'type' => 'vcs',
            'entrypoint' => 'index.js',
            'installationId' => 'installation',
            'providerRepositoryId' => '42',
            'providerBranch' => 'main',
            'providerCommitHash' => 'abc123',
            'status' => 'waiting',
            'activate' => true,
        ]);
        $documents = ['function' => $function, 'deployment' => $deployment];

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('withTransaction')->willReturnCallback(static fn (callable $callback): mixed => $callback());
        $dbForProject->method('getDocument')->willReturnCallback(static fn (string $collection, string $id) => clone $documents[$id]);
        $dbForProject->method('findOne')->willReturnCallback(static fn () => clone $deployment);
        $dbForProject->method('updateDocument')->willReturnCallback(static function (string $collection, string $id, Document $update) use ($documents): Document {
            $documents[$id]->setAttributes($update->getArrayCopy());
            return clone $documents[$id];
        });
        if ($jobId === 'template') {
            // The template push finishes after the owner has canceled the build.
            $processing = clone $deployment;
            $processing->setAttribute('status', 'processing');
            $deployment->setAttribute('status', 'canceled');
            $this->assertNull(Deployments::transitionBuild($dbForProject, $processing, new Document(['providerCommitHash' => 'new'])));
            $this->assertSame('abc123', $deployment->getAttribute('providerCommitHash'));
            $this->assertSame('canceled', $deployment->getAttribute('status'));
            return;
        }

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn(new Document(['$id' => 'installation', 'providerInstallationId' => '7']));
        $dbForPlatform->method('findOne')->willReturn(new Document());

        $commitStates = [];
        $git = $this->createStub(Git::class);
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        $git->method('generateCloneCommand')->willReturnCallback(static function () use ($jobId, $deployment): Command {
            if ($jobId === 'checkout') {
                $deployment->setAttributes(['status' => 'canceled', 'buildDuration' => 3]);
            }
            return new Command('true');
        });
        $git->method('supportsRepositoryArchives')->willReturn(true);
        $git->method('getRepositoryPresignedUrl')->willReturn('https://example.com/archive.tar.gz');
        $git->method('updateCheck')->willReturnCallback(static function (string $owner, string $repository, string $sha, string $state) use (&$commitStates): void {
            $commitStates[] = $state;
        });

        $vcsFactory = $this->createStub(VcsFactory::class);
        $vcsFactory->method('fromProvider')->willReturn($git);
        $vcsFactory->method('fromInstallation')->willReturn($git);

        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'region' => 'default']);
        if ($status === 'failed' && $jobId === null) {
            $deployments = new readonly class (new Jobs($this->createStub(ClientInterface::class)), $dbForProject, $project, ['apiHostname' => 'localhost'], $this->createStub(BuildPublisher::class)) extends Deployments {
                protected function admit(Document $resource, Document $deployment): void
                {
                    throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED, 'Deployment limit reached');
                }
            };
        } else {
            $requests = [];
            $client = $this->createStub(ClientInterface::class);
            $client->method('sendRequest')->willReturnCallback(static function (RequestInterface $request) use (&$requests, $jobId, $deployment, $status): Response {
                $requests[] = $request->getMethod() . ' ' . $request->getUri()->getPath();
                if ($status === 'canceled') {
                    $deployment->setAttributes(['status' => 'canceled', 'buildDuration' => 3]);
                    return new Response($jobId === 'unconfirmed' ? 503 : 400, body: new Stream('{}'));
                }
                if ($jobId === 'retry') {
                    $code = match (\count($requests)) {
                        1 => 503,
                        2 => 409,
                        3 => 404,
                        default => 202,
                    };
                    if ($code !== 202) {
                        return new Response($code, body: new Stream('{}'));
                    }
                }
                if (\in_array($jobId, ['lock', 'callback', 'release', 'claim-timeout', 'claim-callback'], true)) {
                    return new Response(400, body: new Stream('{}'));
                }
                if ($request->getMethod() === 'POST') {
                    if (\in_array($jobId, [null, 'processing', 'retry'], true)) {
                        return new Response(202, body: new Stream('{"id":"project-deployment-build","status":"accepted"}'));
                    }
                    return new Response(409, body: new Stream('{}'));
                }
                if ($jobId === 'unavailable' || $jobId === 'exit' || $jobId === 'artifact') {
                    return new Response(503, body: new Stream('{}'));
                }
                return new Response(200, body: new Stream(\json_encode(['id' => $jobId === 'different-build' ? $jobId : 'project-deployment-build', 'status' => 'running'], JSON_THROW_ON_ERROR)));
            });
            $deployments = new readonly class (new Jobs($client), $dbForProject, $project, ['apiHostname' => 'localhost'], $this->createStub(BuildPublisher::class)) extends Deployments {
                public static function buildPath(string $projectId, string $deploymentId): string
                {
                    return '/build';
                }

                protected static function payload(Document $project, Document $resource, Document $deployment, array $platform, int $timeout, ?array $source = null): array
                {
                    return ['id' => self::id($project->getId(), $deployment->getId()), 'image' => 'local', 'command' => 'true'];
                }
            };
        }

        $usage = $this->createMock(UsagePublisher::class);
        $metrics = [];
        $usage->expects($this->exactly($publications))->method('enqueue')->willReturnCallback(static function (UsageMessage $message) use (&$metrics): bool {
            $metrics = \array_column($message->metrics, 'value', 'key');
            return true;
        });

        $input = $deployment->getArrayCopy();
        $limit = match ($jobId) {
            'retry', 'claim-timeout' => 3,
            'claim-callback' => 2,
            'unavailable', 'artifact', 'exit', 'checkout' => 5,
            null => $status === 'failed' ? 5 : null,
            default => null,
        };
        $locks = new FakeLocks(static function (string $key, int $ttl, callable $apply) use ($jobId, $deployment) {
            if ($deployment->getAttribute('status') === 'failed' && \in_array($jobId, ['claim-timeout', 'claim-callback'], true)) {
                if ($jobId === 'claim-callback') {
                    $deployment->setAttribute('buildDuration', 7);
                }
                throw new \RuntimeException('Claim timeout');
            }
            if ($jobId === 'callback') {
                $deployment->setAttributes(['status' => 'failed', 'buildDuration' => 7]);
            }
            if ($jobId === 'lock' || $jobId === 'callback') {
                throw new \RuntimeException('Lock unavailable');
            }
            $result = $apply();
            if ($jobId === 'release') {
                throw new \RuntimeException('Release failed');
            }
            return $result;
        });
        $realtime = $this->createStub(Realtime::class);
        $notifications = [];
        $realtime->method('setPayload')->willReturnCallback(static function (array $payload) use (&$currentPayload, $realtime) {
            $currentPayload = $payload;
            return $realtime;
        });
        $realtime->method('trigger')->willReturnCallback(static function () use (&$currentPayload, &$notifications): bool {
            $notifications[] = $currentPayload;
            return true;
        });
        $run = fn (int $attempt) => (new Builds())->action(
            (new Message([
                'attempts' => $attempt,
                'pid' => 'message',
                'queue' => 'builds',
                'timestamp' => \time(),
                'payload' => [
                    'type' => BUILD_TYPE_DEPLOYMENT,
                    'resource' => $function->getArrayCopy(),
                    'deployment' => $input,
                    'template' => [],
                    'platform' => ['apiHostname' => 'localhost'],
                ],
            ]))->setMaxAttempts($limit),
            $project,
            $dbForPlatform,
            $realtime,
            new Context(),
            $usage,
            $vcsFactory,
            $dbForProject,
            static fn () => false,
            $deployments,
            $locks,
        );

        if ($jobId === 'processing') {
            $deployment->setAttributes(['status' => 'processing', 'buildStartedAt' => '2026-01-01T00:00:00.000+00:00']);
        }
        $attempts = $status === 'waiting' ? ($limit ?? 1) : ($limit ?? 1) + 1;
        for ($i = 0; $i < $attempts; $i++) {
            try {
                $run($i);
            } catch (ApiException $error) {
                $this->assertSame('failed', $deployment->getAttribute('status'));
                if ($limit !== null && $i + 1 < $limit) {
                    $this->assertNull($deployment->getAttribute('buildDuration'));
                    $this->assertNull($deployment->getAttribute('buildEndedAt'));
                    $this->assertSame([], $metrics);
                    // Jobs can finish between deliveries, including a zero-second exit.
                    if ($jobId === 'exit') {
                        $deployment->setAttribute('buildDuration', 0);
                    } elseif ($jobId === 'artifact') {
                        $deployment->setAttribute('buildEndedAt', '2026-01-01T00:00:01.000+00:00');
                    }
                } else {
                    $this->assertNotNull($deployment->getAttribute('buildDuration'));
                    $this->assertNotNull($deployment->getAttribute('buildEndedAt'));
                }
            } catch (\RuntimeException $error) {
                if (\in_array($jobId, ['claim-timeout', 'claim-callback'], true)) {
                    $this->assertSame('Claim timeout', $error->getMessage());
                    $this->assertLessThan($limit, $i);
                    if ($i + 1 < $limit) {
                        $this->assertNull($deployment->getAttribute('buildDuration'));
                        $this->assertNull($deployment->getAttribute('buildEndedAt'));
                        $this->assertSame([], $metrics);
                    }
                    continue;
                }
                $this->assertSame('release', $jobId);
                $this->assertSame('Release failed', $error->getMessage());
                $this->assertSame('failed', $function->getAttribute('latestDeploymentStatus'));
                $this->assertSame(['processing', 'failed'], \array_column($notifications, 'status'));
                $this->assertSame(['failure'], $commitStates);
            }
        }
        if ($jobId === 'claim-callback') {
            $this->assertSame(['processing', 'failed'], \array_column($notifications, 'status'));
        }
        if ($jobId === 'claim-timeout') {
            $this->assertSame(['processing', 'failed', 'failed'], \array_column($notifications, 'status'));
            $this->assertNull($notifications[1]['buildEndedAt']);
            $this->assertNull($notifications[1]['buildDuration']);
            $this->assertSame($deployment->getArrayCopy(), $notifications[2]);
            $this->assertSame(['failure'], $commitStates);
            $this->assertSame('failed', $function->getAttribute('latestDeploymentStatus'));
            $this->assertNotNull($deployment->getAttribute('buildEndedAt'));
            $this->assertSame(0, $deployment->getAttribute('buildDuration'));
            $this->assertSame(1, $metrics[METRIC_BUILDS_FAILED]);
            $this->assertSame(0, $metrics[METRIC_BUILDS_COMPUTE]);
            $this->assertSame(0, $metrics[METRIC_BUILDS_MB_SECONDS]);
        }
        if ($jobId === 'callback' || $jobId === 'claim-callback') {
            $this->assertSame(7, $deployment->getAttribute('buildDuration'));
        }
        if ($status === 'canceled') {
            $this->assertSame(3000, $metrics[METRIC_BUILDS_COMPUTE]);
            $this->assertSame(1536, $metrics[METRIC_BUILDS_MB_SECONDS]);
        }
        if (isset($requests)) {
            $post = 'POST /v1/jobs';
            $get = 'GET /v1/jobs/project-deployment-build';
            $this->assertSame(match ($jobId) {
                'checkout', 'root' => [],
                'retry' => [$post, $post, $get, $post],
                'different-build', 'project-deployment-build', 'exit', 'artifact' => [$post, $get],
                'unavailable' => \array_merge(...\array_fill(0, 5, [$post, $get])),
                default => [$post],
            }, $requests);
        }
        $this->assertSame($status, $deployment->getAttribute('status'));
        if ($jobId === 'root') {
            $this->assertStringContainsString('Root directory must stay inside the repository.', (string) $deployment->getAttribute('buildLogs'));
            $this->assertSame('failed', $function->getAttribute('latestDeploymentStatus'));
        }
        if ($status === 'failed' && $jobId === null) {
            $this->assertStringContainsString('Deployment limit reached', (string) $deployment->getAttribute('buildLogs'));
            $this->assertStringNotContainsString('internal error', (string) $deployment->getAttribute('buildLogs'));
            $this->assertSame(['failure'], $commitStates, 'The commit must be reported as failed');
        }
    }
}
