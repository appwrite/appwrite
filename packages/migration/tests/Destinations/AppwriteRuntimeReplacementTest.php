<?php

namespace Utopia\Migration\Tests\Destinations;

use PHPUnit\Framework\TestCase;
use Utopia\Migration\Destinations\Appwrite as AppwriteDestination;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Functions\Func;
use Utopia\Migration\Resources\Sites\Site;
use Utopia\Migration\Tests\Adapters\RecordingFunctions;
use Utopia\Migration\Tests\Adapters\RecordingSites;
use Utopia\Migration\Warning;

/**
 * A copy into a project that no longer offers a function's or site's runtime version, because it
 * is not enabled there or has reached the end of its life, is created on the version that
 * replaces it instead of failing with every variable and deployment that belongs to it.
 */
final class AppwriteRuntimeReplacementTest extends TestCase
{
    public function testFunctionOnARetiredVersionIsImportedOnItsReplacement(): void
    {
        $functions = new RecordingFunctions();
        $destination = (new RecordingDestination(functions: $functions))->setRuntimes(['node-16.0' => 'node-22'], []);

        $resource = $destination->importFunctionResource(new Func('function', 'Function', 'node-16.0'));

        $this->assertSame(Resource::STATUS_SUCCESS, $resource->getStatus());
        $this->assertSame(['node-22'], $functions->versions);
        $warnings = $this->warnings($destination);
        $this->assertCount(1, $warnings);
        $this->assertSame('function', $warnings[0]->getResourceId());
        $this->assertStringContainsString('"node-16.0"', $warnings[0]->getMessage());
        $this->assertStringContainsString('"node-22"', $warnings[0]->getMessage());
    }

    public function testFunctionOnAnOfferedVersionKeepsIt(): void
    {
        $functions = new RecordingFunctions();
        $destination = (new RecordingDestination(functions: $functions))->setRuntimes(['node-16.0' => 'node-22'], []);

        $destination->importFunctionResource(new Func('function', 'Function', 'node-22'));

        $this->assertSame(['node-22'], $functions->versions);
        $this->assertSame([], $this->warnings($destination));
    }

    public function testFunctionsAndSitesAreReplacedFromTheirOwnLists(): void
    {
        $functions = new RecordingFunctions();
        $sites = new RecordingSites();
        $destination = (new RecordingDestination(functions: $functions, sites: $sites))->setRuntimes([], ['node-16.0' => 'node-22']);

        $site = $destination->importSiteResource(new Site('site', 'Site', 'nextjs', 'node-16.0'));

        $this->assertSame(Resource::STATUS_SUCCESS, $site->getStatus());
        $this->assertSame(['node-22'], $sites->versions);
        $this->assertCount(1, $this->warnings($destination));

        // The function list replaces nothing, so the destination refuses the version as it is
        $this->expectExceptionMessage('Runtime not available.');
        $destination->importFunctionResource(new Func('function', 'Function', 'node-16.0'));
    }

    /**
     * @return list<Warning>
     */
    private function warnings(AppwriteDestination $destination): array
    {
        $warnings = [];
        foreach ($destination->getWarnings() as $warning) {
            $this->assertInstanceOf(Warning::class, $warning);
            $warnings[] = $warning;
        }

        return $warnings;
    }
}
