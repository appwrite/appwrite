<?php

declare(strict_types=1);

namespace Utopia\Migration\Tests\Destinations;

use PHPUnit\Framework\TestCase;
use Utopia\Migration\Exception;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Sites\Site;
use Utopia\Migration\Tests\Adapters\RecordingSites;

/**
 * A site imported as another framework is refused when that framework lacks its adapter, and with
 * it go its variables and deployments. When the adapter does fit, the site silently changes framework.
 */
final class AppwriteSiteFrameworkTest extends TestCase
{
    public function testServerRenderedSiteKeepsItsFrameworkAndAdapter(): void
    {
        $sites = new RecordingSites();

        $resource = (new RecordingDestination(sites: $sites))->importSiteResource(new Site('site', 'Site', 'sveltekit', 'node-22', adapter: 'ssr'));

        $this->assertSame([['framework' => 'sveltekit', 'adapter' => 'ssr']], $sites->frameworks);
        $this->assertSame(Resource::STATUS_SUCCESS, $resource->getStatus());
    }

    public function testUnknownFrameworkIsRefusedRatherThanReplaced(): void
    {
        $sites = new RecordingSites();

        try {
            (new RecordingDestination(sites: $sites))->importSiteResource(new Site('site', 'Site', 'unknown', 'node-22'));
            $this->fail('A site of an unknown framework was imported.');
        } catch (\Exception $e) {
            $this->assertSame('Invalid Framework: unknown', $e->getMessage());
            $this->assertSame(Exception::CODE_VALIDATION, $e->getCode());
        }

        $this->assertSame([], $sites->frameworks);
    }
}
