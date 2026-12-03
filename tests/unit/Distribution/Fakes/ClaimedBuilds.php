<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Appwrite\Distribution\Builds;
use Utopia\Database\Document;

/**
 * Builds whose claim answers with what it was handed: the lease, the token, its project and its database.
 */
final readonly class ClaimedBuilds extends Builds
{
    /**
     * @return array<string, mixed>
     */
    #[\Override]
    public function claim(Document $lease, #[\SensitiveParameter] string $token): array
    {
        return [
            'leaseId' => $lease->getId(),
            'token' => $token,
            'projectId' => $this->project->getId(),
            'database' => $this->dbForProject,
        ];
    }
}
