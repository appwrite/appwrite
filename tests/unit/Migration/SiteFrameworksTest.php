<?php

declare(strict_types=1);

namespace Tests\Unit\Migration;

use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Migration\Resources\Sites\Site;
use Utopia\Migration\Tests\Adapters\RecordingSites;
use Utopia\Migration\Tests\Destinations\RecordingDestination;

final class SiteFrameworksTest extends TestCase
{
    /**
     * Migrations create sites through the SDK, so a framework added to the config alone cannot be
     * copied to another project or environment.
     */
    public function testEveryFrameworkAndAdapterIsImportedAsItself(): void
    {
        $sites = new RecordingSites();
        $destination = new RecordingDestination(sites: $sites);

        $expected = [];
        foreach (Config::getParam('frameworks') as $framework => $config) {
            foreach (\array_keys($config['adapters']) as $adapter) {
                $destination->importSiteResource(new Site('site', 'Site', $framework, 'node-22', adapter: $adapter));
                $expected[] = ['framework' => $framework, 'adapter' => $adapter];
            }
        }

        $this->assertNotEmpty($expected);
        $this->assertSame($expected, $sites->frameworks);
    }
}
