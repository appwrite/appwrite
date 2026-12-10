<?php

declare(strict_types=1);

namespace Tests\Unit\Migration;

use PHPUnit\Framework\TestCase;
use Utopia\Migration\Resources\Sites\Site;
use Utopia\Migration\Tests\Adapters\RecordingSites;
use Utopia\Migration\Tests\Destinations\RecordingDestination;

/**
 * Migrations create sites through the SDK, so a site of a framework the SDK does not know cannot be
 * copied to another project or environment.
 */
final class SiteFrameworksTest extends TestCase
{
    /**
     * Frameworks in the config that no SDK release has yet. The SDK is generated from the API, so a new
     * framework belongs here until the SDK that has it is installed.
     *
     * @var list<string>
     */
    private const array AWAITING_SDK = [];

    public function testEveryFrameworkAndAdapterIsImportedAsItself(): void
    {
        $sites = new RecordingSites();
        $destination = new RecordingDestination(sites: $sites);

        $expected = [];
        $unknown = [];
        // Read from the file: other tests replace the frameworks in the global config
        foreach (require __DIR__ . '/../../../app/config/frameworks.php' as $framework => $config) {
            foreach (\array_keys($config['adapters']) as $adapter) {
                try {
                    $destination->importSiteResource(new Site('site', 'Site', $framework, 'node-22', adapter: $adapter));
                    $expected[] = ['framework' => $framework, 'adapter' => $adapter];
                } catch (\Exception $e) {
                    $this->assertSame('Invalid Framework: ' . $framework, $e->getMessage());
                    $unknown[$framework] = $framework;
                }
            }
        }

        $this->assertNotEmpty($expected);
        $this->assertSame($expected, $sites->frameworks);
        $this->assertSame(self::AWAITING_SDK, \array_values($unknown), 'AWAITING_SDK must list exactly the frameworks the installed SDK does not know. Add a new framework to it, and remove one once the SDK has it.');
    }
}
