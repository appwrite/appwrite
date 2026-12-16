<?php

namespace Utopia\Migration\Tests\Sources;

use PDO;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Migration\Cache;
use Utopia\Migration\Resource;
use Utopia\Migration\Resources\Storage\File;
use Utopia\Migration\Source;
use Utopia\Migration\Sources\Appwrite;
use Utopia\Migration\Sources\NHost;
use Utopia\Migration\Tests\Adapters\FirebaseStorage;
use Utopia\Migration\Tests\Adapters\SupabaseStorage;
use Utopia\Migration\Tests\Network\Server;
use Utopia\Migration\Transfer;

final class FileDataTest extends TestCase
{
    private const JSON = '{"key":"value"}';

    /**
     * @return iterable<string, array{string, int}>
     */
    public static function files(): iterable
    {
        $boundary = Transfer::STORAGE_MAX_CHUNK_SIZE;
        foreach (['Appwrite', 'Firebase', 'NHost', 'Supabase'] as $provider) {
            yield "$provider small JSON" => [$provider, 0];
            yield "$provider one byte short" => [$provider, $boundary - 1 - \strlen(self::JSON)];
            yield "$provider full chunk" => [$provider, $boundary - \strlen(self::JSON)];
            yield "$provider final JSON chunk" => [$provider, $boundary];
        }
    }

    #[DataProvider('files')]
    public function testJsonFileIsExportedAsRawBytes(string $provider, int $padding): void
    {
        $expected = \str_repeat(' ', $padding).self::JSON;
        $server = new Server(['FIXTURE_PADDING' => (string) $padding]);
        try {
            $source = $this->source($provider, $server, \strlen($expected));
            $cache = new Cache();
            $source->registerCache($cache);
            $bytes = '';
            $ranges = [];
            $source->run([Resource::TYPE_BUCKET, Resource::TYPE_FILE], function (array $resources) use (&$bytes, &$ranges): void {
                foreach ($resources as $resource) {
                    if ($resource instanceof File) {
                        $bytes .= $resource->getData();
                        $ranges[] = [$resource->getStart(), $resource->getEnd(), $resource->getSize()];
                    }
                }
            });

            $this->assertSame([], $source->getErrors());
            $this->assertSame(\strlen($expected), \strlen($bytes));
            $this->assertSame(\hash('sha256', $expected), \hash('sha256', $bytes));
            $size = \strlen($expected);
            $this->assertSame($padding === Transfer::STORAGE_MAX_CHUNK_SIZE
                ? [[0, $padding - 1, $size], [$padding, $size - 1, $size]]
                : [[0, $size - 1, $size]], $ranges);
        } finally {
            $server->stop();
        }
    }

    public function testShortResponseDoesNotReachTheDestination(): void
    {
        $server = new Server(['FIXTURE_TRUNCATE' => '1']);
        try {
            $source = $this->source('Appwrite', $server, \strlen(self::JSON));
            $cache = new Cache();
            $source->registerCache($cache);
            $files = [];
            $source->run([Resource::TYPE_BUCKET, Resource::TYPE_FILE], function (array $resources) use (&$files): void {
                foreach ($resources as $resource) {
                    if ($resource instanceof File) {
                        $files[] = $resource;
                    }
                }
            });

            $this->assertSame([], $files);
            $this->assertCount(1, $source->getErrors());
            $this->assertStringContainsString('Expected 15 bytes, received 14', $source->getErrors()[0]->getMessage());
        } finally {
            $server->stop();
        }
    }

    private function source(string $provider, Server $server, int $size): Source
    {
        if ($provider === 'Appwrite') {
            return new Appwrite('project', $server->getURL().'/v1', 'key', fn () => throw new \Exception('No database'));
        }

        if ($provider === 'Firebase') {
            return new FirebaseStorage($server);
        }

        $db = new PDO('sqlite::memory:');
        $db->exec("ATTACH DATABASE ':memory:' AS storage");
        $db->exec("CREATE TABLE storage.buckets AS SELECT 'bucket' AS id, 'Bucket' AS name, 1 AS created_at, NULL AS allowed_mime_types");
        $db->exec("CREATE TABLE storage.files AS SELECT 'file' AS id, 'bucket' AS bucket_id, 'data.json' AS name, 1 AS created_at, 'application/json' AS mime_type, $size AS size");

        if ($provider === 'NHost') {
            $source = new NHost('fixture', 'test', 'local', 'db', 'user', 'fixture');
            $source->pdo = $db;
            $source->storageURL = $server->getURL();

            return $source;
        }

        $db->exec("CREATE VIEW storage.objects AS SELECT *, json_object('size', size, 'mimetype', mime_type) AS metadata FROM files");

        return new SupabaseStorage($server->getURL(), $db);
    }
}
