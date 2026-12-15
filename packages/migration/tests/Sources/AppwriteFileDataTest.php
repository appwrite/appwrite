<?php

namespace Utopia\Migration\Tests\Sources;

use Override;
use PHPUnit\Framework\TestCase;
use Utopia\Migration\Cache;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Storage\File;
use Utopia\Migration\Sources\Appwrite;
use Utopia\Migration\Tests\Network\Server;

final class AppwriteFileDataTest extends TestCase
{
    private Server $server;

    #[Override]
    protected function setUp(): void
    {
        $this->server = new Server();
    }

    #[Override]
    protected function tearDown(): void
    {
        $this->server->stop();
    }

    public function testJsonFileIsExportedAsRawBytes(): void
    {
        $source = new Appwrite(
            'project',
            $this->server->getURL().'/v1',
            'key',
            fn () => throw new \Exception('No database'),
        );
        $cache = new Cache();
        $source->registerCache($cache);

        /** @var array<string> $files */
        $files = [];
        $source->run([Resource::TYPE_BUCKET, Resource::TYPE_FILE], function (array $resources) use (&$files): void {
            foreach ($resources as $resource) {
                if ($resource instanceof File) {
                    $files[] = $resource->getData();
                }
            }
        });

        $this->assertSame([], $source->getErrors());
        $this->assertSame(['{"key":"value"}'], $files);
    }
}
