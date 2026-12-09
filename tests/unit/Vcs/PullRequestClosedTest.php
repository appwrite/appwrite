<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Adapter\Git\Bitbucket;
use Utopia\VCS\Adapter\Git\Gitea;
use Utopia\VCS\Adapter\Git\GitHub;
use Utopia\VCS\Adapter\Git\GitLab;
use Utopia\VCS\Adapter\Git\Origin;

final class PullRequestClosedTest extends TestCase
{
    public function testHookRunsOncePerRepositoryWithAProject(): void
    {
        $handler = $this->handler();

        $handler->close(['branch' => 'feature/login', 'external' => false, 'pullRequestNumber' => 7], [
            new Document(['$id' => 'repository1', 'projectId' => 'project1']),
            new Document(['$id' => 'failing', 'projectId' => 'project1']),
            new Document(['$id' => 'orphan', 'projectId' => 'deleted']),
            new Document(['$id' => 'repository2', 'projectId' => 'project2']),
        ], $this->platform(), $this->authorization());

        $this->assertSame([
            ['project1', 'repository1', 'feature/login'],
            ['project2', 'repository2', 'feature/login'],
        ], $handler->calls);
    }

    public function testExternalPullRequestUntracksWithoutTheHook(): void
    {
        $handler = $this->handler();

        $dbForPlatform = $this->createMock(Database::class);
        $dbForPlatform->method('getDocument')->willReturn(new Document(['$id' => 'project1']));
        $dbForPlatform->expects($this->once())
            ->method('updateDocument')
            ->with('repositories', 'repository1', $this->callback(function (Document $update): bool {
                $this->assertSame([3], $update->getAttribute('providerPullRequestIds'));

                return true;
            }));

        $handler->close(['branch' => 'feature/login', 'external' => true, 'pullRequestNumber' => 7], [
            new Document(['$id' => 'repository1', 'projectId' => 'project1', 'providerPullRequestIds' => [7, 3]]),
        ], $dbForPlatform, $this->authorization());

        $this->assertSame([], $handler->calls, 'A fork can share a branch name with the repository, so closing it must not touch that branch\'s preview');
    }

    public function testPullRequestWithoutBranchSkipsTheHook(): void
    {
        $handler = $this->handler();

        $handler->close(['branch' => '', 'external' => false, 'pullRequestNumber' => 7], [
            new Document(['$id' => 'repository1', 'projectId' => 'project1']),
        ], $this->platform(), $this->authorization());

        $this->assertSame([], $handler->calls);
    }

    /**
     * @return iterable<string, array{Git, string, array<string, mixed>, bool}>
     */
    public static function closedPullRequests(): iterable
    {
        $cache = new Cache(new None());

        foreach ([false, true] as $fork) {
            $origin = $fork ? 'fork' : 'internal';

            yield "github {$origin}" => [new GitHub($cache), 'pull_request', [
                'action' => 'closed',
                'number' => 7,
                'installation' => ['id' => 1],
                'repository' => ['id' => 10, 'name' => 'app', 'owner' => ['login' => 'acme']],
                'pull_request' => [
                    'head' => ['ref' => 'feature-x', 'user' => ['login' => $fork ? 'fork' : 'acme']],
                    'base' => ['user' => ['login' => 'acme']],
                ],
            ], $fork];

            yield "bitbucket {$origin}" => [new Bitbucket($cache), 'pullrequest:fulfilled', [
                'repository' => ['full_name' => 'acme/app', 'name' => 'app'],
                'pullrequest' => [
                    'id' => 7,
                    'source' => ['branch' => ['name' => 'feature-x'], 'repository' => ['uuid' => $fork ? '{fork}' : '{app}']],
                    'destination' => ['repository' => ['uuid' => '{app}']],
                ],
            ], $fork];

            yield "gitlab {$origin}" => [new GitLab($cache), 'Merge Request Hook', [
                'project' => ['id' => 10, 'path_with_namespace' => 'acme/app'],
                'object_attributes' => [
                    'action' => 'merge',
                    'iid' => 7,
                    'source_branch' => 'feature-x',
                    'source_project_id' => $fork ? 11 : 10,
                    'target_project_id' => 10,
                ],
            ], $fork];

            yield "gitea {$origin}" => [new Gitea($cache), 'pull_request', [
                'action' => 'closed',
                'number' => 7,
                'repository' => ['id' => 10, 'name' => 'app', 'full_name' => 'acme/app', 'owner' => ['login' => 'acme']],
                'pull_request' => ['head' => ['ref' => 'feature-x', 'repo' => ['full_name' => $fork ? 'fork/app' : 'acme/app']]],
            ], $fork];
        }

        yield 'origin internal' => [new Origin($cache), Origin::EVENT_PULL_REQUEST . '.closed', [
            'pullRequest' => ['number' => 7, 'head' => ['ref' => 'refs/heads/feature-x']],
            'repository' => ['id' => 10, 'name' => 'app', 'owner' => ['slug' => 'acme']],
        ], false];
    }

    /**
     * @param array<string, mixed> $payload
     */
    #[DataProvider('closedPullRequests')]
    public function testEachProviderClosesOnlyInternalPullRequests(Git $adapter, string $event, array $payload, bool $fork): void
    {
        $parsedPayload = $adapter->getEvents($event, \json_encode($payload, JSON_THROW_ON_ERROR))[0];

        $this->assertSame('closed', $parsedPayload['action']);

        $handler = $this->handler();
        $handler->close($parsedPayload, [
            new Document(['$id' => 'repository1', 'projectId' => 'project1', 'providerPullRequestIds' => []]),
        ], $this->platform(), $this->authorization());

        $this->assertSame($fork ? [] : [['project1', 'repository1', 'feature-x']], $handler->calls);
    }

    private function handler(): ClosedPullRequestRecorder
    {
        return new ClosedPullRequestRecorder();
    }

    private function platform(): Database
    {
        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => match ($id) {
            'project1', 'project2' => new Document(['$id' => $id]),
            default => new Document(),
        });

        return $dbForPlatform;
    }

    private function authorization(): Authorization
    {
        $authorization = $this->createStub(Authorization::class);
        $authorization->method('skip')->willReturnCallback(fn (callable $callback): mixed => $callback());

        return $authorization;
    }
}
