<?php

namespace Utopia\Migration\Tests\Sources;

use Override;
use PHPUnit\Framework\TestCase;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Storage\Bucket;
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
        $body = '{"key":"value"}';

        $source = new Appwrite(
            'project',
            $this->server->getURL().'/v1',
            'key',
            fn () => throw new \Exception('No database'),
        );

        /** @var array<Resource> $exported */
        $exported = [];
        $callback = new \ReflectionProperty($source, 'transferCallback');
        $callback->setValue($source, function (array $resources) use (&$exported): void {
            /** @var array<Resource> $resources */
            foreach ($resources as $resource) {
                $exported[] = clone $resource;
            }
        });

        $file = new File('file', new Bucket('bucket'), 'data.json', mimeType: 'application/json', size: \strlen($body));

        $export = new \ReflectionMethod($source, 'exportFileData');
        $export->invoke($source, $file);

        $this->assertCount(1, $exported);
        $this->assertInstanceOf(File::class, $exported[0]);
        $this->assertSame($body, $exported[0]->getData());
    }
}
