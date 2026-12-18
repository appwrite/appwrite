<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Query;

final class ProjectKeysTest extends Scope
{
    use ProjectCustom;
    use ProjectDatabase;
    use SideServer;

    public function testCreateProjectCreatesItsFirstKey(): void
    {
        // Test for SUCCESS: POST /v1/projects writes the project with key version 1 and that key
        $project = $this->getProject(true);

        [$version, $keys] = $this->withFactory(function ($factory) use ($project): array {
            $platform = $factory->platform();
            $stored = $platform->getDocument('projects', $project['$id']);

            return [
                $stored->getAttribute('encryptionKeyVersion'),
                $platform->find('projectKeys', [Query::equal('projectInternalId', [$stored->getSequence()])]),
            ];
        });

        $this->assertSame(1, $version);
        $this->assertCount(1, $keys);
        $this->assertSame(1, $keys[0]->getAttribute('version'));
        $this->assertSame($project['$id'], $keys[0]->getAttribute('projectId'));
        $this->assertSame('active', $keys[0]->getAttribute('status'));
    }

    public function testConsoleHasItsFirstKeyFromBoot(): void
    {
        // A console write on a stack nothing has backfilled: the console's key v1 is there, made when the server started
        $this->getProject(true);

        $key = $this->withFactory(fn ($factory) => $factory->platform()->getDocument('projectKeys', 'console-1'));

        $this->assertFalse($key->isEmpty(), 'The console has no key version 1');
        $this->assertSame(1, $key->getAttribute('version'));
        $this->assertSame('console', $key->getAttribute('projectId'));
        $this->assertSame('active', $key->getAttribute('status'));
    }
}
