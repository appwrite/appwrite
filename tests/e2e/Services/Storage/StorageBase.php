<?php

namespace Tests\E2E\Services\Storage;

use Appwrite\Extend\Exception;
use CURLFile;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Datetime as DatetimeValidator;

trait StorageBase
{
    /**
     * @var array Cached bucket and file data for tests
     */
    private static array $cachedBucketFile = [];

    /**
     * @var array Cached zstd compression bucket data for tests
     */
    private static array $cachedZstdBucket = [];

    /**
     * Valid signatures for a chunk-uploaded file: the content MD5 on local
     * devices, or the composite multipart ETag (md5 of part MD5s suffixed
     * with the part count) on S3 devices.
     */
    protected function getChunkedFileSignatures(string $path, int $chunkSize = 5 * 1024 * 1024): array
    {
        $signatures = [\md5_file($path)];

        $handle = \fopen($path, 'rb');
        if ($handle === false) {
            return $signatures;
        }
        $binary = '';
        $parts = 0;
        while (!\feof($handle)) {
            $chunk = \fread($handle, $chunkSize);
            if ($chunk === '' || $chunk === false) {
                break;
            }
            $binary .= \md5($chunk, true);
            $parts++;
        }
        \fclose($handle);

        if ($parts > 1) {
            $signatures[] = \md5($binary) . '-' . $parts;
        }

        return $signatures;
    }

    /**
     * Helper method to set up bucket and file data for tests.
     * Uses static caching to avoid recreating resources.
     */
    protected function setupBucketFile(): array
    {
        $cacheKey = $this->getProject()['$id'];

        if (!empty(self::$cachedBucketFile[$cacheKey])) {
            return self::$cachedBucketFile[$cacheKey];
        }

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000, //2MB
            'allowedFileExtensions' => ['jpg', 'png', 'jfif', 'webp'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        // Create large file bucket
        $bucket2 = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket 2',
            'fileSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);

        // Chunked Upload for large file
        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 5 * 1024 * 1024;
        $handle = @fopen($source, "rb");
        $fileId = 'unique()';
        $mimeType = mime_content_type($source);
        $counter = 0;
        $size = filesize($source);
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id']
        ];
        $id = '';
        $largeFile = null;
        while (!feof($handle)) {
            $curlFile = new \CURLFile('data://' . $mimeType . ';base64,' . base64_encode(@fread($handle, $chunkSize)), $mimeType, 'large-file.mp4');
            $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . min(((($counter * $chunkSize) + $chunkSize) - 1), $size - 1) . '/' . $size;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }
            $largeFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket2['body']['$id'] . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => $curlFile,
                'permissions' => [
                    Permission::read(Role::any())
                ],
            ]);
            $counter++;
            $id = $largeFile['body']['$id'];
        }
        @fclose($handle);

        // Upload webp file
        $webpFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/image.webp'), 'image/webp', 'image.webp'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        self::$cachedBucketFile[$cacheKey] = [
            'bucketId' => $bucketId,
            'fileId' => $file['body']['$id'],
            'largeFileId' => $largeFile['body']['$id'] ?? '',
            'largeBucketId' => $bucket2['body']['$id'],
            'webpFileId' => $webpFile['body']['$id']
        ];

        return self::$cachedBucketFile[$cacheKey];
    }

    /**
     * Helper method to set up zstd compression bucket for tests.
     * Uses static caching to avoid recreating resources.
     */
    protected function setupZstdCompressionBucket(): array
    {
        $cacheKey = $this->getProject()['$id'];

        if (!empty(self::$cachedZstdBucket[$cacheKey])) {
            return self::$cachedZstdBucket[$cacheKey];
        }

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000, //2MB
            'allowedFileExtensions' => ["jpg", "png"],
            'compression' => 'zstd',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        self::$cachedZstdBucket[$cacheKey] = ['bucketId' => $bucket['body']['$id']];

        return self::$cachedZstdBucket[$cacheKey];
    }

    #[Group('fileTokens')]
    public function testCreateBucketFile(): void
    {
        /**
         * Test for SUCCESS
         */
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000, //2MB
            'allowedFileExtensions' => ['jpg', 'png', 'jfif', 'webp'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);
        $dateValidator = new DatetimeValidator();
        $this->assertEquals(true, $dateValidator->isValid($file['body']['$createdAt']));
        $this->assertEquals('logo.png', $file['body']['name']);
        $this->assertEquals('image/png', $file['body']['mimeType']);
        $this->assertEquals(47218, $file['body']['sizeOriginal']);
        $this->assertTrue(md5_file(realpath(__DIR__ . '/../../../resources/logo.png')) == $file['body']['signature']);
        /**
         * Test for Large File above 20MB
         * This should also validate the test for when Bucket encryption
         * is disabled as we are using same test
         */
        $bucket2 = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket 2',
            'fileSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket2['headers']['status-code']);
        $this->assertNotEmpty($bucket2['body']['$id']);

        /**
         * Chunked Upload
         */

        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 5 * 1024 * 1024;
        $handle = @fopen($source, "rb");
        $fileId = 'unique()';
        $mimeType = mime_content_type($source);
        $counter = 0;
        $size = filesize($source);
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id']
        ];
        $id = '';
        $largeFile = null;
        while (!feof($handle)) {
            $curlFile = new \CURLFile('data://' . $mimeType . ';base64,' . base64_encode(@fread($handle, $chunkSize)), $mimeType, 'large-file.mp4');
            $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . min(((($counter * $chunkSize) + $chunkSize) - 1), $size - 1) . '/' . $size;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }
            $largeFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket2['body']['$id'] . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => $curlFile,
                'permissions' => [
                    Permission::read(Role::any())
                ],
            ]);
            $counter++;
            $id = $largeFile['body']['$id'];
        }
        @fclose($handle);

        $this->assertEquals(201, $largeFile['headers']['status-code']);
        $this->assertNotEmpty($largeFile['body']['$id']);
        $this->assertEquals(true, $dateValidator->isValid($largeFile['body']['$createdAt']));
        $this->assertEquals('large-file.mp4', $largeFile['body']['name']);
        $this->assertEquals('video/mp4', $largeFile['body']['mimeType']);
        $this->assertEquals($totalSize, $largeFile['body']['sizeOriginal']);
        $this->assertContains($largeFile['body']['signature'], $this->getChunkedFileSignatures(realpath(__DIR__ . '/../../../resources/disk-a/large-file.mp4'))); // describes the original bytes, not the encrypted ones
        $this->assertTrue($largeFile['body']['encryption']);

        // Encrypted above 20 MB: the full file and a range across the first chunk boundary come back as uploaded.
        $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucket2['body']['$id'] . '/files/' . $largeFile['body']['$id'] . '/download', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $download['headers']['status-code']);
        $this->assertSame(\md5_file($source), \md5($download['body']));

        $boundary = $chunkSize - 10;
        $range = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucket2['body']['$id'] . '/files/' . $largeFile['body']['$id'] . '/download', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . $boundary . '-' . ($boundary + 19),
        ], $this->getHeaders()));
        $this->assertSame(206, $range['headers']['status-code']);
        $this->assertSame(\substr(\file_get_contents($source), $boundary, 20), $range['body']);

        /**
         * Failure
         * Test for Chunk above 10MB
         */
        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 12 * 1024 * 1024;
        $handle = @fopen($source, "rb");
        $fileId = 'unique()';
        $mimeType = mime_content_type($source);
        $counter = 0;
        $size = filesize($source);
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id']
        ];
        $id = '';
        $curlFile = new \CURLFile('data://' . $mimeType . ';base64,' . base64_encode(@fread($handle, $chunkSize)), $mimeType, 'large-file.mp4');
        $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . min(((($counter * $chunkSize) + $chunkSize) - 1), $size - 1) . '/' . $size;
        $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket2['body']['$id'] . '/files', $this->getHeaders(), [
            'fileId' => $fileId,
            'file' => $curlFile,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        @fclose($handle);

        $this->assertEquals(413, $res['headers']['status-code']);


        /**
         * Test for FAILURE unknown Bucket
         */

        $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/empty/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(404, $res['headers']['status-code']);

        /**
         * Test for FAILURE file above bucket's file size limit
         */

        $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-b/kitten-1.png'), 'image/png', 'kitten-1.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $res['headers']['status-code']);
        $this->assertEquals('File size not allowed', $res['body']['message']);

        /**
         * Test for FAILURE unsupported bucket file extension
         */

        $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/kitten-3.gif'), 'image/gif', 'kitten-3.gif'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $res['headers']['status-code']);
        $this->assertEquals('File extension not allowed', $res['body']['message']);

        /**
         * Test for FAILURE create bucket with too high limit (bigger then _APP_STORAGE_LIMIT)
         */
        $failedBucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket 2',
            'fileSecurity' => true,
            'maximumFileSize' => 6000000001,
            'allowedFileExtensions' => ["jpg", "png"],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $failedBucket['headers']['status-code']);

        /**
         * Test for FAILURE set x-appwrite-id to unique()
         */
        $source = realpath(__DIR__ . '/../../../resources/logo.png');
        $totalSize = \filesize($source);
        $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . $size . '/' . $size,
            'x-appwrite-id' => 'unique()',
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile($source, 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(400, $res['headers']['status-code']);
        $this->assertEquals(Exception::STORAGE_INVALID_APPWRITE_ID, $res['body']['type']);

        /**
         * Test for SUCCESS - Upload and view webp image
         */
        $webpFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/image.webp'), 'image/webp', 'image.webp'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $webpFile['headers']['status-code']);
        $this->assertNotEmpty($webpFile['body']['$id']);
        $this->assertEquals('image.webp', $webpFile['body']['name']);
        $this->assertEquals('image/webp', $webpFile['body']['mimeType']);

        $webpFileId = $webpFile['body']['$id'];

        // View webp file
        $webpView = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $webpFileId . '/view', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $webpView['headers']['status-code']);
        $this->assertEquals('image/webp', $webpView['headers']['content-type']);
        $this->assertNotEmpty($webpView['body']);
    }

    public function testFileViewContentType(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'View Content Types',
            'compression' => 'gzip',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $cases = [
            // SVG is executable in a browser, so it is served as a download
            // (attachment) and never rendered as a top-level document.
            ['source' => 'logo.svg', 'mimeType' => 'image/svg+xml', 'contentType' => 'image/svg+xml', 'disposition' => 'attachment'],
            ['source' => 'logo.png', 'mimeType' => 'image/png', 'contentType' => 'image/png', 'disposition' => 'inline'],
            ['source' => 'document.pdf', 'mimeType' => 'application/pdf', 'contentType' => 'application/pdf', 'disposition' => 'inline'],
            // HTML is not in the storage-mimes allowlist on purpose: rendering
            // user uploads as HTML on the API origin would allow stored XSS.
            ['source' => 'page.html', 'mimeType' => 'text/html', 'contentType' => 'text/plain', 'disposition' => 'inline'],
            // A TrueType font sniffs as a bare SFNT, so its type comes from the extension.
            ['source' => '../../public/fonts/Poppins-Bold.ttf', 'mimeType' => 'font/ttf', 'contentType' => 'text/plain', 'disposition' => 'inline'],
        ];

        foreach ($cases as $case) {
            $source = realpath(__DIR__ . '/../../../resources/' . $case['source']);
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'fileId' => Id::unique(),
                'file' => new CURLFile($source, $case['mimeType'], \basename($source)),
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);

            $this->assertEquals(201, $file['headers']['status-code'], $case['source']);
            $this->assertEquals($case['mimeType'], $file['body']['mimeType'], $case['source']);

            $view = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/view', array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $view['headers']['status-code'], $case['source']);
            $this->assertEquals($case['contentType'], $view['headers']['content-type'], $case['source']);
            $this->assertEquals("script-src 'none';", $view['headers']['content-security-policy'], $case['source']);
            $this->assertEquals('nosniff', $view['headers']['x-content-type-options'], $case['source']);
            $this->assertStringStartsWith($case['disposition'] . ';', $view['headers']['content-disposition'], $case['source']);
            $this->assertEquals(\file_get_contents($source), $view['body'], $case['source']);
        }
    }

    public function testCreateBucketFileWithFolder(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Folders',
            'fileSecurity' => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        // without trailing slash -- normalized on storage
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'folder' => 'photos/2026',
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertEquals('photos/2026/', $file['body']['folder']);
        $this->assertEquals('photos/2026/logo.png', $file['body']['key']);
        $this->assertEquals('logo.png', $file['body']['name']);

        // default -- bucket root
        $rootFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertEquals(201, $rootFile['headers']['status-code']);
        $this->assertEquals('', $rootFile['body']['folder']);
        $this->assertEquals('logo.png', $rootFile['body']['key']);

        // duplicate keys allowed -- same parent + name, different fileId
        $duplicate = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'folder' => 'photos/2026',
        ]);
        $this->assertEquals(201, $duplicate['headers']['status-code']);
        $this->assertEquals('photos/2026/logo.png', $duplicate['body']['key']);
        $this->assertNotEquals($file['body']['$id'], $duplicate['body']['$id']);

        // invalid values
        foreach (['/photos', 'photos//2026', 'photos/../2026', "photos/\x01"] as $invalid) {
            $res = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
                'folder' => $invalid,
            ]);
            $this->assertEquals(400, $res['headers']['status-code']);
        }

        // chunked upload -- parent is stored when the document is created
        // with the first chunk (pattern from testCreateBucketFile)
        $source = __DIR__ . '/../../../resources/disk-a/large-file.mp4';
        $size = \filesize($source);
        $chunkSize = 5 * 1024 * 1024;
        $handle = @\fopen($source, 'rb');
        $mimeType = \mime_content_type($source);
        $counter = 0;
        $id = '';
        $chunked = null;
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        while (!\feof($handle)) {
            $curlFile = new CURLFile('data://' . $mimeType . ';base64,' . \base64_encode(@\fread($handle, $chunkSize)), $mimeType, 'large-file.mp4');
            $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . \min(((($counter * $chunkSize) + $chunkSize) - 1), $size - 1) . '/' . $size;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }
            $chunked = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge($headers, $this->getHeaders()), [
                'fileId' => 'unique()',
                'file' => $curlFile,
                'folder' => 'videos/2026',
            ]);
            $this->assertNotEmpty($chunked['body']['$id']);
            $id = $chunked['body']['$id'];
            $counter++;
        }
        \fclose($handle);
        $this->assertEquals(201, $chunked['headers']['status-code']);
        $this->assertEquals('videos/2026/', $chunked['body']['folder']);
        $this->assertEquals('videos/2026/large-file.mp4', $chunked['body']['key']);

        $response = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testCreateBucketFileZstdCompression(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000, //2MB
            'allowedFileExtensions' => ["jpg", "png"],
            'compression' => 'zstd',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);
        $this->assertEquals('zstd', $bucket['body']['compression']);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($file['body']['$createdAt']));
        $this->assertEquals('logo.png', $file['body']['name']);
        $this->assertEquals('image/png', $file['body']['mimeType']);
        $this->assertEquals(47218, $file['body']['sizeOriginal']);
        $this->assertTrue(md5_file(realpath(__DIR__ . '/../../../resources/logo.png')) == $file['body']['signature']);
    }

    public function testBucketFileCompressionAndEncryptionAreNeverNull(): void
    {
        // Neither compression nor encryption is configured, so the response
        // values come from whatever the File model falls back to.
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertSame('none', $file['body']['compression']);
        $this->assertTrue($file['body']['encryption']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertSame('none', $file['body']['compression']);
        $this->assertTrue($file['body']['encryption']);

        // A chunked upload creates the file document on the first chunk, before
        // the algorithm is known, and returns it. Every chunk response is a File.
        $source = __DIR__ . '/../../../resources/disk-a/large-file.mp4';
        $size = \filesize($source);

        // Compression is skipped above the buffer. Encryption is not, and is reported once the last chunk is in.
        $this->assertGreaterThan(APP_STORAGE_READ_BUFFER, $size);
        $chunkSize = 5 * 1024 * 1024;
        $handle = @\fopen($source, 'rb');
        $mimeType = \mime_content_type($source);
        $counter = 0;
        $id = '';
        $chunked = null;
        $headers = [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        while (!\feof($handle)) {
            $curlFile = new CURLFile('data://' . $mimeType . ';base64,' . \base64_encode(@\fread($handle, $chunkSize)), $mimeType, 'large-file.mp4');
            $headers['content-range'] = 'bytes ' . ($counter * $chunkSize) . '-' . \min(((($counter * $chunkSize) + $chunkSize) - 1), $size - 1) . '/' . $size;
            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }
            $chunked = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge($headers, $this->getHeaders()), [
                'fileId' => 'unique()',
                'file' => $curlFile,
            ]);
            $this->assertNotEmpty($chunked['body']['$id']);
            $this->assertSame('none', $chunked['body']['compression']);
            $id = $chunked['body']['$id'];
            $counter++;
        }
        \fclose($handle);
        $this->assertEquals(201, $chunked['headers']['status-code']);
        $this->assertTrue($chunked['body']['encryption']);

        $response = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
    }

    public function testCreateBucketFileNoCollidingId(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket',
            'maximumFileSize' => 2000000, //2MB
            'allowedFileExtensions' => ["jpg", "png"],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $this->assertNotEmpty($bucket['body']['$id']);

        $bucketId = $bucket['body']['$id'];

        $fileId = Id::unique();

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => $fileId,
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertEquals($fileId, $file['body']['$id']);

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => $fileId,
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/file.png'), 'image/png', 'file.png'),
        ]);

        $this->assertEquals(409, $file['headers']['status-code']);
    }

    public function testListBucketFiles(): void
    {
        $data = $this->setupBucketFile();

        /**
         * Test for SUCCESS
         */
        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(200, $files['headers']['status-code']);
        $this->assertGreaterThan(0, $files['body']['total']);
        $this->assertGreaterThan(0, count($files['body']['files']));

        /**
         * Test for SUCCESS with total=false
         */
        $filesWithIncludeTotalFalse = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'total' => false
        ]);

        $this->assertEquals(200, $filesWithIncludeTotalFalse['headers']['status-code']);
        $this->assertIsArray($filesWithIncludeTotalFalse['body']);
        $this->assertIsArray($filesWithIncludeTotalFalse['body']['files']);
        $this->assertIsInt($filesWithIncludeTotalFalse['body']['total']);
        $this->assertEquals(0, $filesWithIncludeTotalFalse['body']['total']);
        $this->assertGreaterThan(0, count($filesWithIncludeTotalFalse['body']['files']));

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
            ],
        ]);
        $this->assertEquals(200, $files['headers']['status-code']);
        $this->assertSame(1, count($files['body']['files']));

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::offset(1)->toString(),
            ],
        ]);
        $this->assertEquals(200, $files['headers']['status-code']);
        $this->assertSame(1, count($files['body']['files']));

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('mimeType', ['image/png'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $files['headers']['status-code']);
        $this->assertSame(1, count($files['body']['files']));

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('mimeType', ['image/jpeg'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $files['headers']['status-code']);
        $this->assertSame(0, count($files['body']['files']));

        /**
         * Test for FAILURE unknown Bucket
         */

        $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/empty/files', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $files['headers']['status-code']);
    }

    public function testGetBucketFile(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];
        /**
         * Test for SUCCESS
         */
        $file1 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $file1['headers']['status-code']);
        $this->assertNotEmpty($file1['body']['$id']);
        $this->assertEquals(true, (new DatetimeValidator())->isValid($file1['body']['$createdAt']));
        $this->assertEquals('logo.png', $file1['body']['name']);
        $this->assertEquals('image/png', $file1['body']['mimeType']);
        $this->assertEquals(47218, $file1['body']['sizeOriginal']);
        $this->assertIsArray($file1['body']['$permissions']);
        $this->assertCount(3, $file1['body']['$permissions']);

        $file2 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $file2['headers']['status-code']);
        $this->assertEquals('image/png', $file2['headers']['content-type']);
        $this->assertNotEmpty($file2['body']);

        // upload JXL file for preview
        $fileJfif = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/preview-test.jfif'), 'image/jxl', 'preview-test.jfif'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $fileJfif['headers']['status-code']);
        $this->assertNotEmpty($fileJfif['body']['$id']);

        // TEST preview JXL
        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileJfif['body']['$id'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertEquals('image/jpeg', $preview['headers']['content-type']);
        $this->assertNotEmpty($preview['body']);

        //new image preview features
        $file3 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 100,
            'borderRadius' => '50',
            'opacity' => '0.5',
            'output' => 'png',
            'rotation' => '45',
        ]);

        $this->assertEquals(200, $file3['headers']['status-code']);
        $this->assertEquals('image/png', $file3['headers']['content-type']);
        $this->assertNotEmpty($file3['body']);

        $image = \getimagesizefromstring($file3['body']);
        $original = \getimagesize(__DIR__ . '/../../../resources/logo-after.png');

        $this->assertSame($image[0], $original[0]);
        $this->assertSame($image[1], $original[1]);
        $this->assertSame('image/png', $image['mime']);

        $file4 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 200,
            'height' => 80,
            'borderWidth' => '5',
            'borderColor' => 'ff0000',
            'output' => 'jpg',
        ]);

        $this->assertEquals(200, $file4['headers']['status-code']);
        $this->assertEquals('image/jpeg', $file4['headers']['content-type']);
        $this->assertNotEmpty($file4['body']);

        $image = \getimagesizefromstring($file4['body']);
        $original = \getimagesize(__DIR__ . '/../../../resources/logo-after.jpg');

        $this->assertSame($image[0], $original[0]);
        $this->assertSame($image[1], $original[1]);
        $this->assertSame('image/jpeg', $image['mime']);

        $file5 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $file5['headers']['status-code']);
        $this->assertSame('attachment; filename="logo.png"; filename*=UTF-8\'\'logo.png', $file5['headers']['content-disposition']);
        $this->assertEquals('image/png', $file5['headers']['content-type']);
        $this->assertNotEmpty($file5['body']);

        // Test ranged download
        $file51 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=0-99',
        ], $this->getHeaders()));

        $path = __DIR__ . '/../../../resources/logo.png';
        $originalChunk = \file_get_contents($path, false, null, 0, 100);

        $this->assertEquals(206, $file51['headers']['status-code']);
        $this->assertSame('attachment; filename="logo.png"; filename*=UTF-8\'\'logo.png', $file51['headers']['content-disposition']);
        $this->assertEquals('image/png', $file51['headers']['content-type']);
        $this->assertNotEmpty($file51['body']);
        $this->assertEquals($originalChunk, $file51['body']);

        // Test ranged download - with invalid range
        $file52 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=0-',
        ], $this->getHeaders()));

        $this->assertEquals(206, $file52['headers']['status-code']);

        // Test ranged download - with invalid range
        $file53 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=988',
        ], $this->getHeaders()));

        $this->assertEquals(416, $file53['headers']['status-code']);

        // Test ranged download - with invalid range
        $file54 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=-988',
        ], $this->getHeaders()));

        $this->assertEquals(416, $file54['headers']['status-code']);

        // Test ranged download - inclusive bounds, so start === end is one byte
        $size = \filesize($path);

        $file55 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=0-0',
        ], $this->getHeaders()));

        $this->assertEquals(206, $file55['headers']['status-code']);
        $this->assertEquals('bytes 0-0/' . $size, $file55['headers']['content-range']);
        $this->assertEquals('1', $file55['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, 0, 1), $file55['body']);

        // Test ranged download - the final byte
        $file56 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . ($size - 1) . '-' . ($size - 1),
        ], $this->getHeaders()));

        $this->assertEquals(206, $file56['headers']['status-code']);
        $this->assertEquals('bytes ' . ($size - 1) . '-' . ($size - 1) . '/' . $size, $file56['headers']['content-range']);
        $this->assertEquals('1', $file56['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, $size - 1, 1), $file56['body']);

        // Test ranged download - an end past the last byte is clamped to it
        $file57 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . ($size - 100) . '-' . ($size + 500),
        ], $this->getHeaders()));

        $this->assertEquals(206, $file57['headers']['status-code']);
        $this->assertEquals('bytes ' . ($size - 100) . '-' . ($size - 1) . '/' . $size, $file57['headers']['content-range']);
        $this->assertEquals('100', $file57['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, $size - 100, 100), $file57['body']);

        // Test ranged download - with a start at the end of the file
        $file58 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . $size . '-' . ($size + 500),
        ], $this->getHeaders()));

        $this->assertEquals(416, $file58['headers']['status-code']);

        $file6 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/view', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $file6['headers']['status-code']);
        $this->assertEquals('image/png', $file6['headers']['content-type']);
        $this->assertNotEmpty($file6['body']);

        // Test ranged view - the same guard as download
        $file61 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/view', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=0-0',
        ], $this->getHeaders()));

        $this->assertEquals(206, $file61['headers']['status-code']);
        $this->assertEquals('bytes 0-0/' . $size, $file61['headers']['content-range']);
        $this->assertEquals('1', $file61['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, 0, 1), $file61['body']);

        // Test ranged view - the final byte, with an end past it
        $file62 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/view', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . ($size - 1) . '-' . ($size + 500),
        ], $this->getHeaders()));

        $this->assertEquals(206, $file62['headers']['status-code']);
        $this->assertEquals('bytes ' . ($size - 1) . '-' . ($size - 1) . '/' . $size, $file62['headers']['content-range']);
        $this->assertEquals('1', $file62['headers']['content-length']);
        $this->assertEquals(\file_get_contents($path, false, null, $size - 1, 1), $file62['body']);

        // Test ranged view - with a start at the end of the file
        $file63 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/view', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'Range' => 'bytes=' . $size . '-',
        ], $this->getHeaders()));

        $this->assertEquals(416, $file63['headers']['status-code']);

        // Test for negative angle values in fileGetPreview
        $file7 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $data['fileId'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 100,
            'borderRadius' => '50',
            'opacity' => '0.5',
            'output' => 'png',
            'rotation' => '-315',
        ]);

        $this->assertEquals(200, $file7['headers']['status-code']);
        $this->assertEquals('image/png', $file7['headers']['content-type']);
        $this->assertNotEmpty($file7['body']);

        $image = \getimagesizefromstring($file7['body']);
        $original = \getimagesize(__DIR__ . '/../../../resources/logo-after.png');

        $this->assertSame($image[0], $original[0]);
        $this->assertSame($image[1], $original[1]);
        $this->assertSame('image/png', $image['mime']);

        /**
         * Test large files decompress successfully
         */
        $file7 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['largeBucketId'] . '/files/' . $data['largeFileId'] . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $fileData = $file7['body'];
        $this->assertEquals(200, $file7['headers']['status-code']);
        $this->assertSame('attachment; filename="large-file.mp4"; filename*=UTF-8\'\'large-file.mp4', $file7['headers']['content-disposition']);
        $this->assertEquals('video/mp4', $file7['headers']['content-type']);
        $this->assertNotEmpty($fileData);
        $this->assertEquals(md5_file(realpath(__DIR__ . '/../../../resources/disk-a/large-file.mp4')), md5($fileData)); // validate the file is downloaded correctly

        /**
         * Test for FAILURE unknown Bucket
         */

        $file8 = $this->client->call(Client::METHOD_GET, '/storage/buckets/empty/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'limit' => 2
        ]);

        $this->assertEquals(404, $file8['headers']['status-code']);
    }

    public function testFilePreviewOversized(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/image-bomb.png'), 'image/png', 'image-bomb.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);

        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(400, $preview['headers']['status-code']);
        $this->assertEquals(Exception::STORAGE_IMAGE_RESOLUTION_EXCEEDED, $preview['body']['type']);
        $this->assertStringContainsString('60000x1', $preview['body']['message']);
    }

    /** A file that is no image is previewed as its type's logo, a file the config ships. */
    public function testFilePreviewOfANonImageIsItsLogo(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Logo Previews',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/document.pdf'), 'application/pdf', 'document.pdf'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertStringStartsWith('image/', $preview['headers']['content-type']);
        $this->assertNotEmpty($preview['body']);
    }

    public function testFilePreviewOnePixelSideWithGravity(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];

        // kitten-2.jpg is landscape, so a 1px width derives a height below one pixel.
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/kitten-2.jpg'), 'image/jpeg', 'kitten-2.jpg'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 1,
            'height' => 0,
            'gravity' => 'top-left',
            'output' => 'png',
        ]);

        $this->assertSame(200, $preview['headers']['status-code']);
        $this->assertSame('image/png', $preview['headers']['content-type']);

        $image = \getimagesizefromstring($preview['body']);
        $this->assertSame(1, $image[0]);
        $this->assertSame(1, $image[1]);
    }

    public function testFileViewSvgIsNotExecutable(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'SVG View Safety',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        // A hostile SVG carrying <script>, onload, onclick, and a javascript: href.
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/script.svg'), 'image/svg+xml', 'script.svg'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertEquals('image/svg+xml', $file['body']['mimeType']);

        $view = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/view', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        /**
         * Test for SUCCESS - the browser is never allowed to execute the SVG:
         * it is served as a download, not rendered as a top-level document.
         */
        $this->assertEquals(200, $view['headers']['status-code']);
        $this->assertStringStartsWith('attachment;', $view['headers']['content-disposition']);
        $this->assertEquals("script-src 'none';", $view['headers']['content-security-policy']);
        $this->assertEquals('nosniff', $view['headers']['x-content-type-options']);
    }

    public function testFileViewContentDispositionFilename(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'View Filename',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $name = 'café;"name.svg';
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/script.svg'), 'image/svg+xml', 'quoted.svg'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);

        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => $name,
        ]);
        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertSame($name, $file['body']['name']);

        $view = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/view', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $view['headers']['status-code']);
        $disposition = (string) $view['headers']['content-disposition'];
        $this->assertStringStartsWith('attachment;', $disposition);
        $this->assertStringContainsString('filename="caf_name.svg"', $disposition);
        $this->assertStringContainsString("filename*=UTF-8''" . \rawurlencode($name), $disposition);
    }

    public function testFileDownloadContentDisposition(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Download Filename',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/page.html'), 'text/html', 'page.html'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
            ],
        ]);
        $this->assertSame(201, $file['headers']['status-code']);
        $fileId = $file['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $name = 'café "report"\\;.html';
        $renamed = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'name' => $name,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame($name, $renamed['body']['name']);

        $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/download', array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $download['headers']['status-code']);
        $this->assertSame('attachment; filename="caf_ report.html"; filename*=UTF-8\'\'' . \rawurlencode($name), $download['headers']['content-disposition']);
        $this->assertSame('nosniff', $download['headers']['x-content-type-options']);
        $this->assertSame("sandbox; script-src 'none';", $download['headers']['content-security-policy']);

        /**
         * Test for FAILURE
         */
        foreach (["page\n.html", "page\r\n.html", "page\0.html"] as $invalid) {
            $rejected = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $fileId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ], [
                'name' => $invalid,
            ]);
            $this->assertSame(400, $rejected['headers']['status-code'], \json_encode($invalid));
        }

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertSame(200, $file['headers']['status-code']);
        $this->assertSame($name, $file['body']['name']);
    }

    public function testFilePreviewCache(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::custom('testcache'),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);

        $fileId = $file['body']['$id'];

        //get image preview
        $file3 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 100,
            'borderRadius' => '50',
            'opacity' => '0.5',
            'output' => 'png',
            'rotation' => '45',
        ]);

        $this->assertEquals(200, $file3['headers']['status-code']);
        $this->assertEquals('image/png', $file3['headers']['content-type']);
        $this->assertNotEmpty($file3['body']);

        $imageBefore = $this->getImagePixels($file3['body']);

        $file = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $data['bucketId'] . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $file['headers']['status-code']);
        $this->assertEmpty($file['body']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertEquals(404, $file['headers']['status-code']);

        //upload again using the same ID
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::custom('testcache'),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-b/kitten-2.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);

        // Straight after the upload, before the deletes worker has purged the deleted file's
        // entries: the preview must already be the new file's, rendered fresh and cached again.
        $preview = fn (): array => $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 100,
            'borderRadius' => '50',
            'opacity' => '0.5',
            'output' => 'png',
            'rotation' => '45',
        ]);

        $fresh = $preview();
        $this->assertEquals(200, $fresh['headers']['status-code']);
        $this->assertEquals('image/png', $fresh['headers']['content-type']);
        $this->assertEquals('miss', $fresh['headers']['x-appwrite-cache']);
        $imageAfter = $this->getImagePixels($fresh['body']);
        $this->assertNotSame($imageBefore, $imageAfter, 'The preview is still the deleted file\'s.');

        // The deletes worker still purges every entry for this file ID when it runs, the new
        // one included, so the new preview is cached again by the request after that.
        $this->assertEventually(function () use ($preview, $imageAfter) {
            $cached = $preview();
            $this->assertEquals(200, $cached['headers']['status-code']);
            $this->assertSame($imageAfter, $this->getImagePixels($cached['body']), 'The preview is still the deleted file\'s.');
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache'], 'The recreated file\'s preview was not cached.');
        }, 10_000, 500);
    }

    public function testFilePreviewCacheControlOnCacheHit(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);

        $fileId = $file['body']['$id'];
        $params = [
            'width' => 123,
            'height' => 45,
            'output' => 'png',
            'quality' => 80,
        ];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $preview = $this->client->call(
            Client::METHOD_GET,
            '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview',
            $headers,
            $params
        );

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertEquals('image/png', $preview['headers']['content-type']);
        $this->assertEquals('private, max-age=2592000', $preview['headers']['cache-control']);
        $this->assertEquals('miss', $preview['headers']['x-appwrite-cache']);
        $this->assertNotEmpty($preview['body']);

        $cachedPreview = [];
        $cachedPreviewAgain = [];
        $this->assertEventually(function () use (&$cachedPreview, &$cachedPreviewAgain, $bucketId, $fileId, $headers, $params) {
            $cachedPreview = $this->client->call(
                Client::METHOD_GET,
                '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview',
                $headers,
                $params
            );

            $cachedPreviewAgain = $this->client->call(
                Client::METHOD_GET,
                '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview',
                $headers,
                $params
            );

            $this->assertSame('hit', $cachedPreview['headers']['x-appwrite-cache']);
            $this->assertSame('hit', $cachedPreviewAgain['headers']['x-appwrite-cache']);
            $this->assertSame($cachedPreview['body'], $cachedPreviewAgain['body']);
        });

        $this->assertEquals(200, $cachedPreview['headers']['status-code']);
        $this->assertEquals('image/png', $cachedPreview['headers']['content-type']);
        $this->assertStringStartsWith('private, max-age=', $cachedPreview['headers']['cache-control']);
        $this->assertNotEmpty($cachedPreview['body']);

        $this->assertEquals(200, $cachedPreviewAgain['headers']['status-code']);
        $this->assertEquals('image/png', $cachedPreviewAgain['headers']['content-type']);
        $this->assertStringStartsWith('private, max-age=', $cachedPreviewAgain['headers']['cache-control']);
        $this->assertEquals('hit', $cachedPreviewAgain['headers']['x-appwrite-cache']);
        $this->assertEquals($cachedPreview['body'], $cachedPreviewAgain['body']);
    }

    public function testFilePreviewZstdCompression(): void
    {
        $data = $this->setupZstdCompressionBucket();
        $bucketId = $data['bucketId'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);

        $fileId = $file['body']['$id'];

        //get image preview
        $file3 = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 100,
            'borderRadius' => '50',
            'opacity' => '0.5',
            'output' => 'png',
            'rotation' => '45',
        ]);

        $this->assertEquals(200, $file3['headers']['status-code']);
        $this->assertEquals('image/png', $file3['headers']['content-type']);
        $this->assertNotEmpty($file3['body']);
    }

    public function testUpdateBucketFile(): void
    {
        $data = $this->setupBucketFile();

        /**
         * Test for SUCCESS
         */
        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $data['bucketId'] . '/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'logo_updated.png',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(200, $file['headers']['status-code']);
        $this->assertNotEmpty($file['body']['$id']);
        $dateValidator = new DatetimeValidator();
        $this->assertEquals(true, $dateValidator->isValid($file['body']['$createdAt']));
        $this->assertEquals('logo_updated.png', $file['body']['name']);
        $this->assertEquals('image/png', $file['body']['mimeType']);
        $this->assertEquals(47218, $file['body']['sizeOriginal']);
        //$this->assertEquals(54944, $file['body']['sizeActual']);
        //$this->assertEquals('gzip', $file['body']['algorithm']);
        //$this->assertEquals('1', $file['body']['fileOpenSSLVersion']);
        //$this->assertEquals('aes-128-gcm', $file['body']['fileOpenSSLCipher']);
        //$this->assertNotEmpty($file['body']['fileOpenSSLTag']);
        //$this->assertNotEmpty($file['body']['fileOpenSSLIV']);
        $this->assertIsArray($file['body']['$permissions']);
        $this->assertCount(3, $file['body']['$permissions']);

        /**
         * Test for FAILURE unknown Bucket
         */

        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/empty/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(404, $file['headers']['status-code']);
    }

    public function testFilePreviewAvifPublic(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];
        $fileId = $data['fileId'];
        $projectId = $this->getProject()['$id'];

        // Matches the customer's URL pattern: no headers, project + output in query string only
        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', [
            'content-type' => 'application/json',
        ], [
            'project' => $projectId,
            'width' => 1080,
            'quality' => 40,
            'output' => 'avif',
        ]);

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertEquals('image/avif', $preview['headers']['content-type']);
        $this->assertNotEmpty($preview['body']);
    }

    public function testFilePreviewAutoOutput(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $file['headers']['status-code']);

        $path = '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'] . '/preview';
        $params = [
            'width' => 120,
            'height' => 60,
            'output' => 'auto',
        ];
        $headers = fn (string $accept) => array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'accept' => $accept,
        ], $this->getHeaders());

        /**
         * Test for SUCCESS
         */
        $avif = $this->client->call(Client::METHOD_GET, $path, $headers('image/avif,image/webp,image/apng,image/*,*/*;q=0.8'), $params);
        $this->assertEquals(200, $avif['headers']['status-code']);
        $this->assertEquals('image/avif', $avif['headers']['content-type']);
        $this->assertEquals('Accept', $avif['headers']['vary']);
        $this->assertNotEmpty($avif['body']);

        $webp = $this->client->call(Client::METHOD_GET, $path, $headers('image/webp,*/*'), $params);
        $this->assertEquals(200, $webp['headers']['status-code']);
        $this->assertEquals('image/webp', $webp['headers']['content-type']);
        $this->assertEquals('Accept', $webp['headers']['vary']);

        // AVIF refused with q=0 and only wildcards otherwise: keep the original format
        $original = $this->client->call(Client::METHOD_GET, $path, $headers('image/avif;q=0,image/*,*/*'), $params);
        $this->assertEquals(200, $original['headers']['status-code']);
        $this->assertEquals('image/png', $original['headers']['content-type']);
        $this->assertEquals('Accept', $original['headers']['vary']);

        // Cached entries are keyed by the negotiated format, never served across Accept headers
        $this->assertEventually(function () use ($path, $headers, $params) {
            $cached = $this->client->call(Client::METHOD_GET, $path, $headers('image/avif,image/webp'), $params);
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/avif', $cached['headers']['content-type']);
            $this->assertEquals('Accept', $cached['headers']['vary']);

            $cached = $this->client->call(Client::METHOD_GET, $path, $headers('image/webp'), $params);
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/webp', $cached['headers']['content-type']);

            // An explicit output served from the cache does not vary by Accept
            $cached = $this->client->call(Client::METHOD_GET, $path, $headers('image/avif'), array_merge($params, ['output' => 'webp']));
            $this->assertSame('hit', $cached['headers']['x-appwrite-cache']);
            $this->assertEquals('image/webp', $cached['headers']['content-type']);
            $this->assertArrayNotHasKey('vary', $cached['headers']);
        });

        /**
         * Test for FAILURE
         */
        $invalid = $this->client->call(Client::METHOD_GET, $path, $headers('image/avif'), [
            'output' => 'automatic',
        ]);
        $this->assertEquals(400, $invalid['headers']['status-code']);
    }

    public function testFilePreview(): void
    {
        $data = $this->setupBucketFile();
        $bucketId = $data['bucketId'];
        $fileId = $data['fileId'];

        // Preview PNG as webp
        $preview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 300,
            'height' => 300,
            'output' => 'webp',
        ]);

        $this->assertEquals(200, $preview['headers']['status-code']);
        $this->assertEquals('image/webp', $preview['headers']['content-type']);
        $this->assertNotEmpty($preview['body']);

        // Preview PNG as avif
        $avifPreview = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 1080,
            'quality' => 40,
            'output' => 'avif',
        ]);

        $this->assertEquals(200, $avifPreview['headers']['status-code']);
        $this->assertEquals('image/avif', $avifPreview['headers']['content-type']);
        $this->assertNotEmpty($avifPreview['body']);

        // Preview JPEG as avif
        $jpegFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/disk-a/kitten-1.jpg'), 'image/jpeg', 'kitten-1.jpg'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $jpegFile['headers']['status-code']);

        $avifFromJpeg = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $jpegFile['body']['$id'] . '/preview', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'width' => 1080,
            'quality' => 40,
            'output' => 'avif',
        ]);

        $this->assertEquals(200, $avifFromJpeg['headers']['status-code']);
        $this->assertEquals('image/avif', $avifFromJpeg['headers']['content-type']);
        $this->assertNotEmpty($avifFromJpeg['body']);
    }

    public function testDeletePartiallyUploadedFile(): void
    {
        // Create a bucket for this test
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Partial Upload',
            'fileSecurity' => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        // Simulate a partial (cancelled) chunked upload by sending only the first chunk
        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 5 * 1024 * 1024; // 5MB chunks
        $mimeType = mime_content_type($source);

        $handle = fopen($source, "rb");
        $this->assertNotFalse($handle, "Could not open test resource: $source");
        $chunkData = fread($handle, $chunkSize);
        fclose($handle);

        $curlFile = new \CURLFile(
            'data://' . $mimeType . ';base64,' . base64_encode($chunkData),
            $mimeType,
            'large-file.mp4'
        );

        // Send only the first chunk (bytes 0 to chunkSize-1 of totalSize)
        $end = min($chunkSize - 1, $totalSize - 1);
        $partialFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
            'content-range' => 'bytes 0-' . $end . '/' . $totalSize,
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => $curlFile,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $partialFile['headers']['status-code']);
        $fileId = $partialFile['body']['$id'];

        // Confirm the file is in a pending state (chunksTotal > chunksUploaded)
        $this->assertGreaterThan(
            $partialFile['body']['chunksUploaded'],
            $partialFile['body']['chunksTotal'],
            'File should be partially uploaded (pending)'
        );

        // Delete the partially-uploaded (pending) file — this should succeed
        $deleteResponse = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $deleteResponse['headers']['status-code']);
        $this->assertEmpty($deleteResponse['body']);

        // Confirm the file is gone
        $getResponse = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $getResponse['headers']['status-code']);

        // Clean up the test bucket
        $deleteBucketResponse = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(204, $deleteBucketResponse['headers']['status-code']);
    }

    public function testCreateBucketFileChunkedUploadWithoutReadPermission(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Chunked Upload No Read Permission',
            'fileSecurity' => true,
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        $bucketId = $bucket['body']['$id'];
        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 5 * 1024 * 1024;
        $mimeType = mime_content_type($source);
        $fileId = Id::unique();
        $uploadedFileId = null;
        $chunksTotal = (int) ceil($totalSize / $chunkSize);

        $this->assertGreaterThan($chunkSize, $totalSize, 'Test file must span at least 2 chunks');

        try {
            $handle = fopen($source, 'rb');
            $this->assertNotFalse($handle, "Could not open test resource: $source");

            $permissions = [
                Permission::delete(Role::user($this->getUser()['$id'])),
            ];
            $upload = null;

            for ($chunk = 0; $chunk < $chunksTotal; $chunk++) {
                $start = $chunk * $chunkSize;
                $chunkData = fread($handle, min($chunkSize, $totalSize - $start));
                $end = $start + strlen($chunkData) - 1;

                $headers = [
                    'content-type' => 'multipart/form-data',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'content-range' => 'bytes ' . $start . '-' . $end . '/' . $totalSize,
                ];

                if (!empty($uploadedFileId)) {
                    $headers['x-appwrite-id'] = $uploadedFileId;
                }

                $upload = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, $this->getHeaders()), [
                    'fileId' => $fileId,
                    'file' => new CURLFile('data://' . $mimeType . ';base64,' . base64_encode($chunkData), $mimeType, 'large-file.mp4'),
                    'permissions' => $permissions,
                ]);

                $this->assertEquals(201, $upload['headers']['status-code'], $upload['body']['message'] ?? '');
                $this->assertEquals($chunk + 1, $upload['body']['chunksUploaded']);

                $uploadedFileId ??= $upload['body']['$id'];
            }

            fclose($handle);

            if ($upload === null) {
                $this->fail('Expected at least one chunk upload response.');
            }

            $this->assertNotContains(Permission::read(Role::user($this->getUser()['$id'])), $upload['body']['$permissions']);
            $this->assertEquals($chunksTotal, $upload['body']['chunksTotal']);
            $this->assertEquals($chunksTotal, $upload['body']['chunksUploaded']);
        } finally {
            if (isset($handle) && \is_resource($handle)) {
                fclose($handle);
            }

            if (!empty($uploadedFileId)) {
                $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $uploadedFileId, [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ]);
            }

            $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);
        }
    }

    public function testCreateBucketFileOutOfOrder(): void
    {
        // Create a bucket for this test
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Out of Order Upload',
            'fileSecurity' => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        // Prepare a file that spans at least 3 chunks
        $source = __DIR__ . "/../../../resources/disk-a/large-file.mp4";
        $totalSize = \filesize($source);
        $chunkSize = 5 * 1024 * 1024; // 5MB chunks
        $mimeType = mime_content_type($source);
        $chunksTotal = (int) ceil($totalSize / $chunkSize);

        // Read all chunks into memory
        $handle = fopen($source, "rb");
        $this->assertNotFalse($handle, "Could not open test resource: $source");
        $chunks = [];
        for ($i = 0; $i < $chunksTotal; $i++) {
            $start = $i * $chunkSize;
            $end = min($start + $chunkSize, $totalSize);
            $length = $end - $start;
            $data = fread($handle, $length);
            $chunks[] = [
                'data' => $data,
                'start' => $start,
                'end' => $end - 1,
                'index' => $i,
            ];
        }
        fclose($handle);

        // We need at least 3 chunks for a meaningful out-of-order test
        $this->assertGreaterThanOrEqual(3, count($chunks), 'Test file must span at least 3 chunks');

        // Upload chunks in out-of-order sequence: last chunk first, then first, then middle
        $uploadOrder = [count($chunks) - 1, 0, 1]; // last, first, second (for 3+ chunks)
        $fileId = Id::unique();
        $id = '';
        $uploadedFile = null;

        foreach ($uploadOrder as $chunkIndex) {
            $chunk = $chunks[$chunkIndex];
            $curlFile = new \CURLFile(
                'data://' . $mimeType . ';base64,' . base64_encode($chunk['data']),
                $mimeType,
                'large-file.mp4'
            );

            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => 'bytes ' . $chunk['start'] . '-' . $chunk['end'] . '/' . $totalSize,
            ];

            if (!empty($id)) {
                $headers['x-appwrite-id'] = $id;
            }

            $uploadedFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => $curlFile,
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);

            $this->assertEquals(201, $uploadedFile['headers']['status-code']);
            $id = $uploadedFile['body']['$id'];
        }

        // Upload remaining chunks in any order to complete the file
        $remainingChunks = [];
        for ($i = 2; $i < count($chunks) - 1; $i++) {
            $remainingChunks[] = $i;
        }
        // Shuffle remaining chunks for extra randomness
        shuffle($remainingChunks);

        foreach ($remainingChunks as $chunkIndex) {
            $chunk = $chunks[$chunkIndex];
            $curlFile = new \CURLFile(
                'data://' . $mimeType . ';base64,' . base64_encode($chunk['data']),
                $mimeType,
                'large-file.mp4'
            );

            $headers = [
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
                'content-range' => 'bytes ' . $chunk['start'] . '-' . $chunk['end'] . '/' . $totalSize,
                'x-appwrite-id' => $id,
            ];

            $uploadedFile = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge($headers, $this->getHeaders()), [
                'fileId' => $fileId,
                'file' => $curlFile,
                'permissions' => [
                    Permission::read(Role::any()),
                ],
            ]);

            $this->assertEquals(201, $uploadedFile['headers']['status-code']);
        }

        // Verify the final upload response indicates completion
        $this->assertEquals($chunksTotal, $uploadedFile['body']['chunksTotal']);
        $this->assertEquals($chunksTotal, $uploadedFile['body']['chunksUploaded']);

        // Verify the file can be downloaded and matches the original
        $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $id . '/download', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $download['headers']['status-code']);
        $this->assertEquals($totalSize, strlen($download['body']));
        $this->assertEquals(md5_file($source), md5($download['body']));

        // Clean up
        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $id, array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
    }

    /**
     * Concurrent unauthenticated uploads run the abuse rate limiter from many
     * coroutines in one HTTP worker. A shared Redis connection there kills the
     * worker with a fatal Swoole error instead of answering the requests.
     *
     * Two assertions, both on observable behavior. Every request must be
     * answered -- a dead worker cannot answer, so it surfaces as a transport
     * error or a negative status code. And every answer must carry coherent
     * rate limit headers, which a limiter reading a corrupted connection
     * cannot produce. Those headers are only checked for internal coherence,
     * never against a configured limit. The header check holds whatever the
     * worker topology is;
     * the fan-out only decides how likely the requests are to land on one
     * worker together, so treat this as a regression guard rather than proof
     * of safety at any given concurrency.
     */
    public function testCreateBucketFileParallelUploads(): void
    {
        $total = 24;

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Parallel Upload',
            'antivirus' => false,
            'encryption' => false,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        $bucketId = $bucket['body']['$id'];
        $tmpDirectory = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'appwrite-parallel-uploads-' . $bucketId;
        mkdir($tmpDirectory);

        try {
            $source = $tmpDirectory . DIRECTORY_SEPARATOR . 'parallel-upload.bin';
            file_put_contents($source, str_repeat('parallel upload probe ', 32));

            $endpoint = parse_url($this->client->getEndpoint());
            $scheme = $endpoint['scheme'] ?? 'http';
            $host = $endpoint['host'] ?? 'appwrite';
            $port = $endpoint['port'] ?? ($scheme === 'https' ? 443 : 80);
            $basePath = rtrim($endpoint['path'] ?? '', '/');

            $responses = [];

            \Swoole\Coroutine\run(function () use ($basePath, $bucketId, $host, $port, $scheme, $source, $total, &$responses): void {
                $wg = new \Swoole\Coroutine\WaitGroup();

                for ($index = 0; $index < $total; $index++) {
                    $wg->add();
                    \Swoole\Coroutine::create(function () use ($basePath, $bucketId, $host, $index, $port, &$responses, $scheme, $source, $wg): void {
                        try {
                            $client = new \Swoole\Coroutine\Http\Client($host, (int) $port, $scheme === 'https');
                            $client->set([
                                'timeout' => 60,
                                'ssl_verify_peer' => false,
                                'ssl_verify_host' => false,
                            ]);
                            // No API key or session: the abuse limiter only runs for unprivileged callers.
                            $client->setHeaders(['x-appwrite-project' => $this->getProject()['$id']]);
                            $client->setMethod(Client::METHOD_POST);
                            $client->setData(['fileId' => Id::unique()]);
                            $client->addFile($source, 'file', 'application/octet-stream', 'parallel-upload.bin');
                            $client->execute($basePath . '/storage/buckets/' . $bucketId . '/files');

                            $responses[$index] = [
                                'error' => $client->errMsg,
                                'headers' => $client->headers ?? [],
                                'statusCode' => $client->statusCode,
                            ];

                            $client->close();
                        } finally {
                            $wg->done();
                        }
                    });
                }

                $wg->wait();
            });

            $this->assertCount($total, $responses);

            foreach ($responses as $index => $response) {
                // A dead worker shows up as a transport error or a negative status code.
                $this->assertSame('', $response['error'], 'Upload ' . $index . ' failed at the connection level');
                $this->assertContains($response['statusCode'], [201, 429], 'Upload ' . $index . ' returned ' . $response['statusCode']);

                // The limiter answered from a usable connection, so it can still count.
                // Coherence only: whatever the route's configured limit is, the
                // remaining count has to fall inside it.
                $this->assertArrayHasKey('x-ratelimit-limit', $response['headers'], 'Upload ' . $index . ' carried no rate limit headers');
                $this->assertArrayHasKey('x-ratelimit-remaining', $response['headers'], 'Upload ' . $index . ' carried no remaining count');

                $limit = (int) $response['headers']['x-ratelimit-limit'];
                $remaining = (int) $response['headers']['x-ratelimit-remaining'];

                $this->assertGreaterThan(0, $limit, 'Upload ' . $index . ' reported a nonsensical rate limit');
                $this->assertGreaterThanOrEqual(0, $remaining);
                $this->assertLessThanOrEqual($limit, $remaining);
            }

            $this->assertContains(201, array_column($responses, 'statusCode'));

            // The worker must still be serving after the burst.
            $alive = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            $this->assertEquals(200, $alive['headers']['status-code']);
        } finally {
            $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]);

            foreach (glob($tmpDirectory . DIRECTORY_SEPARATOR . '*') ?: [] as $file) {
                unlink($file);
            }

            if (is_dir($tmpDirectory)) {
                rmdir($tmpDirectory);
            }
        }
    }

    public static function parallelChunksProvider(): array
    {
        return [
            'distinct chunks' => [false],
            'duplicate chunks' => [true],
        ];
    }

    #[DataProvider('parallelChunksProvider')]
    public function testCreateBucketFileParallelChunksLargeFile(bool $duplicate): void
    {
        // Test for SUCCESS
        $totalSize = 20 * 1024 * 1024;
        $chunkSize = 5 * 1024 * 1024;
        $chunksTotal = (int) ceil($totalSize / $chunkSize);

        $this->assertGreaterThanOrEqual(4, $chunksTotal, 'Test file must span at least 4 chunks');

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Parallel Chunk Upload',
            'fileSecurity' => true,
            'maximumFileSize' => $totalSize,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        $bucketId = $bucket['body']['$id'];
        $fileId = Id::unique();
        $tmpDirectory = sys_get_temp_dir() . DIRECTORY_SEPARATOR . 'appwrite-parallel-upload-' . $fileId;
        $source = $tmpDirectory . DIRECTORY_SEPARATOR . 'large-parallel-upload.bin';

        mkdir($tmpDirectory);

        try {
            $handle = fopen($source, 'wb');
            $this->assertNotFalse($handle, 'Could not create test file');

            $remaining = $totalSize;
            while ($remaining > 0) {
                // Distinct blocks expose reordered or duplicated chunks in the hash check.
                $block = str_repeat(hash('sha256', $fileId . ':' . $remaining, binary: true), 1024);
                $bytes = substr($block, 0, min(strlen($block), $remaining));
                fwrite($handle, $bytes);
                $remaining -= strlen($bytes);
            }
            fclose($handle);

            $requests = [];

            $sourceHandle = fopen($source, 'rb');
            $this->assertNotFalse($sourceHandle, 'Could not open test file');

            for ($i = 0; $i < $chunksTotal; $i++) {
                $start = $i * $chunkSize;
                $end = min($start + $chunkSize, $totalSize) - 1;
                $length = $end - $start + 1;
                $chunkPath = $tmpDirectory . DIRECTORY_SEPARATOR . 'chunk-' . $i . '.part';

                fseek($sourceHandle, $start);
                file_put_contents($chunkPath, fread($sourceHandle, $length));

                $requests[] = [
                    'headers' => [
                        'x-appwrite-project' => $this->getProject()['$id'],
                        'x-appwrite-key' => $this->getProject()['apiKey'],
                        'content-range' => 'bytes ' . $start . '-' . $end . '/' . $totalSize,
                    ],
                    'chunkPath' => $chunkPath,
                ];
            }
            fclose($sourceHandle);

            if ($duplicate) {
                $requests = array_merge($requests, $requests);
            }

            $responses = [];
            $endpoint = parse_url($this->client->getEndpoint());
            $scheme = $endpoint['scheme'] ?? 'http';
            $host = $endpoint['host'] ?? 'appwrite';
            $port = $endpoint['port'] ?? ($scheme === 'https' ? 443 : 80);
            $basePath = rtrim($endpoint['path'] ?? '', '/');

            \Swoole\Coroutine\run(function () use ($basePath, $bucketId, $fileId, $host, $port, $requests, $scheme, &$responses): void {
                $wg = new \Swoole\Coroutine\WaitGroup();

                foreach ($requests as $index => $request) {
                    $wg->add();
                    \Swoole\Coroutine::create(function () use ($basePath, $bucketId, $fileId, $host, $index, $port, $request, &$responses, $scheme, $wg): void {
                        try {
                            for ($attempt = 0; $attempt < 3; $attempt++) {
                                $client = new \Swoole\Coroutine\Http\Client($host, (int) $port, $scheme === 'https');
                                $client->set([
                                    'timeout' => 300,
                                    'ssl_verify_peer' => false,
                                    'ssl_verify_host' => false,
                                ]);
                                $client->setHeaders($request['headers']);
                                $client->setMethod(Client::METHOD_POST);
                                $client->setData([
                                    'fileId' => $fileId,
                                    'permissions[0]' => Permission::read(Role::any()),
                                    'permissions[1]' => Permission::delete(Role::any()),
                                ]);
                                $client->addFile($request['chunkPath'], 'file', 'application/octet-stream', 'large-parallel-upload.bin');
                                $client->execute($basePath . '/storage/buckets/' . $bucketId . '/files');

                                $responses[$index] = [
                                    'body' => $client->body,
                                    'error' => $client->errMsg,
                                    'headers' => $client->headers ?? [],
                                    'statusCode' => $client->statusCode,
                                ];

                                $client->close();

                                if ($responses[$index]['statusCode'] !== 429) {
                                    break;
                                }

                                $retryAfter = (float) ($responses[$index]['headers']['retry-after'] ?? 0.1);
                                \Swoole\Coroutine::sleep(max($retryAfter, 0.1));
                            }
                        } finally {
                            $wg->done();
                        }
                    });
                }

                $wg->wait();
            });

            ksort($responses);

            $this->assertCount(count($requests), $responses);
            foreach ($responses as $response) {
                $this->assertSame('', $response['error']);
                $this->assertContains($response['statusCode'], [200, 201], (string) $response['body']);
            }

            $uploadedFile = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            $this->assertEquals(200, $uploadedFile['headers']['status-code']);
            $this->assertEquals($chunksTotal, $uploadedFile['body']['chunksTotal']);
            $this->assertEquals($chunksTotal, $uploadedFile['body']['chunksUploaded']);

            // A late retry must return the completed file without writing or finalizing again.
            $retry = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge(
                $requests[0]['headers'],
                ['content-type' => 'multipart/form-data']
            ), [
                'fileId' => $fileId,
                'file' => new CURLFile($requests[0]['chunkPath'], 'application/octet-stream', 'large-parallel-upload.bin'),
                'permissions' => [Permission::read(Role::any()), Permission::delete(Role::any())],
            ]);

            $this->assertEquals(200, $retry['headers']['status-code']);
            $this->assertEquals($fileId, $retry['body']['$id']);
            $this->assertEquals($chunksTotal, $retry['body']['chunksUploaded']);
            $this->assertEquals($uploadedFile['body']['signature'], $retry['body']['signature']);

            $download = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/download', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-key' => $this->getProject()['apiKey'],
            ]));

            $this->assertEquals(200, $download['headers']['status-code']);
            $this->assertSame($totalSize, strlen($download['body']));
            $this->assertEquals(hash_file('sha256', $source), hash('sha256', $download['body']));
        } finally {
            if (isset($bucketId)) {
                $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId . '/files/' . $fileId, array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ]));

                $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-key' => $this->getProject()['apiKey'],
                ]);
            }

            foreach (glob($tmpDirectory . DIRECTORY_SEPARATOR . '*') ?: [] as $file) {
                unlink($file);
            }

            if (is_dir($tmpDirectory)) {
                rmdir($tmpDirectory);
            }
        }
    }

    public function testCreateBucketFileExtensionCase(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Extension Case',
            'allowedFileExtensions' => ['.PNG'],
            'permissions' => [
                Permission::create(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        foreach (['logo.png', 'LOGO.PNG'] as $name) {
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', $name),
            ]);

            $this->assertEquals(201, $file['headers']['status-code'], $name);
        }

        /**
         * Test for FAILURE
         */
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.gif'),
        ]);

        $this->assertEquals(400, $file['headers']['status-code']);
    }

    public function testDeleteBucketFile(): void
    {
        // Create a fresh file just for deletion testing (not using cache since we delete it)
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Delete',
            'fileSecurity' => true,
            'maximumFileSize' => 2000000,
            'allowedFileExtensions' => ['jpg', 'png'],
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $bucketId = $bucket['body']['$id'];

        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
            'permissions' => [
                Permission::read(Role::any()),
                Permission::update(Role::any()),
                Permission::delete(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $file['headers']['status-code']);

        // First update the file (to test that delete works after update)
        $file = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $file['body']['$id'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => 'logo_updated.png',
            'permissions' => [
                Permission::read(Role::user($this->getUser()['$id'])),
                Permission::update(Role::user($this->getUser()['$id'])),
                Permission::delete(Role::user($this->getUser()['$id'])),
            ]
        ]);

        $this->assertEquals(200, $file['headers']['status-code']);

        $data = ['bucketId' => $bucketId, 'fileId' => $file['body']['$id']];
        /**
         * Test for SUCCESS
         */
        $file = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $data['bucketId'] . '/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(204, $file['headers']['status-code']);
        $this->assertEmpty($file['body']);

        $file = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $data['bucketId'] . '/files/' . $data['fileId'], array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(404, $file['headers']['status-code']);
    }

    public function testBucketTotalSize(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Size',
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);

        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        // bucket should have totalSize = 0 (no files)
        $emptyBucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $emptyBucket['headers']['status-code']);
        $this->assertArrayHasKey('totalSize', $emptyBucket['body']);
        $this->assertEquals(0, $emptyBucket['body']['totalSize']);

        // upload first file
        $file1 = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);

        $this->assertEquals(201, $file1['headers']['status-code']);

        // upload second file
        $file2 = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/image.webp'), 'image/webp', 'image.webp'),
        ]);

        $this->assertEquals(201, $file2['headers']['status-code']);

        $bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);

        $this->assertEquals(200, $bucket['headers']['status-code']);
        $this->assertArrayHasKey('totalSize', $bucket['body']);
        $this->assertIsInt($bucket['body']['totalSize']);

        /* will always be 0 in tests because the worker runs hourly! */
        $this->assertGreaterThanOrEqual(0, $bucket['body']['totalSize']);
    }

    public function testListFilesByFolder(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ], [
            'bucketId' => Id::unique(),
            'name' => 'Test Bucket Parent Filter',
            'fileSecurity' => true,
            'permissions' => [
                Permission::read(Role::any()),
                Permission::create(Role::any()),
            ],
        ]);
        $this->assertEquals(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $upload = function (string $folder) use ($bucketId): void {
            $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'multipart/form-data',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), [
                'fileId' => Id::unique(),
                'file' => new CURLFile(realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
                'folder' => $folder,
                'permissions' => [Permission::read(Role::any())],
            ]);
            $this->assertEquals(201, $file['headers']['status-code']);
        };

        $upload('');
        $upload('photos');
        $upload('photos/2026');

        $list = function (array $params) use ($bucketId): array {
            $response = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files', array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), $params);
            $this->assertEquals(200, $response['headers']['status-code']);
            return $response['body'];
        };

        // no filter -- all files
        $this->assertEquals(3, $list([])['total']);

        // exact match -- immediate children only, canonical form with trailing slash
        $exact = $list(['queries' => [Query::equal('folder', ['photos/'])->toString()]]);
        $this->assertEquals(1, $exact['total']);
        $this->assertEquals('photos/', $exact['files'][0]['folder']);

        // equality is against the stored canonical form -- no normalization on query values
        $this->assertEquals(0, $list(['queries' => [Query::equal('folder', ['photos'])->toString()]])['total']);

        // root only
        $root = $list(['queries' => [Query::equal('folder', [''])->toString()]]);
        $this->assertEquals(1, $root['total']);
        $this->assertEquals('', $root['files'][0]['folder']);

        // recursive via prefix
        $recursive = $list(['queries' => [Query::startsWith('folder', 'photos/')->toString()]]);
        $this->assertEquals(2, $recursive['total']);

        $response = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertEquals(204, $response['headers']['status-code']);
    }

}
