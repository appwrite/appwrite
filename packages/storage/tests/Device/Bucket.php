<?php

declare(strict_types=1);

namespace Utopia\Storage\Tests\Device;

use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Client\Psr18\StreamingClientInterface;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

/**
 * One S3 bucket held in memory, answering the requests an `S3` device sends it.
 */
final class Bucket implements ClientInterface, StreamingClientInterface
{
    /**
     * @var array<string, string>
     */
    public array $objects = [];

    /**
     * @var array<string, array<int, string>>
     */
    public array $uploads = [];

    /**
     * @var list<string>
     */
    public array $requests = [];

    public bool $down = false;

    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $key = rawurldecode($request->getUri()->getPath());
        parse_str($request->getUri()->getQuery(), $query);
        $body = (string) $request->getBody();
        $this->requests[] = $request->getMethod();

        if ($this->down) {
            return $this->respond(503);
        }

        $upload = \is_string($query['uploadId'] ?? null) ? $query['uploadId'] : null;
        if ($upload !== null) {
            return $this->multipart($request->getMethod(), $key, $upload, is_numeric($query['partNumber'] ?? null) ? (int) $query['partNumber'] : 0, $body);
        }

        if (isset($query['list-type'])) {
            $prefix = \is_string($query['prefix'] ?? null) ? $query['prefix'] : '';
            $contents = '';
            foreach (array_keys($this->objects) as $object) {
                if (str_starts_with(ltrim($object, '/'), $prefix)) {
                    $contents .= '<Contents><Key>' . ltrim($object, '/') . '</Key><Size>1</Size></Contents>';
                }
            }

            return $this->respond(200, '<?xml version="1.0"?><ListBucketResult><IsTruncated>false</IsTruncated>' . $contents . '</ListBucketResult>');
        }

        if (isset($query['uploads'])) {
            $upload = bin2hex(random_bytes(8));
            $this->uploads[$upload] = [];

            return $this->respond(200, '<?xml version="1.0"?><Result><UploadId>' . $upload . '</UploadId></Result>');
        }

        if (isset($query['delete'])) {
            foreach (simplexml_load_string($body)->Object ?? [] as $object) {
                unset($this->objects['/' . $object->Key]);
            }

            return $this->respond(200, '<?xml version="1.0"?><DeleteResult></DeleteResult>');
        }

        if ($request->getMethod() === 'DELETE') {
            unset($this->objects[$key]);

            return $this->respond(204);
        }

        if ($request->getMethod() === 'PUT') {
            if ($request->getHeaderLine('if-none-match') === '*' && isset($this->objects[$key])) {
                return $this->respond(412);
            }
            $source = rawurldecode($request->getHeaderLine('x-amz-copy-source'));
            if ($source === '') {
                $this->objects[$key] = $body;

                return $this->respond(200, etag: md5($body));
            }
            // The source names the bucket first
            $this->objects[$key] = $this->objects['/' . explode('/', ltrim($source, '/'), 2)[1]];

            return $this->respond(200, '<?xml version="1.0"?><CopyObjectResult><ETag>etag</ETag></CopyObjectResult>');
        }

        if (! isset($this->objects[$key])) {
            return $this->respond(404);
        }

        $object = $this->objects[$key];

        return $this->respond(200, $request->getMethod() === 'HEAD' ? '' : $object, md5($object), \strlen($object));
    }

    public function stream(RequestInterface $request, callable $sink): ResponseInterface
    {
        $response = $this->sendRequest($request);
        $sink((string) $response->getBody());

        return $response;
    }

    private function multipart(string $method, string $key, string $upload, int $part, string $body): ResponseInterface
    {
        if (! isset($this->uploads[$upload])) {
            return $this->respond(404, '<?xml version="1.0"?><Error><Code>NoSuchUpload</Code></Error>');
        }

        if ($method === 'PUT') {
            $this->uploads[$upload][$part] = $body;

            return $this->respond(200, etag: md5($body));
        }

        if ($method === 'POST') {
            ksort($this->uploads[$upload]);
            $this->objects[$key] = implode('', $this->uploads[$upload]);
        }
        unset($this->uploads[$upload]);

        return $this->respond($method === 'POST' ? 200 : 204);
    }

    private function respond(int $status, string $body = '', string $etag = '', int $length = 0): ResponseInterface
    {
        $response = new Response($status, body: new Stream($body))
            ->withHeader('content-type', str_starts_with($body, '<?xml') ? 'application/xml' : 'text/plain')
            ->withHeader('content-length', (string) $length);

        return $etag === '' ? $response : $response->withHeader('etag', '"' . $etag . '"');
    }
}
