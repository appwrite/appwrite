<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\VCS\Http\GitHub\Deployment;
use OpenRuntimes\Orchestrator\Jobs;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\VCS\Adapter\Git;

final class GitDeploymentsTest extends TestCase
{
    /** @var array<string, Document> The project database's deployments, by id */
    private array $deployments = [];

    public function testARefusedPushIsReportedAsFailedToTheProvider(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->assertRefusedPush();
        } finally {
            Config::setParam('pools-database', $previousPools);
        }
    }

    public function testAPushOfTheBranchHeadIsBuiltOnAProviderWithAnInstanceWideSecret(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->pushWithInstanceWideSecret('head123', 'head123');
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $deployment = \reset($this->deployments);
        $this->assertInstanceOf(Document::class, $deployment, 'A push of the branch head must be built');
        $this->assertSame('head123', $deployment->getAttribute('providerCommitHash'));
        $this->assertTrue($deployment->getAttribute('activate'), 'A push of the production branch must go live');
    }

    public function testAPushNamingACommitThatIsNotTheBranchHeadIsRefused(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->pushWithInstanceWideSecret('rollback9', 'head123');
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([], $this->deployments, 'A push naming a commit the branch does not point at must not be built');
    }

    public function testAPullRequestOnABuiltBranchLinksTheDeploymentItsPushMade(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->assertPullRequestComment();
        } finally {
            Config::setParam('pools-database', $previousPools);
        }
    }

    public function testACommentCatchesUpWithABuildThatFinishedWhileItWasWritten(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->assertCommentCatchesUpWithItsBuild();
        } finally {
            Config::setParam('pools-database', $previousPools);
        }
    }

    public function testAnExternalPullRequestAtItsHeadIsCommentedOnAndAwaitsAuthorization(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123']);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([5], $comments, 'The pull request must be commented on');
        $this->assertSame([['head123', 'action_required']], $checks, 'The head must wait for the contributor to be authorized');
    }

    public function testAPullRequestDeliveryNamingACommitThatIsNotItsHeadIsRefused(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'main456', ['ref' => 'feature', 'sha' => 'head123']);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([], $comments, 'A forged delivery must not comment on the pull request');
        $this->assertSame([], $checks, 'A forged delivery must not mark a commit as waiting for authorization');
    }

    public function testAPullRequestDeliveryNamingAnotherBranchIsRefused(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('main', 'head123', ['ref' => 'feature', 'sha' => 'head123']);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([], $comments);
        $this->assertSame([], $checks);
    }

    public function testADeliveryNamingPullRequestZeroIsRefused(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            // The commit is the branch head, so only the pull request check can refuse it.
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123'], '0');
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([], $comments);
        $this->assertSame([], $checks, 'Pull request 0 must not pass as a push and mark the branch head as waiting for authorization');
    }

    public function testAPullRequestTheDeliveryCallsExternalIsNotHeldWhenTheProviderReportsItInternal(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            // A forged delivery names a real same-repository pull request at its head but claims a fork
            [, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123', 'repo' => ['full_name' => 'owner/repository']], '5', [
                'base' => ['ref' => 'main', 'repo' => ['full_name' => 'owner/repository']],
            ]);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertNotContains(['head123', 'action_required'], $checks, 'A forged fork claim must not block the pull request');
    }

    public function testAPullRequestTheProviderReportsAsAForkAwaitsAuthorization(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123', 'repo' => ['full_name' => 'fork/repository']], '5', [
                'base' => ['ref' => 'main', 'repo' => ['full_name' => 'owner/repository']],
            ]);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([5], $comments);
        $this->assertSame([['head123', 'action_required']], $checks);
    }

    public function testAPullRequestTheDeliveryCallsInternalAwaitsAuthorizationWhenTheProviderDoesNotSay(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            // The provider reports the head but not its repository, as for a deleted fork
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123'], '5', [], null, false);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([5], $comments);
        $this->assertSame([['head123', 'action_required']], $checks, 'A delivery must not pass a pull request off as internal when the provider does not confirm it');
    }

    public function testAnUnreachableProviderFailsTheDeliverySoItIsRetried(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            $this->expectException(Exception::class);
            $this->pullRequestWithInstanceWideSecret('feature', 'head123', ['ref' => 'feature', 'sha' => 'head123'], '5', [], new \Exception('Failed to get pull request: HTTP 503', 503));
        } finally {
            Config::setParam('pools-database', $previousPools);
        }
    }

    public function testADeliveryNamingAPullRequestTheProviderDoesNotHaveIsRefused(): void
    {
        $previousPools = Config::getParam('pools-database', []);
        Config::setParam('pools-database', ['db_main']);
        try {
            [$comments, $checks] = $this->pullRequestWithInstanceWideSecret('feature', 'head123', null);
        } finally {
            Config::setParam('pools-database', $previousPools);
        }

        $this->assertSame([], $comments);
        $this->assertSame([], $checks);
    }

    /**
     * A pull request, or trail, opens on a branch whose push already built:
     * the comment pass deploys nothing, so its comment must show that
     * deployment, rendered for a provider that displays no images.
     */
    private function assertPullRequestComment(): void
    {
        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'database' => 'db_main', 'region' => 'default']);
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'repositoryId' => 'repository',
            'providerBranch' => 'main',
        ]);
        $repository = new Document([
            '$id' => 'repository',
            '$sequence' => '20',
            'projectId' => 'project',
            'resourceId' => 'function',
            'resourceType' => 'function',
            'providerRepositoryId' => '42',
            'installationId' => 'installation',
            'installationInternalId' => '30',
        ]);
        $pushed = new Document(['$id' => 'pushed', '$sequence' => '40', 'status' => 'ready']);

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturn($function);
        $dbForProject->method('findOne')->willReturn($pushed);
        $dbForProject->method('createDocument')->willReturnCallback(function (string $collection, Document $document): Document {
            $this->deployments[$document->getId()] = $document;
            return $document;
        });

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn($project);
        $dbForPlatform->method('findOne')->willReturn(new Document());

        $comment = '';
        $git = $this->createStub(Git::class);
        $git->method('getName')->willReturn('entire');
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION]);
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        $git->method('supportsCommentImages')->willReturn(false);
        $git->method('createComment')->willReturnCallback(static function (string $owner, string $repository, int $number, string $body) use (&$comment): string {
            $comment = $body;
            return $number . '-discussion';
        });

        (new GitDeployments())->push(
            vcs: $git,
            providerInstallationId: '7',
            repositories: [$repository],
            providerBranch: 'feature',
            providerBranchUrl: '',
            providerRepositoryName: 'repository',
            providerRepositoryUrl: '',
            providerRepositoryOwner: 'owner',
            providerCommitHash: 'abc123',
            providerCommitAuthor: '',
            providerCommitAuthorUrl: '',
            providerCommitMessage: 'Add a pricing page',
            providerCommitUrl: '',
            providerPullRequestId: '5',
            providerAffectedFiles: [],
            external: false,
            dbForPlatform: $dbForPlatform,
            authorization: new Authorization(),
            bus: $this->createStub(Bus::class),
            getProjectDB: static fn () => $dbForProject,
            platform: ['apiHostname' => 'localhost', 'consoleUrl' => 'https://console.localhost', 'consoleHostname' => 'console.localhost'],
            deploymentsFactory: static fn () => throw new \LogicException('A comment pass must not deploy'),
        );

        $this->assertSame([], $this->deployments, 'The comment pass must not deploy');
        $this->assertStringContainsString('/functions/function/deployments/pushed)', $comment, 'The comment must link the deployment the push made');
        $this->assertStringContainsString('_Ready_', $comment);
        $this->assertStringNotContainsString('<picture>', $comment, 'A provider that displays no images must get none');
    }

    /**
     * The push's build finishes while the comment pass writes its comment:
     * the build reported before the comment was linked to it, so the pass
     * brings the comment to the state the build ended in.
     */
    private function assertCommentCatchesUpWithItsBuild(): void
    {
        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'database' => 'db_main', 'region' => 'default']);
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'repositoryId' => 'repository',
            'providerBranch' => 'main',
        ]);
        $repository = new Document([
            '$id' => 'repository',
            '$sequence' => '20',
            'projectId' => 'project',
            'resourceId' => 'function',
            'resourceType' => 'function',
            'providerRepositoryId' => '42',
            'installationId' => 'installation',
            'installationInternalId' => '30',
        ]);
        // The pass reads the build running; once linked, it has finished
        $building = new Document(['$id' => 'pushed', '$sequence' => '40', 'status' => 'processing']);
        $built = new Document(['$id' => 'pushed', '$sequence' => '40', 'status' => 'ready', 'providerCommentId' => '5-discussion']);

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturnCallback(static fn (string $collection): Document => $collection === 'deployments' ? $built : $function);
        $dbForProject->method('findOne')->willReturn($building);

        // A webhook checks permissions, so the comment lock must be taken and released without them
        $authorization = new Authorization();
        $lockChecks = [];
        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn($project);
        $dbForPlatform->method('findOne')->willReturn(new Document());
        $dbForPlatform->method('createDocument')->willReturnCallback(static function (string $collection, Document $document) use ($authorization, &$lockChecks): Document {
            if ($collection === 'vcsCommentLocks') {
                $lockChecks[] = $authorization->getStatus();
            }
            return $document;
        });
        $dbForPlatform->method('deleteDocument')->willReturnCallback(static function (string $collection) use ($authorization, &$lockChecks): bool {
            if ($collection === 'vcsCommentLocks') {
                $lockChecks[] = $authorization->getStatus();
            }
            return true;
        });

        $comment = '';
        $git = $this->createStub(Git::class);
        $git->method('getName')->willReturn('entire');
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION]);
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        $git->method('supportsCommentImages')->willReturn(false);
        $git->method('createComment')->willReturnCallback(static function (string $owner, string $repository, int $number, string $body) use (&$comment): string {
            $comment = $body;
            return $number . '-discussion';
        });
        $git->method('getComment')->willReturnCallback(static function () use (&$comment): string {
            return $comment;
        });
        $git->method('updateComment')->willReturnCallback(static function (string $owner, string $repository, string $id, string $body) use (&$comment): string {
            $comment = $body;
            return $id;
        });

        (new GitDeployments())->push(
            vcs: $git,
            providerInstallationId: '7',
            repositories: [$repository],
            providerBranch: 'feature',
            providerBranchUrl: '',
            providerRepositoryName: 'repository',
            providerRepositoryUrl: '',
            providerRepositoryOwner: 'owner',
            providerCommitHash: 'abc123',
            providerCommitAuthor: '',
            providerCommitAuthorUrl: '',
            providerCommitMessage: 'Add a pricing page',
            providerCommitUrl: '',
            providerPullRequestId: '5',
            providerAffectedFiles: [],
            external: false,
            dbForPlatform: $dbForPlatform,
            authorization: $authorization,
            bus: $this->createStub(Bus::class),
            getProjectDB: static fn () => $dbForProject,
            platform: ['apiHostname' => 'localhost', 'consoleUrl' => 'https://console.localhost', 'consoleHostname' => 'console.localhost'],
            deploymentsFactory: static fn () => throw new \LogicException('A comment pass must not deploy'),
        );

        $this->assertStringContainsString('_Ready_', $comment, 'The comment must show the state the build finished in');
        $this->assertStringNotContainsString('_Building_', $comment);
        $this->assertSame([false, false], $lockChecks, 'The comment lock must be taken and released with permissions skipped');
    }

    /**
     * A push delivered by a provider that authenticates every delivery with the one
     * instance-wide secret Appwrite registers on each connected repository's webhook, so
     * the body speaks for no particular repository: $providerCommitHash is the commit the
     * delivery claims the branch now points at, $head the commit the provider reports it
     * actually points at. The deployments the push makes are left in $this->deployments.
     */
    private function pushWithInstanceWideSecret(string $providerCommitHash, string $head): void
    {
        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'database' => 'db_main', 'region' => 'default']);
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'runtime' => array_key_first(Config::getParam('runtimes-v2')),
            'entrypoint' => 'index.js',
            'repositoryId' => 'repository',
            'providerBranch' => 'main',
        ]);
        $repository = new Document([
            '$id' => 'repository',
            '$sequence' => '20',
            'projectId' => 'project',
            'resourceId' => 'function',
            'resourceType' => 'function',
            'providerRepositoryId' => '42',
            'installationId' => 'installation',
            'installationInternalId' => '30',
        ]);

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturnCallback(function (string $collection, string $id) use ($function): Document {
            return clone ($collection === 'deployments' ? $this->deployments[$id] : $function);
        });
        $dbForProject->method('createDocument')->willReturnCallback(function (string $collection, Document $document): Document {
            $document->setAttribute('$sequence', '1');
            $this->deployments[$document->getId()] = $document;
            return clone $document;
        });
        $dbForProject->method('updateDocuments')->willReturnCallback(function (string $collection, Document $update): int {
            foreach ($this->deployments as $deployment) {
                $deployment->setAttributes($update->getArrayCopy());
            }
            return \count($this->deployments);
        });

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn($project);
        $dbForPlatform->method('find')->willReturn([]);
        $dbForPlatform->method('findOne')->willReturn(new Document());

        $git = $this->createStub(Git::class);
        $git->method('getName')->willReturn('gitea');
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('getLatestCommit')->willReturn(['commitHash' => $head]);
        $git->method('supportsRepositoryArchives')->willReturn(true);
        $git->method('getRepositoryPresignedUrl')->willReturn('https://example.com/archive.tar.gz');

        $platform = ['apiHostname' => 'localhost', 'consoleUrl' => 'https://console.localhost', 'consoleHostname' => 'console.localhost'];
        $client = $this->createStub(ClientInterface::class);
        $publisherForBuilds = $this->createStub(BuildPublisher::class);
        // The deployment is persisted and refused before it is queued, so the push is
        // observable through the deployments it made without a build running.
        $deploymentsFactory = static fn (Database $dbForProject, Document $project): Deployments => new readonly class (new Jobs($client), $dbForProject, $project, $platform, $publisherForBuilds) extends Deployments {
            protected function admit(Document $resource, Document $deployment): void
            {
                throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED, 'Deployment limit reached');
            }
        };

        (new GitDeployments())->push(
            vcs: $git,
            providerInstallationId: '7',
            repositories: [$repository],
            providerBranch: 'main',
            providerBranchUrl: '',
            providerRepositoryName: 'repository',
            providerRepositoryUrl: '',
            providerRepositoryOwner: 'owner',
            providerCommitHash: $providerCommitHash,
            providerCommitAuthor: '',
            providerCommitAuthorUrl: '',
            providerCommitMessage: 'Update index.js',
            providerCommitUrl: '',
            providerPullRequestId: '',
            providerAffectedFiles: [],
            external: false,
            dbForPlatform: $dbForPlatform,
            authorization: new Authorization(),
            bus: $this->createStub(Bus::class),
            getProjectDB: static fn () => $dbForProject,
            platform: $platform,
            deploymentsFactory: $deploymentsFactory,
        );
    }

    /**
     * An external pull request, #5 unless named, delivered by a provider that authenticates every delivery with
     * the one instance-wide secret, naming $providerBranch and $providerCommitHash. $head is the
     * pull request's head as the provider reports it, null when the provider has no such pull
     * request. Returns the pull requests commented on and the checks written, as [sha, state].
     *
     * @param array<string, mixed>|null $head
     * @param array<string, mixed> $pullRequest Further fields of the pull request as the provider reports it
     * @return array{0: list<int>, 1: list<array{0: string, 1: string}>}
     */
    private function pullRequestWithInstanceWideSecret(string $providerBranch, string $providerCommitHash, ?array $head, string $providerPullRequestId = '5', array $pullRequest = [], ?\Throwable $lookupError = null, bool $external = true): array
    {
        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'database' => 'db_main', 'region' => 'default']);
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'repositoryId' => 'repository',
            'providerBranch' => 'main',
        ]);
        $repository = new Document([
            '$id' => 'repository',
            '$sequence' => '20',
            'projectId' => 'project',
            'resourceId' => 'function',
            'resourceType' => 'function',
            'providerRepositoryId' => '42',
            'installationId' => 'installation',
            'installationInternalId' => '30',
        ]);

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturn($function);
        $dbForProject->method('findOne')->willReturn(new Document());

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn($project);
        $dbForPlatform->method('findOne')->willReturn(new Document());
        $dbForPlatform->method('createDocument')->willReturnCallback(static fn (string $collection, Document $document): Document => $document);

        $comments = [];
        $checks = [];
        $git = $this->createStub(Git::class);
        $git->method('getName')->willReturn('gitea');
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('getLatestCommit')->willReturn(['commitHash' => $providerCommitHash]);
        $git->method('getPullRequest')->willReturnCallback(static function (string $owner, string $repository, int $number) use ($head, $pullRequest, $lookupError): array {
            if ($lookupError !== null) {
                throw $lookupError;
            }
            if ($head === null || $owner !== 'owner' || $repository !== 'repository' || $number !== 5) {
                throw new \Exception('Failed to get pull request: HTTP 404', 404);
            }

            return ['number' => $number, 'head' => $head, ...$pullRequest];
        });
        $git->method('createComment')->willReturnCallback(static function (string $owner, string $repository, int $number) use (&$comments): string {
            $comments[] = $number;
            return '99';
        });
        $git->method('updateCheck')->willReturnCallback(static function (string $owner, string $repository, string $sha, string $state) use (&$checks): void {
            $checks[] = [$sha, $state];
        });

        (new GitDeployments())->push(
            vcs: $git,
            providerInstallationId: '7',
            repositories: [$repository],
            providerBranch: $providerBranch,
            providerBranchUrl: '',
            providerRepositoryName: 'repository',
            providerRepositoryUrl: '',
            providerRepositoryOwner: 'owner',
            providerCommitHash: $providerCommitHash,
            providerCommitAuthor: '',
            providerCommitAuthorUrl: '',
            providerCommitMessage: 'Add a pricing page',
            providerCommitUrl: '',
            providerPullRequestId: $providerPullRequestId,
            providerAffectedFiles: [],
            external: $external,
            dbForPlatform: $dbForPlatform,
            authorization: new Authorization(),
            bus: $this->createStub(Bus::class),
            getProjectDB: static fn () => $dbForProject,
            platform: ['apiHostname' => 'localhost', 'consoleUrl' => 'https://console.localhost', 'consoleHostname' => 'console.localhost'],
            deploymentsFactory: static fn () => throw new \LogicException('A pull request delivery must not deploy'),
        );

        return [$comments, $checks];
    }

    private function assertRefusedPush(): void
    {
        $project = new Document(['$id' => 'project', '$sequence' => '5', 'name' => 'Project', 'database' => 'db_main', 'region' => 'default']);
        $function = new Document([
            '$id' => 'function',
            '$sequence' => '10',
            '$collection' => 'functions',
            'name' => 'Starter',
            'runtime' => array_key_first(Config::getParam('runtimes-v2')),
            'entrypoint' => 'index.js',
            'repositoryId' => 'repository',
            'providerBranch' => 'main',
        ]);
        $repository = new Document([
            '$id' => 'repository',
            '$sequence' => '20',
            'projectId' => 'project',
            'resourceId' => 'function',
            'resourceType' => 'function',
            'providerRepositoryId' => '42',
            'installationId' => 'installation',
            'installationInternalId' => '30',
        ]);

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('getDocument')->willReturnCallback(function (string $collection, string $id) use ($function): Document {
            return clone ($collection === 'deployments' ? $this->deployments[$id] : $function);
        });
        $dbForProject->method('createDocument')->willReturnCallback(function (string $collection, Document $document): Document {
            $document->setAttribute('$sequence', '1');
            $this->deployments[$document->getId()] = $document;
            return clone $document;
        });
        $dbForProject->method('updateDocuments')->willReturnCallback(function (string $collection, Document $update): int {
            foreach ($this->deployments as $deployment) {
                $deployment->setAttributes($update->getArrayCopy());
            }
            return \count($this->deployments);
        });

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturn($project);
        $dbForPlatform->method('find')->willReturn([new Document(['providerCommentId' => 'comment'])]);
        $dbForPlatform->method('findOne')->willReturn(new Document());

        $commitStates = [];
        $comment = '';
        $git = $this->createStub(Git::class);
        $git->method('getName')->willReturn('github');
        $git->method('getOwnerName')->willReturn('owner');
        $git->method('getRepositoryName')->willReturn('repository');
        // A GitHub App's webhook secret is the App's own, so its deliveries are taken as they come
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION, Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('supportsRepositoryArchives')->willReturn(true);
        $git->method('getRepositoryPresignedUrl')->willReturn('https://example.com/archive.tar.gz');
        $git->method('updateCheck')->willReturnCallback(static function (string $owner, string $repository, string $sha, string $state) use (&$commitStates): void {
            $commitStates[] = $state;
        });
        $git->method('getComment')->willReturnCallback(static function () use (&$comment): string {
            return $comment;
        });
        $git->method('updateComment')->willReturnCallback(static function (string $owner, string $repository, string $id, string $body) use (&$comment): string {
            $comment = $body;
            return $id;
        });

        $platform = ['apiHostname' => 'localhost', 'consoleUrl' => 'https://console.localhost', 'consoleHostname' => 'console.localhost'];
        $client = $this->createStub(ClientInterface::class);
        $publisherForBuilds = $this->createStub(BuildPublisher::class);
        $deploymentsFactory = static fn (Database $dbForProject, Document $project): Deployments => new readonly class (new Jobs($client), $dbForProject, $project, $platform, $publisherForBuilds) extends Deployments {
            protected function admit(Document $resource, Document $deployment): void
            {
                throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED, 'Deployment limit reached');
            }
        };

        (new GitDeployments())->push(
            vcs: $git,
            providerInstallationId: '7',
            repositories: [$repository],
            providerBranch: 'main',
            providerBranchUrl: '',
            providerRepositoryName: 'repository',
            providerRepositoryUrl: '',
            providerRepositoryOwner: 'owner',
            providerCommitHash: 'abc123',
            providerCommitAuthor: '',
            providerCommitAuthorUrl: '',
            providerCommitMessage: 'Update index.js',
            providerCommitUrl: '',
            providerPullRequestId: '',
            providerAffectedFiles: [],
            external: false,
            dbForPlatform: $dbForPlatform,
            authorization: new Authorization(),
            bus: $this->createStub(Bus::class),
            getProjectDB: static fn () => $dbForProject,
            platform: $platform,
            deploymentsFactory: $deploymentsFactory,
        );

        $this->assertSame(['failure'], $commitStates, 'The commit must be reported as failed');
        $this->assertStringContainsString('_Failed_', $comment, 'The PR comment must show the build failed');
        $this->assertStringNotContainsString('_Queued_', $comment, 'The PR comment must not wait on a build that never runs');
    }
}

final class GitDeployments
{
    use Deployment;

    public function push(mixed ...$arguments): void
    {
        $this->createGitDeployments(...$arguments);
    }
}
