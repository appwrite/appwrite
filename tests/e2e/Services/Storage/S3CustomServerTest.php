<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Storage;

use Appwrite\Event\Event;
use CURLFile;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;
use Utopia\System\System;

/**
 * Drives the S3-compatible gateway with AWS Signature V4 requests. The `s3`
 * group also runs these against MinIO, where the S3 storage device enforces
 * S3's own multipart rules on what the gateway sends it.
 */
final class S3CustomServerTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    private const PART_SIZE = 5 * 1024 * 1024;

    // Past APP_STORAGE_READ_BUFFER (20MB) so downloads stream, within the 30MB default bucket limit and Cloud's 50MB Free plan limit.
    private const STREAMED_FILE_SIZE = 25 * 1024 * 1024;

    #[Group('s3')]
    public function testCreateMultipartUpload(): void
    {
        $bucketId = $this->setupBucket();
        $key = 'multipart/' . Id::unique() . '.txt';
        // One part below the 5 MiB minimum S3 sets for every part but the last.
        $body = \str_repeat('appwrite', 128);

        /**
         * Test for SUCCESS
         */
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $body);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertSame('"' . \md5(\hex2bin($etag)) . '-1"', (string) \simplexml_load_string($complete['body'])->ETag);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame($body, $object['body']);

        /**
         * Test for FAILURE
         */
        // A completed upload is gone.
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);

        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $body);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => \md5('other')]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [2 => $etag]);
        $this->assertSame(400, $complete['headers']['status-code']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($complete['body'])->Code);
    }

    #[Group('s3')]
    public function testCreateMultipartUploadWithPartSubset(): void
    {
        $bucketId = $this->setupBucket();
        $key = 'multipart/' . Id::unique() . '.txt';
        $parts = [
            1 => \str_repeat('a', self::PART_SIZE),
            2 => \str_repeat('b', 1024),
            3 => \str_repeat('c', 1024),
        ];

        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $etags = [];
        foreach ($parts as $partNumber => $part) {
            $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, $part);
        }

        // S3 completes with the parts the request names, not every part uploaded.
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etags[1], 2 => $etags[2]]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertSame('"' . \md5(\hex2bin($etags[1]) . \hex2bin($etags[2])) . '-2"', (string) \simplexml_load_string($complete['body'])->ETag);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame(self::PART_SIZE + 1024, \strlen($object['body']));
        $this->assertSame($parts[1] . $parts[2], $object['body']);
    }

    #[Group('s3')]
    public function testGetObjectContentHeaders(): void
    {
        $bucketId = $this->setupBucket();

        foreach ([
            ['source' => 'script.svg', 'mimeType' => 'image/svg+xml', 'name' => Id::unique() . '.svg'],
            ['source' => 'page.html', 'mimeType' => 'text/html', 'name' => Id::unique() . '.html'],
        ] as $case) {
            $this->uploadFile($bucketId, $case['source'], $case['mimeType'], $case['name']);
            $path = '/' . $bucketId . '/' . $case['name'];

            /**
             * Test for SUCCESS
             */
            $object = $this->call(Client::METHOD_GET, $path);
            $this->assertSame(200, $object['headers']['status-code'], $case['name']);
            $this->assertSame($case['mimeType'], $object['headers']['content-type'], $case['name']);
            $this->assertSame("script-src 'none';", $object['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $object['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $object['headers']['content-disposition'], $case['name']);
            $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/' . $case['source'])), $object['body'], $case['name']);

            $cached = $this->call(Client::METHOD_GET, $path, headers: [
                'if-none-match' => $object['headers']['etag'],
            ]);
            $this->assertSame(304, $cached['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $cached['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $cached['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $cached['headers']['content-disposition'], $case['name']);
            $this->assertSame($object['headers']['etag'], $cached['headers']['etag'], $case['name']);

            $range = $this->call(Client::METHOD_GET, $path, headers: ['range' => 'bytes=0-10']);
            $this->assertSame(206, $range['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $range['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $range['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $range['headers']['content-disposition'], $case['name']);
            $this->assertArrayHasKey('etag', $range['headers'], $case['name']);

            $head = $this->call(Client::METHOD_HEAD, $path);
            $this->assertSame(200, $head['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $head['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $head['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $head['headers']['content-disposition'], $case['name']);
            $size = (string) \strlen($object['body']);
            $this->assertSame($size, $head['headers']['content-length'], $case['name']);

            // A proxy may forward HeadObject as a GET: the response has no body, so it
            // must not declare the object's length, and completes instead of stalling.
            $headOverGet = $this->call(Client::METHOD_GET, $path, ['x-id' => 'HeadObject']);
            $this->assertSame(200, $headOverGet['headers']['status-code'], $case['name']);
            $this->assertSame('', $headOverGet['body'], $case['name']);
            $this->assertSame('0', $headOverGet['headers']['content-length'] ?? '0', $case['name']);
            $this->assertSame($size, $headOverGet['headers']['x-amz-meta-content-length'], $case['name']);
            $this->assertSame($object['headers']['etag'], $headOverGet['headers']['etag'], $case['name']);
            $this->assertStringContainsStringIgnoringCase('x-amz-meta-content-length', $headOverGet['headers']['access-control-expose-headers'] ?? '', $case['name']);

            $override = $this->call(Client::METHOD_GET, $path, [
                'response-content-type' => 'text/html',
                'response-content-disposition' => 'inline',
            ]);
            $this->assertSame(200, $override['headers']['status-code'], $case['name']);
            $this->assertSame("script-src 'none';", $override['headers']['content-security-policy'], $case['name']);
            $this->assertSame('nosniff', $override['headers']['x-content-type-options'], $case['name']);
            $this->assertStringStartsWith('attachment;', $override['headers']['content-disposition'], $case['name']);
        }

        $svgName = Id::unique() . '.svg';
        $this->uploadFile($bucketId, 'script.svg', 'image/svg+xml', $svgName);
        $copied = Id::unique() . '.svg';
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $copied, headers: [
            'x-amz-copy-source' => $bucketId . '/' . $svgName,
            'x-amz-metadata-directive' => 'REPLACE',
            'content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copiedObject = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $copied);
        $this->assertSame(200, $copiedObject['headers']['status-code']);
        $this->assertStringStartsWith('attachment;', $copiedObject['headers']['content-disposition']);

        $pngName = Id::unique() . '.png';
        $this->uploadFile($bucketId, 'logo.png', 'image/png', $pngName);
        $png = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $pngName, [
            'response-content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $png['headers']['status-code']);
        $this->assertSame('image/png', $png['headers']['content-type']);
        $this->assertSame("script-src 'none';", $png['headers']['content-security-policy']);
        $this->assertSame('nosniff', $png['headers']['x-content-type-options']);
        $this->assertStringStartsWith('inline', $png['headers']['content-disposition']);

        $pngOverride = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $pngName, [
            'response-content-type' => 'application/xhtml+xml',
            'response-content-disposition' => 'inline',
        ]);
        $this->assertSame(200, $pngOverride['headers']['status-code']);
        $this->assertSame("script-src 'none';", $pngOverride['headers']['content-security-policy']);
        $this->assertSame('nosniff', $pngOverride['headers']['x-content-type-options']);
        $this->assertStringStartsWith('attachment;', $pngOverride['headers']['content-disposition']);

        $quotedKey = Id::unique() . '.svg';
        $quotedName = 'café;"name.svg';
        $uploaded = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/script.svg'), 'image/svg+xml', $quotedKey),
        ]);
        $this->assertSame(201, $uploaded['headers']['status-code'], \json_encode($uploaded['body']));

        $renamed = $this->client->call(Client::METHOD_PUT, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['body']['$id'], \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'name' => $quotedName,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame($quotedName, $renamed['body']['name']);

        $quoted = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $uploaded['body']['$id'] . '/view', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $quoted['headers']['status-code']);
        $disposition = (string) $quoted['headers']['content-disposition'];
        $this->assertStringStartsWith('attachment;', $disposition);
        $this->assertStringContainsString('filename="caf_name.svg"', $disposition);
        $this->assertStringContainsString("filename*=UTF-8''" . \rawurlencode($quotedName), $disposition);
    }

    public function testPutObjectServerSideEncryptionNotReported(): void
    {
        $bucketId = $this->setupBucket();
        $encryption = ['x-amz-server-side-encryption' => 'AES256'];

        /**
         * Test for SUCCESS
         */
        $key = Id::unique() . '.txt';
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'appwrite', headers: $encryption);
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $put['headers']);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame('appwrite', $object['body']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $object['headers']);

        $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $head['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $head['headers']);

        $copied = Id::unique() . '.txt';
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $copied, headers: \array_merge($encryption, [
            'x-amz-copy-source' => $bucketId . '/' . $key,
            'x-amz-metadata-directive' => 'REPLACE',
        ]));
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copiedObject = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $copied);
        $this->assertSame(200, $copiedObject['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $copiedObject['headers']);

        $multipartKey = 'multipart/' . Id::unique() . '.txt';
        $uploadId = $this->createMultipartUpload($bucketId, $multipartKey, $encryption);
        $etag = $this->uploadPart($bucketId, $multipartKey, $uploadId, 1, 'appwrite');
        $complete = $this->completeMultipartUpload($bucketId, $multipartKey, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

        $multipartObject = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $multipartKey);
        $this->assertSame(200, $multipartObject['headers']['status-code']);
        $this->assertArrayNotHasKey('x-amz-server-side-encryption', $multipartObject['headers']);
    }

    public function testPutObjectControlCharacterKey(): void
    {
        $bucketId = $this->setupBucket();

        /**
         * Test for SUCCESS
         */
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . Id::unique() . '%20%22name%22.txt', body: 'appwrite');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        /**
         * Test for FAILURE
         */
        foreach (['%0A', '%0D%0A', '%00', '%7F'] as $control) {
            $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . Id::unique() . $control . '.txt', body: 'appwrite');
            $this->assertSame(400, $put['headers']['status-code'], $control);
        }
    }

    #[Group('s3')]
    public function testCreateBucketRefusesPathSegments(): void
    {
        // The bucket ID is a segment of every object's storage path, so these would write outside the project's directory.
        foreach (['..', '....', '..\\..\\builds'] as $bucketId) {
            $encoded = \rawurlencode($bucketId);

            $create = $this->call(Client::METHOD_PUT, '/' . $encoded . '%2F');
            $this->assertSame(400, $create['headers']['status-code'], $bucketId . ': ' . $create['body']);

            $put = $this->call(Client::METHOD_PUT, '/' . $encoded . '%2Fescaped.bin', body: 'appwrite');
            $this->assertSame(404, $put['headers']['status-code'], $bucketId . ': ' . $put['body']);

            $buckets = $this->call(Client::METHOD_GET, '');
            $this->assertSame(200, $buckets['headers']['status-code'], $buckets['body']);
            $this->assertStringNotContainsString('<Name>' . $bucketId . '</Name>', (string) $buckets['body']);
        }
    }

    #[Group('s3')]
    public function testCreateBucketGetsTheSamePerFileLimitAsREST(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        // The REST endpoint's default is the plan's per-file limit, or the platform's without a plan
        $rest = $this->setupBucket();
        $restBucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $rest, $headers);
        $this->assertSame(200, $restBucket['headers']['status-code']);

        $bucketId = Id::unique();
        $create = $this->call(Client::METHOD_PUT, '/' . $bucketId);
        $this->assertSame(200, $create['headers']['status-code'], (string) $create['body']);

        $s3Bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId, $headers);
        $this->assertSame(200, $s3Bucket['headers']['status-code']);
        $this->assertSame($restBucket['body']['maximumFileSize'], $s3Bucket['body']['maximumFileSize']);
    }

    #[Group('s3')]
    public function testCopyObjectRequiresSignedCopySource(): void
    {
        $bucketId = $this->setupBucket();
        $source = Id::unique() . '.png';
        $this->uploadFile($bucketId, 'logo.png', 'image/png', $source);
        $destination = '/' . $bucketId . '/' . Id::unique() . '.png';

        /**
         * Test for FAILURE
         */
        $unsigned = $this->call(Client::METHOD_PUT, $destination, unsignedHeaders: [
            'x-amz-copy-source' => $bucketId . '/' . $source,
        ]);
        $this->assertSame(403, $unsigned['headers']['status-code'], $unsigned['body']);
        $this->assertStringContainsString('<Code>AccessDenied</Code>', (string) $unsigned['body']);

        $missing = $this->call(Client::METHOD_GET, $destination);
        $this->assertSame(404, $missing['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $copy = $this->call(Client::METHOD_PUT, $destination, headers: [
            'x-amz-copy-source' => $bucketId . '/' . $source,
        ]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);

        $copied = $this->call(Client::METHOD_GET, $destination);
        $this->assertSame(200, $copied['headers']['status-code']);
        $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/logo.png')), $copied['body']);
    }

    #[Group('s3')]
    public function testUploadPartLimits(): void
    {
        $bucketId = $this->setupBucket(['maximumFileSize' => 1024]);
        $key = 'limits/' . Id::unique() . '.txt';
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $part = \str_repeat('a', 600);

        /**
         * Test for SUCCESS
         */
        $this->uploadPart($bucketId, $key, $uploadId, 1, $part);
        // Retrying a part does not count its earlier size twice.
        $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, $part);

        /**
         * Test for FAILURE
         */
        $tooLarge = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '3', 'uploadId' => $uploadId], \str_repeat('a', 1025));
        $this->assertSame(400, $tooLarge['headers']['status-code'], $tooLarge['body']);

        $replaced = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '1', 'uploadId' => $uploadId], \str_repeat('b', 600));
        $this->assertSame(400, $replaced['headers']['status-code'], $replaced['body']);

        $cumulative = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '2', 'uploadId' => $uploadId], $part);
        $this->assertSame(400, $cumulative['headers']['status-code'], $cumulative['body']);

        foreach (['0', '10001'] as $partNumber) {
            $outOfRange = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => $partNumber, 'uploadId' => $uploadId], 'a');
            $this->assertSame(400, $outOfRange['headers']['status-code'], $partNumber);
        }

        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame($part, $object['body']);
    }

    #[Group('s3')]
    public function testUploadPartInheritedLimit(): void
    {
        // A bucket set to 0 inherits the plan's per-file limit, or the server's without a plan, instead of taking writes of any size
        $bucketId = $this->setupBucket(['maximumFileSize' => 0]);
        $key = 'limits/' . Id::unique() . '.bin';
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $part = \str_repeat('a', self::PART_SIZE);
        $parts = \intdiv($this->inheritedFileSizeLimit(), self::PART_SIZE);

        try {
            /**
             * Test for SUCCESS
             */
            for ($partNumber = 1; $partNumber <= $parts; $partNumber++) {
                $this->uploadPart($bucketId, $key, $uploadId, $partNumber, $part);
            }

            /**
             * Test for FAILURE
             */
            $tooLarge = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => (string) ($parts + 1), 'uploadId' => $uploadId], $part);
            $this->assertSame(400, $tooLarge['headers']['status-code'], $tooLarge['body']);
        } finally {
            // The parts fill the server limit, so drop them instead of leaving them to expire
            $abort = $this->call(Client::METHOD_DELETE, '/' . $bucketId . '/' . $key, ['uploadId' => $uploadId]);
            $this->assertSame(204, $abort['headers']['status-code'], $abort['body']);
        }
    }

    public function testPutObjectRejectsDisallowedContent(): void
    {
        $bucketId = $this->setupBucket(['allowedFileExtensions' => ['png']]);
        $png = \file_get_contents(__DIR__ . '/../../../resources/logo.png');
        $pdf = \file_get_contents(__DIR__ . '/../../../resources/document.pdf');

        /**
         * Test for SUCCESS
         */
        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/logo.png', body: $png, headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $object['headers']['status-code'], $object['body']);

        /**
         * Test for FAILURE
         */
        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/document.png', body: $pdf, headers: ['content-type' => 'image/png']);
        $this->assertSame(400, $object['headers']['status-code'], $object['body']);

        $object = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/binary.png', body: \random_bytes(1024), headers: ['content-type' => 'image/png']);
        $this->assertSame(400, $object['headers']['status-code'], $object['body']);

        // Part 1 decides the type, even when it arrives after another part.
        $uploadId = $this->createMultipartUpload($bucketId, 'multipart.png', ['content-type' => 'image/png']);
        $this->uploadPart($bucketId, 'multipart.png', $uploadId, 2, $png);
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/multipart.png', ['partNumber' => '1', 'uploadId' => $uploadId], \str_pad($pdf, self::PART_SIZE));
        $this->assertSame(400, $part['headers']['status-code'], $part['body']);
    }

    public function testObjectKeysAreExact(): void
    {
        $bucketId = $this->setupBucket();
        $folder = Id::unique();
        $lower = '/' . $bucketId . '/' . $folder . '/report.txt';
        $upper = '/' . $bucketId . '/' . $folder . '/REPORT.txt';
        $accented = '/' . $bucketId . '/' . $folder . '/r%C3%A9port.txt';

        $put = $this->call(Client::METHOD_PUT, $lower, body: 'lower');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        // A key differing only by case or accent is another object, not the stored one
        foreach ([$upper, $accented] as $variant) {
            $get = $this->call(Client::METHOD_GET, $variant);
            $this->assertSame(404, $get['headers']['status-code'], $variant);
        }

        $put = $this->call(Client::METHOD_PUT, $upper, body: 'upper');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);

        $get = $this->call(Client::METHOD_GET, $lower);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('lower', $get['body']);

        $get = $this->call(Client::METHOD_GET, $upper);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('upper', $get['body']);

        $delete = $this->call(Client::METHOD_DELETE, $upper);
        $this->assertSame(204, $delete['headers']['status-code'], $delete['body']);

        $get = $this->call(Client::METHOD_GET, $lower);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('lower', $get['body']);

        $get = $this->call(Client::METHOD_GET, $upper);
        $this->assertSame(404, $get['headers']['status-code']);
    }

    public function testListObjectsWithDuplicateNames(): void
    {
        $bucketId = $this->setupBucket();
        $name = Id::unique() . '.png';
        $other = Id::unique() . '.png';
        $this->uploadFile($bucketId, 'logo.png', 'image/png', $name);
        $this->uploadFile($bucketId, 'logo.png', 'image/png', $name);
        $this->uploadFile($bucketId, 'logo.png', 'image/png', $other);

        foreach ([['list-type' => '2'], []] as $query) {
            $list = $this->call(Client::METHOD_GET, '/' . $bucketId, $query);
            $this->assertSame(200, $list['headers']['status-code'], $list['body']);

            $keys = [];
            foreach (\simplexml_load_string($list['body'])->Contents as $contents) {
                $keys[] = (string) $contents->Key;
            }
            \sort($keys);
            $expected = [$name, $other];
            \sort($expected);
            $this->assertSame($expected, $keys);
        }

        $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $name);
        $this->assertSame(200, $object['headers']['status-code']);
        $this->assertSame(\file_get_contents(\realpath(__DIR__ . '/../../../resources/logo.png')), $object['body']);

        $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $name);
        $this->assertSame(200, $head['headers']['status-code']);
    }

    public function testS3OverwritePathsInvalidatePreviewCache(): void
    {
        $bucketId = $this->setupBucket();

        // Create through the Storage API so the test holds the file id; the S3 gateway addresses
        // the object by name, so a later write to the same key overwrites this same file.
        $key = Id::unique() . '.png';
        $created = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', $key),
        ]);
        $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']));
        $fileId = $created['body']['$id'];

        $baseline = $this->fetchPreview($bucketId, $fileId);
        $this->assertSame(200, $baseline['headers']['status-code']);
        $this->assertNotEmpty($baseline['body']);

        // Each overwrite path keeps the file id but changes the bytes, so /preview must stop serving
        // the cached rendering. A fresh preview is re-primed as the baseline before the next path.

        // 1) Plain PutObject overwrite.
        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/logo-after.png')), headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $baseline = $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline['body']);

        // 2) CopyObject overwrite (copies a different image onto the same key).
        $sourceKey = Id::unique() . '.png';
        $source = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $sourceKey, body: (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/initials.png')), headers: ['content-type' => 'image/png']);
        $this->assertSame(200, $source['headers']['status-code'], $source['body']);
        $copy = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, headers: ['x-amz-copy-source' => '/' . $bucketId . '/' . $sourceKey]);
        $this->assertSame(200, $copy['headers']['status-code'], $copy['body']);
        $baseline = $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline);

        // 3) Multipart-complete overwrite. The part is sent as image/png so the client passes the
        // bytes through unmodified (otherwise it would mangle them and break the per-part ETag).
        $partBody = (string) \file_get_contents(\realpath(__DIR__ . '/../../../resources/file.png'));
        $uploadId = $this->createMultipartUpload($bucketId, $key, ['content-type' => 'image/png']);
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, ['partNumber' => '1', 'uploadId' => $uploadId], $partBody, ['content-type' => 'image/png']);
        $this->assertSame(200, $part['headers']['status-code'], $part['body']);
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => \md5($partBody)]);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
        $this->assertPreviewEventuallyChanges($bucketId, $fileId, $baseline);
    }

    /**
     * @return array<string, mixed>
     */
    private function fetchPreview(string $bucketId, string $fileId): array
    {
        return $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/preview', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), ['width' => 64]);
    }

    /**
     * Assert the preview stops matching $previousBody once the overwrite's cache purge runs
     * (it runs on the deletes worker, hence eventually), and return the new rendering.
     */
    private function assertPreviewEventuallyChanges(string $bucketId, string $fileId, string $previousBody): string
    {
        $current = $previousBody;
        $this->assertEventually(function () use ($bucketId, $fileId, $previousBody, &$current): void {
            $preview = $this->fetchPreview($bucketId, $fileId);
            $this->assertSame(200, $preview['headers']['status-code']);
            $this->assertNotSame($previousBody, $preview['body']);
            $current = $preview['body'];
        }, 20000, 500);

        return $current;
    }

    #[Group('antivirus')]
    #[Group('s3')]
    public function testWriteAntivirusBucket(): void
    {
        $bucketId = $this->setupBucket(['antivirus' => true]);
        $key = Id::unique() . '.txt';
        $scanned = System::getEnv('_APP_STORAGE_ANTIVIRUS', 'disabled') === 'enabled'
            && \strtolower(System::getEnv('_APP_STORAGE_DEVICE', 'local')) === 'local';

        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'appwrite');
        $uploadId = $this->createMultipartUpload($bucketId, $key);
        $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [
            1 => $this->uploadPart($bucketId, $key, $uploadId, 1, 'appwrite'),
        ]);

        if ($scanned) {
            /**
             * Test for FAILURE
             */
            $this->assertSame(400, $put['headers']['status-code'], $put['body']);
            $this->assertSame(400, $complete['headers']['status-code'], $complete['body']);

            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame(404, $object['headers']['status-code']);

            /**
             * Test for SUCCESS - files above the scan limit are not scanned by the REST upload either
             */
            $key = Id::unique() . '.bin';
            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etags = [];
            for ($partNumber = 1; $partNumber * self::PART_SIZE <= self::STREAMED_FILE_SIZE; $partNumber++) {
                $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, \str_repeat('a', self::PART_SIZE));
            }
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, $etags);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);

            $head = $this->call(Client::METHOD_HEAD, '/' . $bucketId . '/' . $key);
            $this->assertSame(200, $head['headers']['status-code']);
            return;
        }

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
    }

    #[Group('s3')]
    public function testNativeReadDuringOverwrite(): void
    {
        $bucketId = $this->setupBucket();
        $key = 'native-stream.bin';
        $body = \str_repeat('a', self::STREAMED_FILE_SIZE);
        $replacement = 'replacement';

        foreach (['view', 'download'] as $endpoint) {
            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etags = [];
            for ($offset = 0; $offset < \strlen($body); $offset += self::PART_SIZE) {
                $partNumber = \count($etags) + 1;
                $etags[$partNumber] = $this->uploadPart($bucketId, $key, $uploadId, $partNumber, \substr($body, $offset, self::PART_SIZE));
            }
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, $etags);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
            $files = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $bucketId . '/files', \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));
            $this->assertSame(200, $files['headers']['status-code']);
            $this->assertCount(1, $files['body']['files']);
            $fileId = $files['body']['files'][0]['$id'];
            $path = '/storage/buckets/' . $bucketId . '/files/' . $fileId . '/' . $endpoint;

            $hash = \hash_init('sha256');
            $bytes = 0;
            $overwrite = null;
            $download = \curl_init($this->client->getEndpoint() . $path);
            \curl_setopt_array($download, [
                CURLOPT_HTTPHEADER => [
                    'X-Appwrite-Project: ' . $this->getProject()['$id'],
                    'X-Appwrite-Key: ' . $this->getProject()['apiKey'],
                    'Accept-Encoding: identity',
                ],
                CURLOPT_TIMEOUT => 60,
                CURLOPT_WRITEFUNCTION => function ($handle, string $chunk) use ($bucketId, $key, $replacement, $hash, &$bytes, &$overwrite): int {
                    \hash_update($hash, $chunk);
                    $bytes += \strlen($chunk);
                    if ($overwrite === null) {
                        // Stop consuming the response while the writer commits. A range-per-chunk
                        // reader loses its old path here; one backend GET retains the original bytes.
                        $overwrite = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: $replacement);
                    }
                    return \strlen($chunk);
                },
            ]);
            try {
                $result = \curl_exec($download);
                $error = \curl_error($download);
                $status = \curl_getinfo($download, CURLINFO_RESPONSE_CODE);
            } finally {
                \curl_close($download);
            }
            $this->assertNotNull($overwrite);
            $this->assertSame(200, $overwrite['headers']['status-code'], $overwrite['body']);
            $this->assertNotFalse($result, $error);
            $this->assertSame(200, $status);
            $this->assertSame(\strlen($body), $bytes);
            $this->assertSame(\hash('sha256', $body), \hash_final($hash));
            $next = $this->client->call(Client::METHOD_GET, $path, \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()), decode: false);
            $this->assertSame(200, $next['headers']['status-code']);
            $this->assertSame($replacement, $next['body']);
        }
    }

    /**
     * Breaks the deletes queue for the whole stack, so it runs in the queue lane where no other test's jobs are in flight.
     */
    #[Group('queueRetry')]
    public function testOverwriteWithoutDeletesQueue(): void
    {
        $bucketId = $this->setupBucket();
        $key = 'outage/' . Id::unique() . '.txt';
        $uploads = getDevice(APP_STORAGE_UPLOADS . '/app-' . $this->getProject()['$id']);
        $stored = fn (): array => \array_map(
            fn ($file): string => $file->path,
            $uploads->listFiles($uploads->getRoot() . '/' . $bucketId . '/', 10)->files
        );

        $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'original');
        $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        $this->assertCount(1, $stored());

        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'));
        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $user = System::getEnv('_APP_REDIS_USER', '');
            $redis->auth($user !== '' ? [$user, $password] : $password);
        }
        $queue = 'utopia-queue.queue.' . System::getEnv('_APP_DELETE_QUEUE_NAME', Event::DELETE_QUEUE_NAME);
        $backup = $queue . '.outage.' . Id::unique();
        $moved = $redis->exists($queue) && $redis->rename($queue, $backup);
        // A string at the list key fails every push to the queue with WRONGTYPE.
        $redis->set($queue, 'outage');

        try {
            /**
             * Test for SUCCESS
             */
            $put = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, body: 'replacement');
            $this->assertSame(200, $put['headers']['status-code'], $put['body']);
            $this->assertCount(1, $stored(), 'PutObject left the replaced version in storage: ' . \implode(', ', $stored()));
            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame('replacement', $object['body']);

            $uploadId = $this->createMultipartUpload($bucketId, $key);
            $etag = $this->uploadPart($bucketId, $key, $uploadId, 1, 'multipart');
            $complete = $this->completeMultipartUpload($bucketId, $key, $uploadId, [1 => $etag]);
            $this->assertSame(200, $complete['headers']['status-code'], $complete['body']);
            $this->assertCount(1, $stored(), 'CompleteMultipartUpload left the replaced version in storage: ' . \implode(', ', $stored()));
            $object = $this->call(Client::METHOD_GET, '/' . $bucketId . '/' . $key);
            $this->assertSame('multipart', $object['body']);
        } finally {
            $redis->del($queue);
            if ($moved) {
                $redis->rename($backup, $queue);
            }
            $redis->close();
        }
    }

    #[Group('s3')]
    public function testDeleteObjects(): void
    {
        $bucketId = $this->setupBucket();
        $id = Id::unique();
        $plainKey = 'report-' . $id . '.txt';
        $spacedKey = ' ' . $plainKey;
        $aposKey = "user's-" . $id . '.txt';
        $namespacedKey = 'notes-' . $id . '.txt';

        $plainPath = '/' . $bucketId . '/' . $plainKey;
        $spacedPath = '/' . $bucketId . '/' . \rawurlencode($spacedKey);
        $aposPath = '/' . $bucketId . '/' . \rawurlencode($aposKey);
        $namespacedPath = '/' . $bucketId . '/' . $namespacedKey;

        foreach ([
            [$plainPath, 'plain'],
            [$spacedPath, 'spaced'],
            [$aposPath, 'apos'],
            [$namespacedPath, 'namespaced'],
        ] as [$path, $content]) {
            $put = $this->call(Client::METHOD_PUT, $path, body: $content);
            $this->assertSame(200, $put['headers']['status-code'], $put['body']);
        }

        /**
         * Test for SUCCESS
         */
        $body = '<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<Object><Key>' . $spacedKey . '</Key></Object>'
            . '<Object><Key>user&apos;s-' . $id . '.txt</Key></Object>'
            . '</Delete>';
        $delete = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], $body);
        $this->assertSame(200, $delete['headers']['status-code'], $delete['body']);

        $xml = \simplexml_load_string($delete['body']);
        $this->assertNotFalse($xml);
        $deletedKeys = [];
        foreach ($xml->Deleted as $entry) {
            $deletedKeys[] = (string) $entry->Key;
        }
        $this->assertSame([$spacedKey, $aposKey], $deletedKeys);

        $spacedAfter = $this->call(Client::METHOD_GET, $spacedPath);
        $this->assertSame(404, $spacedAfter['headers']['status-code']);

        $aposAfter = $this->call(Client::METHOD_GET, $aposPath);
        $this->assertSame(404, $aposAfter['headers']['status-code']);

        // Deleting the leading-space key must leave the unspaced sibling intact.
        $plainAfter = $this->call(Client::METHOD_GET, $plainPath);
        $this->assertSame(200, $plainAfter['headers']['status-code']);
        $this->assertSame('plain', $plainAfter['body']);

        $quietBody = '<s3:Delete xmlns:s3="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<s3:Quiet>true</s3:Quiet>'
            . '<s3:Object><s3:Key>' . $namespacedKey . '</s3:Key></s3:Object>'
            . '</s3:Delete>';
        $quietDelete = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], $quietBody);
        $this->assertSame(200, $quietDelete['headers']['status-code'], $quietDelete['body']);
        $this->assertStringNotContainsString('<Deleted>', (string) $quietDelete['body']);

        $namespacedAfter = $this->call(Client::METHOD_GET, $namespacedPath);
        $this->assertSame(404, $namespacedAfter['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $malformed = $this->call(Client::METHOD_POST, '/' . $bucketId, ['delete' => ''], '<Delete><Object><Key>' . $plainKey);
        $this->assertSame(400, $malformed['headers']['status-code'], $malformed['body']);
        $this->assertSame('InvalidRequest', (string) \simplexml_load_string($malformed['body'])->Code);

        $stillThere = $this->call(Client::METHOD_GET, $plainPath);
        $this->assertSame(200, $stillThere['headers']['status-code']);
        $this->assertSame('plain', $stillThere['body']);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    /**
     * The per-file limit a bucket set to 0 inherits: the REST default for a new bucket, which is
     * the plan's limit or the server's without a plan, capped by the server's.
     */
    private function inheritedFileSizeLimit(): int
    {
        $bucket = $this->client->call(Client::METHOD_GET, '/storage/buckets/' . $this->setupBucket(), \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));
        $this->assertSame(200, $bucket['headers']['status-code'], \json_encode($bucket['body']));

        return \min((int) $bucket['body']['maximumFileSize'], (int) System::getEnv('_APP_STORAGE_LIMIT', '0'));
    }

    private function setupBucket(array $attributes = []): string
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), \array_merge([
            'bucketId' => Id::unique(),
            'name' => 'S3 Bucket',
            'fileSecurity' => false,
            // The S3 gateway writes only to buckets that store objects as is and are not scanned.
            'encryption' => false,
            'compression' => 'none',
            'antivirus' => false,
        ], $attributes));
        $this->assertSame(201, $bucket['headers']['status-code'], \json_encode($bucket['body']));

        return $bucket['body']['$id'];
    }

    /**
     * @param array<string, string> $headers
     */
    private function createMultipartUpload(string $bucketId, string $key, array $headers = []): string
    {
        $upload = $this->call(Client::METHOD_POST, '/' . $bucketId . '/' . $key, ['uploads' => ''], headers: $headers);
        $this->assertSame(200, $upload['headers']['status-code'], $upload['body']);

        return (string) \simplexml_load_string($upload['body'])->UploadId;
    }

    private function uploadPart(string $bucketId, string $key, string $uploadId, int $partNumber, string $body): string
    {
        $part = $this->call(Client::METHOD_PUT, '/' . $bucketId . '/' . $key, [
            'partNumber' => (string) $partNumber,
            'uploadId' => $uploadId,
        ], $body);
        $this->assertSame(200, $part['headers']['status-code'], $part['body']);
        $this->assertSame('"' . \md5($body) . '"', $part['headers']['etag']);

        return \md5($body);
    }

    /**
     * @param array<int, string> $etags ETags keyed by part number
     */
    private function completeMultipartUpload(string $bucketId, string $key, string $uploadId, array $etags): array
    {
        $body = '<CompleteMultipartUpload>';
        foreach ($etags as $partNumber => $etag) {
            $body .= '<Part><PartNumber>' . $partNumber . '</PartNumber><ETag>"' . $etag . '"</ETag></Part>';
        }
        $body .= '</CompleteMultipartUpload>';

        return $this->call(Client::METHOD_POST, '/' . $bucketId . '/' . $key, ['uploadId' => $uploadId], $body);
    }

    private function uploadFile(string $bucketId, string $source, string $mimeType, string $name): void
    {
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucketId . '/files', \array_merge([
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'fileId' => Id::unique(),
            'file' => new CURLFile(\realpath(__DIR__ . '/../../../resources/' . $source), $mimeType, $name),
        ]);
        $this->assertSame(201, $file['headers']['status-code'], \json_encode($file['body']));
        $this->assertSame($mimeType, $file['body']['mimeType']);
    }

    /**
     * Send an AWS Signature V4 request to the gateway. The access key is the
     * project ID and the secret is the project's API key secret. x-amz-* headers
     * are signed; $unsignedHeaders are sent without being signed.
     *
     * @param array<string, string> $query
     * @param array<string, string> $headers
     * @param array<string, string> $unsignedHeaders
     */
    private function call(string $method, string $path, array $query = [], string $body = '', array $headers = [], array $unsignedHeaders = []): array
    {
        $endpoint = \parse_url($this->client->getEndpoint());
        $host = $endpoint['host'] . (isset($endpoint['port']) ? ':' . $endpoint['port'] : '');
        $uri = ($endpoint['path'] ?? '') . '/s3' . $path;

        \ksort($query);
        $canonicalQuery = \implode('&', \array_map(
            fn (string $name, string $value): string => \rawurlencode($name) . '=' . \rawurlencode($value),
            \array_keys($query),
            $query
        ));

        $date = \gmdate('Ymd\THis\Z');
        $day = \substr($date, 0, 8);
        $payloadHash = \hash('sha256', $body);
        $scope = $day . '/us-east-1/s3/aws4_request';
        $signed = [
            'host' => $host,
            'x-amz-content-sha256' => $payloadHash,
            'x-amz-date' => $date,
        ];
        foreach ($headers as $name => $value) {
            $name = \strtolower($name);
            if (\str_starts_with($name, 'x-amz-')) {
                $signed[$name] = $value;
            }
        }
        \ksort($signed);
        $signedHeaders = \implode(';', \array_keys($signed));
        $canonicalHeaders = \array_map(
            fn (string $name, string $value): string => $name . ':' . \trim($value),
            \array_keys($signed),
            $signed
        );
        $canonicalRequest = \implode("\n", [
            $method,
            $uri,
            $canonicalQuery,
            ...$canonicalHeaders,
            '',
            $signedHeaders,
            $payloadHash,
        ]);
        $stringToSign = "AWS4-HMAC-SHA256\n{$date}\n{$scope}\n" . \hash('sha256', $canonicalRequest);

        $signingKey = 'AWS4' . $this->getProject()['apiKey'];
        foreach ([$day, 'us-east-1', 's3', 'aws4_request'] as $segment) {
            $signingKey = \hash_hmac('sha256', $segment, $signingKey, true);
        }
        $signature = \hash_hmac('sha256', $stringToSign, $signingKey);

        return $this->client->call($method, '/s3' . $path . ($canonicalQuery === '' ? '' : '?' . $canonicalQuery), \array_merge([
            // text/plain makes the client send the body as is.
            'content-type' => 'text/plain',
            'x-amz-content-sha256' => $payloadHash,
            'x-amz-date' => $date,
            'authorization' => 'AWS4-HMAC-SHA256 Credential=' . $this->getProject()['$id'] . '/' . $scope . ', SignedHeaders=' . $signedHeaders . ', Signature=' . $signature,
        ], $headers, $unsignedHeaders), $body, decode: false);
    }
}
