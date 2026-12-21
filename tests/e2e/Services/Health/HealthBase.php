<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Health;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\System\System;

abstract class HealthBase extends Scope
{
    use ProjectCustom;
    use SideServer;

    protected function getProjectId(): string
    {
        return $this->getProject()['$id'];
    }

    protected function healthHeaders(): array
    {
        // Create the project on the normal endpoint before exercising the Health module directly.
        $projectId = $this->getProjectId();
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $this->client->setEndpoint($rust);
            $this->client->addHeader('host', (string) \parse_url($this->endpoint, PHP_URL_HOST));
            // A declined request must fail here instead of being served by the PHP fallback.
            $this->client->addHeader('x-appwrite-fallback', '1');
        }

        return ['x-appwrite-project' => $projectId];
    }

    protected function callGet(string $path, array $query = []): array
    {
        return $this->client->call(Client::METHOD_GET, $path, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProjectId(),
        ], $this->getHeaders()), $query);
    }
}
