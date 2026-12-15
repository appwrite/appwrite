<?php

declare(strict_types=1);

namespace Utopia\VCS\Tests;

use Utopia\VCS\Adapter\Git\GitHub;

/**
 * GitHub with a movable API host, so a test can drive it against a local endpoint.
 */
final class ProviderGitHub extends GitHub
{
    public function setEndpoint(string $endpoint): void
    {
        $this->endpoint = $endpoint;
    }
}
