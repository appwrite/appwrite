<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

use Appwrite\Event\Publisher\DistributionBuild as DistributionBuildPublisher;
use OpenRuntimes\Orchestrator\Jobs;
use Utopia\Cache\Cache;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Builds whose admission records every build it is shown and refuses with a scripted error.
 */
final readonly class GatedBuilds extends ExposedBuilds
{
    /**
     * @param array<string, mixed> $platform
     * @param \ArrayObject<int, Document> $admitted
     */
    public function __construct(
        Jobs $jobs,
        Jobs $signingJobs,
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        array $platform,
        DistributionBuildPublisher $publisher,
        Cache $cache,
        private ?\Throwable $refusal = null,
        public \ArrayObject $admitted = new \ArrayObject(),
    ) {
        parent::__construct($jobs, $signingJobs, $dbForProject, $dbForPlatform, $project, $platform, $publisher, $cache);
    }

    #[\Override]
    protected function admit(Document $app, Document $build): void
    {
        $this->admitted->append($build);

        if ($this->refusal !== null) {
            throw $this->refusal;
        }
    }
}
