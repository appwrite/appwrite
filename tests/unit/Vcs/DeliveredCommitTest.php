<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Vcs\DeliveredCommit;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\VCS\Adapter\Git;

final class DeliveredCommitTest extends TestCase
{
    public function testAPullRequestCommitIsTrustedAtItsHeadOnItsBranch(): void
    {
        $commit = new DeliveredCommit($this->provider(['head' => ['ref' => 'feature', 'sha' => 'head123']]));

        $this->assertTrue($commit->isTrusted('owner', 'repository', 'feature', '5', 'head123'));
    }

    public function testAPullRequestCommitThatIsNotItsHeadIsNotTrusted(): void
    {
        $commit = new DeliveredCommit($this->provider(['head' => ['ref' => 'feature', 'sha' => 'head123']]));

        $this->assertFalse($commit->isTrusted('owner', 'repository', 'feature', '5', 'main456'));
        $this->assertFalse($commit->isTrusted('owner', 'repository', 'main', '5', 'head123'), 'Another branch is not trusted');
    }

    public function testPullRequestZeroIsLookedUpLikeAnyOther(): void
    {
        // No provider has pull request 0, so the lookup's not-found refuses the delivery
        $commit = new DeliveredCommit($this->provider(['head' => ['ref' => 'feature', 'sha' => 'head123']]));

        $this->expectExceptionCode(404);
        $commit->isTrusted('owner', 'repository', 'feature', '0', 'head123');
    }

    public function testEveryCommitIsTrustedWithInstallationScopedWebhooks(): void
    {
        $git = $this->createStub(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_INSTALLATION]);

        $this->assertTrue((new DeliveredCommit($git))->isTrusted('owner', 'repository', 'feature', '5', 'anything'));
    }

    /**
     * @return iterable<string, array{0: array<string, mixed>, 1: ?bool}>
     */
    public static function forks(): iterable
    {
        yield 'same repository' => [['head' => ['ref' => 'feature', 'sha' => 'head123', 'repo' => ['full_name' => 'owner/repository']], 'base' => ['repo' => ['full_name' => 'Owner/Repository']]], false];
        yield 'fork' => [['head' => ['ref' => 'feature', 'sha' => 'head123', 'repo' => ['full_name' => 'fork/repository']], 'base' => ['repo' => ['full_name' => 'owner/repository']]], true];
        yield 'adapter says fork' => [['head' => ['ref' => 'feature', 'sha' => 'head123'], 'external' => true], true];
        yield 'adapter says internal' => [['head' => ['ref' => 'feature', 'sha' => 'head123'], 'external' => false], false];
        yield 'provider does not say' => [['head' => ['ref' => 'feature', 'sha' => 'head123']], null];
    }

    /**
     * @param array<string, mixed> $pullRequest
     */
    #[DataProvider('forks')]
    public function testForkStatusIsTheProvidersWord(array $pullRequest, ?bool $external): void
    {
        $commit = new DeliveredCommit($this->provider($pullRequest));
        $commit->isTrusted('owner', 'repository', 'feature', '5', 'head123');

        $this->assertSame($external, $commit->isExternal('owner', 'repository', '5'));
    }

    public function testForkStatusIsUnknownBeforeThePullRequestIsRead(): void
    {
        $this->assertNull((new DeliveredCommit($this->provider([])))->isExternal('owner', 'repository', '5'));
    }

    /**
     * @return iterable<string, array{0: \Throwable, 1: bool}>
     */
    public static function failures(): iterable
    {
        yield 'server error' => [new \Exception('Failed to get pull request: HTTP 503', 503), true];
        yield 'rate limited' => [new \Exception('Failed to get pull request: HTTP 429', 429), true];
        yield 'timed out' => [new \Exception('Failed to get pull request: HTTP 408', 408), true];
        yield 'unreachable' => [new \Exception('Connection refused with status code 0', 0, new UnreachableProvider('Connection refused')), true];
        yield 'not found' => [new \Exception('Failed to get pull request: HTTP 404', 404), false];
        yield 'forbidden' => [new \Exception('Failed to get pull request: HTTP 403', 403), false];
        yield 'no pull request API' => [new \Exception('Pull request API is not supported by Gogs'), false];
    }

    #[DataProvider('failures')]
    public function testOnlyFailuresARetryCanFixAreTransient(\Throwable $error, bool $transient): void
    {
        $this->assertSame($transient, DeliveredCommit::isTransient($error));
    }

    /**
     * A provider signing deliveries with the instance-wide secret, whose pull
     * request #5 of owner/repository is $pullRequest.
     *
     * @param array<string, mixed> $pullRequest
     */
    private function provider(array $pullRequest): Git
    {
        $git = $this->createStub(Git::class);
        $git->method('getSupportedWebhookScopes')->willReturn([Git::WEBHOOK_SCOPE_REPOSITORY]);
        $git->method('getPullRequest')->willReturnCallback(static function (string $owner, string $repository, int $number) use ($pullRequest): array {
            if ($owner !== 'owner' || $repository !== 'repository' || $number !== 5) {
                throw new \Exception('Failed to get pull request: HTTP 404', 404);
            }

            return ['number' => $number, ...$pullRequest];
        });

        return $git;
    }
}

/**
 * An HTTP client failure: the provider could not be reached at all.
 */
final class UnreachableProvider extends \RuntimeException implements ClientExceptionInterface
{
}
