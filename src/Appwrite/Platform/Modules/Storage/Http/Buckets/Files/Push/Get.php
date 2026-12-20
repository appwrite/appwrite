<?php

namespace Appwrite\Platform\Modules\Storage\Http\Buckets\Files\Push;

use Ahc\Jwt\JWTException;
use Appwrite\Auth\SigningKey;
use Appwrite\Extend\Exception;
use Appwrite\Storage\Encryption;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Compression\Algorithms\GZIP;
use Utopia\Compression\Algorithms\Zstd;
use Utopia\Compression\Compression;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Device;
use Utopia\Validator\Text;

/**
 * @deprecated Consumers (push images and data exports) now mint stateless `resourceToken`
 * JWTs against standard `/view` and `/download`. Keep only until in-flight tokens expire
 * (max(APP_PUSH_IMAGE_TOKEN_DURATION, DATA_EXPORT_RETENTION) = 15 days).
 */
class Get extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'getFileForPush';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/storage/buckets/:bucketId/files/:fileId/push')
            ->desc('Get file for push notification')
            ->groups(['api', 'storage'])
            ->label('scope', 'public')
            ->label('usage.resource', 'bucket/{request.bucketId}/file/{request.fileId}')
            ->label('resourceType', RESOURCE_TYPE_BUCKETS)
            ->param('bucketId', '', new UID(), 'Storage bucket unique ID. You can create a new storage bucket using the Storage service [server integration](https://appwrite.io/docs/server/storage#createBucket).')
            ->param('fileId', '', new UID(), 'File ID.')
            ->param('jwt', '', new Text(2048, 0), 'JSON Web Token to validate', true)
            ->inject('response')
            ->inject('request')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('mode')
            ->inject('deviceForFiles')
            ->inject('authorization')
            ->inject('user')
            ->callback($this->action(...));
    }

    public function action(
        string $bucketId,
        string $fileId,
        string $jwt,
        Response $response,
        Request $request,
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        string $mode,
        Device $deviceForFiles,
        Authorization $authorization,
        User $user
    ) {
        try {
            $decoded = SigningKey::decode($jwt);
        } catch (JWTException) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        if (
            $decoded['projectId'] !== $project->getId() ||
            $decoded['bucketId'] !== $bucketId ||
            $decoded['fileId'] !== $fileId
        ) {
            throw new Exception(Exception::USER_UNAUTHORIZED);
        }

        $isInternal = $decoded['internal'] ?? false;
        $disposition = ($decoded['disposition'] ?? '') === Response::DISPOSITION_ATTACHMENT
            ? Response::DISPOSITION_ATTACHMENT
            : Response::DISPOSITION_INLINE;
        $dbForProject = $isInternal ? $dbForPlatform : $dbForProject;

        $isAPIKey = $user->isKey($authorization->getRoles());
        $isPrivilegedUser = $user->isPrivileged($authorization->getRoles());

        $bucket = $authorization->skip(fn () => $dbForProject->getDocument('buckets', $bucketId));
        if ($bucket->isEmpty() || (!$bucket->getAttribute('enabled') && !$isAPIKey && !$isPrivilegedUser)) {
            throw new Exception(Exception::STORAGE_BUCKET_NOT_FOUND);
        }

        $file = $authorization->skip(fn () => $dbForProject->getDocument('bucket_' . $bucket->getSequence(), $fileId));
        // A file stays incomplete until its final chunk is joined and scanned.
        if ($file->isEmpty() || $file->getAttribute('chunksUploaded', 0) < $file->getAttribute('chunksTotal', 1)) {
            throw new Exception(Exception::STORAGE_FILE_NOT_FOUND);
        }

        $mimes = Config::getParam('storage-mimes');

        $path = $file->getAttribute('path', '');

        if (!$deviceForFiles->exists($path)) {
            throw new Exception(Exception::STORAGE_FILE_NOT_FOUND, 'File not found in ' . $path);
        }

        $contentType = 'text/plain';

        if (\in_array($file->getAttribute('mimeType'), $mimes)) {
            $contentType = $file->getAttribute('mimeType');
        }

        if ($contentType === 'image/svg+xml') {
            $disposition = Response::DISPOSITION_ATTACHMENT;
        }

        $size = $file->getAttribute('sizeOriginal', 0);

        $rangeHeader = $request->getHeaderLine('range');
        if (!empty($rangeHeader)) {
            $start = $request->getRangeStart();
            $end = $request->getRangeEnd();
            $unit = $request->getRangeUnit();

            if ($end === null || $end - $start > APP_STORAGE_READ_BUFFER) {
                $end = $start + APP_STORAGE_READ_BUFFER - 1;
            }

            // RFC 9110: a last-byte-pos past the end of the file is clamped, not rejected.
            $end = min($end, $size - 1);

            if ($unit !== 'bytes' || $start > $end) {
                throw new Exception(Exception::STORAGE_INVALID_RANGE);
            }

            $response
                ->addHeader('Accept-Ranges', 'bytes')
                ->addHeader('Content-Range', "bytes $start-$end/$size")
                ->addHeader('Content-Length', $end - $start + 1)
                ->setStatusCode(Response::STATUS_CODE_PARTIALCONTENT);
        }

        $response
            ->setContentType($contentType)
            ->addHeader('Content-Security-Policy', "script-src 'none';")
            ->addHeader('X-Content-Type-Options', 'nosniff')
            ->setContentDisposition($disposition, (string) $file->getAttribute('name', ''))
            ->addHeader('Cache-Control', 'private, max-age=3888000') // 45 days
            ->addHeader('X-Peak', \memory_get_peak_usage());

        $encryption = new Encryption($file);
        // Segmented files are read by range and streamed, never held whole.
        if ($encryption->isSegmented()) {
            if (!empty($rangeHeader)) {
                $response->send($encryption->range($deviceForFiles, $start, $end));
                return;
            }

            if ($size > APP_STORAGE_READ_BUFFER) {
                $started = false;
                try {
                    $encryption->stream($deviceForFiles, static function (string $chunk) use ($response, &$started): void {
                        $started = true;
                        $response->chunk($chunk, false);
                    });
                    $response->chunk('', true);
                } catch (\Throwable $error) {
                    if ($started) {
                        $response->abort();
                    }
                    throw $error;
                }
                return;
            }

            // Sent from here even when empty, so a zero-byte file never falls through to the stored bytes.
            $response->send($encryption->decrypt((string) $deviceForFiles->read($path)));
            return;
        }

        $source = '';
        if (!empty($file->getAttribute('openSSLCipher'))) { // Decrypt
            $source = $encryption->decrypt((string) $deviceForFiles->read($path));
        }

        switch ($file->getAttribute('algorithm', Compression::NONE)) {
            case Compression::ZSTD:
                if (empty($source)) {
                    $source = (string) $deviceForFiles->read($path);
                }
                $compressor = new Zstd();
                $source = $compressor->decompress($source);
                break;
            case Compression::GZIP:
                if (empty($source)) {
                    $source = (string) $deviceForFiles->read($path);
                }
                $compressor = new GZIP();
                $source = $compressor->decompress($source);
                break;
        }

        if (!empty($source)) {
            if (!empty($rangeHeader)) {
                $response->send(substr($source, $start, ($end - $start + 1)));
                return;
            }
            $response->send($source);
            return;
        }

        if (!empty($rangeHeader)) {
            $response->send((string) $deviceForFiles->read($path, $start, ($end - $start + 1)));
            return;
        }

        $size = $deviceForFiles->getFileSize($path);
        if ($size > APP_STORAGE_READ_BUFFER) {
            for ($i = 0; $i < ceil($size / MAX_OUTPUT_CHUNK_SIZE); $i++) {
                $response->chunk(
                    (string) $deviceForFiles->read(
                        $path,
                        ($i * MAX_OUTPUT_CHUNK_SIZE),
                        min(MAX_OUTPUT_CHUNK_SIZE, $size - ($i * MAX_OUTPUT_CHUNK_SIZE))
                    ),
                    (($i + 1) * MAX_OUTPUT_CHUNK_SIZE) >= $size
                );
            }
        } else {
            $response->send((string) $deviceForFiles->read($path));
        }
    }
}
