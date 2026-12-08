<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\VCS\Http\Origin\Events;

use Appwrite\Platform\Modules\VCS\Http\Origin\Events\Create;
use Utopia\Database\Document;

/**
 * Origin's events action, recording the deployments it would create instead of creating them.
 */
final class RecordingCreate extends Create
{
    /** @var list<array{string, list<string>}> The installation and repositories of each deployment, in order */
    public array $deployments = [];

    protected function createGitDeployments(mixed ...$arguments): void
    {
        [, $providerInstallationId, $repositories] = $arguments;

        $this->deployments[] = [\strval($providerInstallationId), \array_values(\array_map(fn (Document $repository): string => $repository->getId(), $repositories))];
    }
}
