<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Vcs\DeliveredCommit;
use PHPUnit\Framework\TestCase;
use Utopia\VCS\Adapter\Git;
use Utopia\VCS\Exception\RepositoryNotFound;

final class DeliveredCommitTest extends TestCase
{
    public function testAPushOfTheBranchHeadIsTrusted(): void
    {
        $commits = new DeliveredCommit($this->instanceWideSecretProvider(branchHead: 'head123'));

        $this->assertTrue($commits->isTrusted('owner', 'repository', 'main', '', 'head123'));
    }

    public function testAPushNamingACommitThatIsNotTheBranchHeadIsNotTrusted(): void
    {
        $commits = new DeliveredCommit($this->instanceWideSecretProvider(branchHead: 'head123'));

        $this->assertFalse($commits->isTrusted('owner', 'repository', 'main', '', 'forged9'));
    }

    public function testAPushToABranchTheProviderCannotFindIsNotTrusted(): void
    {
        $git = $this->createStub(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('getLatestCommit')->willThrowException(new RepositoryNotFound('Branch not found'));

        $this->assertFalse((new DeliveredCommit($git))->isTrusted('owner', 'repository', 'gone', '', 'head123'));
    }

    public function testAPullRequestOfItsHeadIsTrusted(): void
    {
        $commits = new DeliveredCommit($this->instanceWideSecretProvider(pullRequestHead: 'head123'));

        $this->assertTrue($commits->isTrusted('owner', 'repository', 'feature', '5', 'head123'));
    }

    public function testAPullRequestWhoseHeadIsAnotherCommitIsNotTrusted(): void
    {
        $commits = new DeliveredCommit($this->instanceWideSecretProvider(branchHead: 'forged9', pullRequestHead: 'head123'));

        $this->assertFalse($commits->isTrusted('owner', 'repository', 'feature', '5', 'forged9'), 'A pull request delivery must be checked against the pull request, not the branch');
    }

    public function testADeliveryWithoutACommitIsNotTrusted(): void
    {
        $commits = new DeliveredCommit($this->instanceWideSecretProvider(branchHead: ''));

        $this->assertFalse($commits->isTrusted('owner', 'repository', 'main', '', ''));
    }

    public function testAnInstallationScopedDeliveryIsTrustedWithoutALookup(): void
    {
        $git = $this->createMock(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION, Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->expects($this->never())->method('getLatestCommit');
        $git->expects($this->never())->method('getPullRequest');

        $this->assertTrue((new DeliveredCommit($git))->isTrusted('owner', 'repository', 'main', '', 'abc123'));
    }

    public function testABranchHeadIsLookedUpOncePerDelivery(): void
    {
        $git = $this->createMock(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->expects($this->once())->method('getLatestCommit')->willReturn(['commitHash' => 'head123']);

        $commits = new DeliveredCommit($git);
        $commits->isTrusted('owner', 'repository', 'main', '', 'head123');

        $this->assertTrue($commits->isTrusted('owner', 'repository', 'main', '', 'head123'));
    }

    /**
     * A provider that signs every delivery with the one instance-wide secret,
     * reporting $branchHead as the head of any branch and $pullRequestHead as
     * the head of any pull request.
     */
    private function instanceWideSecretProvider(string $branchHead = '', string $pullRequestHead = ''): Git
    {
        $git = $this->createStub(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('getLatestCommit')->willReturn(['commitHash' => $branchHead]);
        $git->method('getPullRequest')->willReturn(['number' => 5, 'head' => ['ref' => 'feature', 'sha' => $pullRequestHead]]);

        return $git;
    }
}
