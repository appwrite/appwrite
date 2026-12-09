<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Platform\Modules\VCS\Http\GitHub\Deployment;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class PullRequestClosedTest extends TestCase
{
    public function testHookRunsOncePerRepositoryWithAProject(): void
    {
        $handler = new class () {
            use Deployment;

            /** @var list<array{string, string, string}> */
            public array $calls = [];

            protected function afterPullRequestClosed(Document $project, Document $repository, string $providerBranch, Database $dbForPlatform, callable $getProjectDB, Authorization $authorization): void
            {
                if ($repository->getId() === 'failing') {
                    throw new \RuntimeException('detach failed');
                }

                $this->calls[] = [$project->getId(), $repository->getId(), $providerBranch];
            }

            /**
             * @param array<Document> $repositories
             */
            public function close(array $repositories, string $providerBranch, Database $dbForPlatform, Authorization $authorization): void
            {
                $this->closePullRequest($repositories, $providerBranch, $dbForPlatform, fn () => null, $authorization);
            }
        };

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => match ($id) {
            'project1', 'project2' => new Document(['$id' => $id]),
            default => new Document(),
        });

        $authorization = $this->createStub(Authorization::class);
        $authorization->method('skip')->willReturnCallback(fn (callable $callback): mixed => $callback());

        $handler->close([
            new Document(['$id' => 'repository1', 'projectId' => 'project1']),
            new Document(['$id' => 'failing', 'projectId' => 'project1']),
            new Document(['$id' => 'orphan', 'projectId' => 'deleted']),
            new Document(['$id' => 'repository2', 'projectId' => 'project2']),
        ], 'feature/login', $dbForPlatform, $authorization);

        $this->assertSame([
            ['project1', 'repository1', 'feature/login'],
            ['project2', 'repository2', 'feature/login'],
        ], $handler->calls);
    }
}
