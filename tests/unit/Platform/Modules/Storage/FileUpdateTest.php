<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Storage;

use Appwrite\Event\Event;
use Appwrite\Platform\Modules\Storage\Http\Buckets\Files\Update;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

final class FileUpdateTest extends TestCase
{
    public function testARenameKeepsAFileKeyRewrittenSinceTheFileWasRead(): void
    {
        $authorization = new Authorization();
        // Between the request's read of the file and its write, another writer moves the file key
        $database = new class (new Memory(), new Cache(new MemoryCache())) extends Database {
            public ?\Closure $afterRead = null;

            public function getDocument(string $collection, string $id, array $queries = [], bool $forUpdate = false): Document
            {
                $document = parent::getDocument($collection, $id, $queries, $forUpdate);

                if ($collection === 'bucket_1' && $this->afterRead !== null) {
                    $write = $this->afterRead;
                    $this->afterRead = null;
                    $write();
                }

                return $document;
            }
        };
        $database->setDatabase('appwrite')->setNamespace('files')->setAuthorization($authorization);
        $database->create();

        $database->createCollection(Collection::create(id: 'buckets', attributes: [
            Attribute::boolean(key: 'enabled'),
            Attribute::boolean(key: 'fileSecurity'),
        ], permissions: [], documentSecurity: false));
        $bucket = $authorization->skip(fn () => $database->createDocument('buckets', new Document([
            '$id' => 'photos',
            '$permissions' => [Permission::update(Role::any())],
            'enabled' => true,
            'fileSecurity' => false,
        ])));
        $this->assertSame('1', (string) $bucket->getSequence());

        $database->createCollection(Collection::create(id: 'bucket_1', attributes: [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'openSSLVersion', size: 64),
            Attribute::string(key: 'metadata', size: 16384, filters: ['json']),
        ], permissions: [], documentSecurity: false));
        $authorization->skip(fn () => $database->createDocument('bucket_1', new Document([
            '$id' => 'photo',
            'name' => 'photo.png',
            'openSSLVersion' => '1',
            'metadata' => ['content_type' => 'image/png', 'encryption' => ['key' => 'server-wrapped', 'version' => '1']],
        ])));

        $moved = ['key' => 'project-wrapped', 'method' => 'aes-256-gcm', 'projectKey' => '7:1'];
        $database->afterRead = fn () => $authorization->skip(fn () => $database->updateDocument('bucket_1', 'photo', new Document([
            'metadata' => ['content_type' => 'image/png', 'encryption' => $moved],
            'openSSLVersion' => null,
        ])));

        // Skip Action::__construct: it builds an SDK Method that needs Swoole
        $action = new class () extends Update {
            public function __construct()
            {
            }
        };
        $events = $this->createStub(Event::class);
        $events->method('setParam')->willReturnSelf();
        $events->method('setContext')->willReturnSelf();

        $action->action('photos', 'photo', 'renamed.png', null, $this->createStub(Response::class), $database, $events, $authorization, new User());

        $database->purgeCachedDocument('bucket_1', 'photo');
        $file = $authorization->skip(fn () => $database->getDocument('bucket_1', 'photo'));
        $this->assertSame('renamed.png', $file->getAttribute('name'));
        $this->assertSame($moved, $file->getAttribute('metadata')['encryption'], 'The rename wrote back the file key it had read');
        $this->assertNull($file->getAttribute('openSSLVersion'));
    }
}
