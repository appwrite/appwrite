<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Platform\Modules\VCS\Http\GitHub\Deployment;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

final class ClosedPullRequestRecorder
{
    use Deployment;

    /** @var list<array{string, string, string}> */
    public array $calls = [];

    /**
     * @param array<string, mixed> $parsedPayload
     * @param array<Document> $repositories
     */
    public function close(array $parsedPayload, array $repositories, Database $dbForPlatform, Authorization $authorization): void
    {
        $this->closePullRequest($parsedPayload, $repositories, $dbForPlatform, fn () => null, $authorization);
    }

    protected function afterPullRequestClosed(Document $project, Document $repository, string $providerBranch, Database $dbForPlatform, callable $getProjectDB, Authorization $authorization): void
    {
        if ($repository->getId() === 'failing') {
            throw new \RuntimeException('detach failed');
        }

        $this->calls[] = [$project->getId(), $repository->getId(), $providerBranch];
    }
}
