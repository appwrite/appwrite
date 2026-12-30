<?php

namespace Appwrite\Platform\Modules\Functions\Http\Deployments;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Locking\Locks;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request\Validator\File;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Request;
use Utopia\Lock\Exception\Contention as LockContention;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Storage\Device;
use Utopia\Storage\Validator\FileExt;
use Utopia\Storage\Validator\FileSize;
use Utopia\Storage\Validator\Upload;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createDeployment';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/functions/:functionId/deployments')
            ->desc('Create deployment')
            ->groups(['api', 'functions'])
            ->label('scope', 'functions.write')
            ->label('event', 'functions.[functionId].deployments.[deploymentId].create')
            ->label('resourceType', RESOURCE_TYPE_FUNCTIONS)
            ->label('audits.event', 'deployment.create')
            ->label('audits.resource', 'function/{request.functionId}')
            ->label('usage.resource', 'function/{request.functionId}')
            ->label('sdk', new Method(
                namespace: 'functions',
                group: 'deployments',
                name: 'createDeployment',
                description: <<<EOT
                Create a new function code deployment. Use this endpoint to upload a new version of your code function. To execute your newly uploaded code, you'll need to update the function's deployment to use your new deployment UID.

                This endpoint accepts a tar or tar.gz file containing your code. Make sure to include any dependencies your code has within the archive. You can learn more about code packaging in the [Appwrite Cloud Functions tutorial](https://appwrite.io/docs/functions).

                Use the "command" param to set the entrypoint used to execute your code.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_ACCEPTED,
                        model: Response::MODEL_DEPLOYMENT,
                    )
                ],
                requestType: ContentType::MULTIPART,
                type: MethodType::UPLOAD,
                packaging: true,
            ))
            ->param('functionId', '', fn (Database $dbForProject) => new Nullable(new UID($dbForProject->getMaxUidLength())), 'Function ID.', false, ['dbForProject'])
            ->param('entrypoint', null, new Nullable(new Text(1028)), 'Entrypoint File.', true)
            ->param('commands', null, new Nullable(new Text(8192, 0)), 'Build Commands.', true)
            ->param('code', [], new File(), 'Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory.', skipValidation: true)
            ->param('activate', false, new Boolean(true), 'Automatically activate the deployment when it is finished building.')
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->inject('project')
            ->inject('deviceForFunctions')
            ->inject('deviceForLocal')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('plan')
            ->inject('authorization')
            ->inject('locks')
            ->callback($this->action(...));
    }

    public function action(
        string $functionId,
        ?string $entrypoint,
        ?string $commands,
        mixed $code,
        mixed $activate,
        Request $request,
        Response $response,
        Database $dbForProject,
        Event $queueForEvents,
        Document $project,
        Device $deviceForFunctions,
        Device $deviceForLocal,
        Deployments $deployments,
        int $buildTimeout,
        array $plan,
        Authorization $authorization,
        Locks $locks
    ) {
        $activate = \strval($activate) === 'true' || \strval($activate) === '1';

        $function = $dbForProject->getDocument('functions', $functionId);

        if ($function->isEmpty()) {
            throw new Exception(Exception::FUNCTION_NOT_FOUND);
        }

        if ($entrypoint === null) {
            $entrypoint = $function->getAttribute('entrypoint', '');
        }

        if ($commands === null) {
            $commands = $function->getAttribute('commands', '');
        }

        if (empty($entrypoint)) {
            throw new Exception(Exception::FUNCTION_ENTRYPOINT_MISSING);
        }

        $file = $request->getFiles('code');

        // GraphQL multipart spec adds files with index keys
        if (empty($file)) {
            $file = $request->getFiles(0);
        }

        if (empty($file)) {
            throw new Exception(Exception::STORAGE_FILE_EMPTY, 'No file sent');
        }

        $functionSizeLimit = (int) System::getEnv('_APP_COMPUTE_SIZE_LIMIT', '30000000');

        if (isset($plan['deploymentSize'])) {
            $functionSizeLimit = $plan['deploymentSize'] * 1000 * 1000;
        }

        $fileExt = new FileExt([FileExt::TYPE_GZIP, FileExt::TYPE_TAR]);
        $fileSizeValidator = new FileSize($functionSizeLimit);
        $upload = new Upload();

        // Make sure we handle a single file and multiple files the same way
        $fileName = (\is_array($file['name']) && isset($file['name'][0])) ? $file['name'][0] : $file['name'];
        $fileTmpName = (\is_array($file['tmp_name']) && isset($file['tmp_name'][0])) ? $file['tmp_name'][0] : $file['tmp_name'];
        $fileSize = (\is_array($file['size']) && isset($file['size'][0])) ? $file['size'][0] : $file['size'];

        if (!$fileExt->isValid($file['name'])) { // Check if file type is allowed
            throw new Exception(Exception::STORAGE_FILE_TYPE_UNSUPPORTED);
        }

        $contentRange = $request->getHeaderLine('content-range');
        $deploymentId = Id::unique();
        $chunk = 1;
        $chunks = 1;

        if (!empty($contentRange)) {
            $start = $request->getContentRangeStart();
            $end = $request->getContentRangeEnd();
            $fileSize = $request->getContentRangeSize();
            $deploymentId = $request->getHeaderLine('x-appwrite-id', $deploymentId);
            // TODO make `end >= $fileSize` in next breaking version
            if (is_null($start) || is_null($end) || is_null($fileSize) || $end > $fileSize) {
                throw new Exception(Exception::STORAGE_INVALID_CONTENT_RANGE);
            }

            $idValidator = new UID();
            if (!$idValidator->isValid($deploymentId)) {
                throw new Exception(Exception::STORAGE_INVALID_APPWRITE_ID);
            }

            $chunks = (int) ceil($fileSize / APP_LIMIT_UPLOAD_CHUNK_SIZE);
            $chunk = (int) ($start / APP_LIMIT_UPLOAD_CHUNK_SIZE) + 1;
        }

        if (!$fileSizeValidator->isValid($fileSize) && $functionSizeLimit !== 0) { // Check if file size is exceeding allowed limit
            throw new Exception(Exception::DEPLOYMENT_INVALID_FILE_SIZE);
        }

        if (!$upload->isValid($fileTmpName)) {
            throw new Exception(Exception::STORAGE_INVALID_FILE);
        }

        // Save to storage
        $fileSize ??= $deviceForLocal->getFileSize($fileTmpName);
        $path = $deviceForFunctions->getPath($deploymentId . '.' . \pathinfo($fileName, PATHINFO_EXTENSION));

        $lockKey = 'functions:deployment:' . $project->getId() . ':' . $functionId . ':' . $deploymentId;

        $metadata = ['content_type' => $deviceForLocal->getFileMimeType($fileTmpName)];
        $completed = false;

        $mergeUploadMetadata = function (array $stored, array $current): array {
            $merged = \array_merge($stored, $current);

            if (isset($stored['parts']) || isset($current['parts'])) {
                $parts = $stored['parts'] ?? [];
                foreach (($current['parts'] ?? []) as $part => $value) {
                    $parts[(int) $part] = $value;
                }
                \ksort($parts);

                $merged['parts'] = $parts;
                $merged['chunks'] = \count($parts);
            }

            return $merged;
        };

        $type = $request->getHeaderLine('x-sdk-language') === 'cli' ? 'cli' : 'manual';

        try {
            $locks->withLock($lockKey, 600, function () use ($activate, &$chunks, $commands, $contentRange, $dbForProject, $deploymentId, $deployments, $deviceForFunctions, $entrypoint, $fileSize, &$function, &$metadata, $path, $type, &$completed, $response): void {
                $deployment = $dbForProject->getDocument('deployments', $deploymentId);

                if (!$deployment->isEmpty()) {
                    if (
                        $deployment->getAttribute('resourceId') !== $function->getId()
                        || $deployment->getAttribute('resourceType') !== 'functions'
                    ) {
                        throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
                    }

                    // The chunk count and size were fixed by the first chunk.
                    if ((int) $deployment->getAttribute('sourceSize', 0) !== $fileSize) {
                        throw new Exception(Exception::STORAGE_INVALID_CONTENT_RANGE);
                    }

                    $chunks = $deployment->getAttribute('sourceChunksTotal', 1);
                    $uploaded = $deployment->getAttribute('sourceChunksUploaded', 0);
                    $metadata = $deployment->getAttribute('sourceMetadata', []);

                    if ($uploaded === $chunks) {
                        $response
                            ->setStatusCode(Response::STATUS_CODE_ACCEPTED)
                            ->dynamic($deployment, Response::MODEL_DEPLOYMENT);

                        $completed = true;
                        return;
                    }
                }

                if ($deployment->isEmpty()) {
                    $deviceForFunctions->prepare($path, $metadata['content_type'] ?? '', $chunks, $metadata);

                    if (!empty($contentRange)) {
                        $deployment = $deployments->upload($function, $deployment->setAttributes([
                            '$id' => $deploymentId,
                            'entrypoint' => $entrypoint,
                            'buildCommands' => $commands,
                            'startCommand' => $function->getAttribute('startCommand', ''),
                            'sourcePath' => $path,
                            'sourceSize' => $fileSize,
                            'totalSize' => $fileSize,
                            'sourceChunksTotal' => $chunks,
                            'sourceChunksUploaded' => 0,
                            'activate' => $activate,
                            'sourceMetadata' => $metadata,
                            'type' => $type,
                        ]));
                    }
                }
            }, timeout: 120.0);
        } catch (LockContention) {
            $response->addHeader('Retry-After', '5');
            throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED, 'Deployment upload is busy. Try again.');
        }

        if ($completed) {
            $queueForEvents->reset();
            return;
        }

        try {
            $locks->withLock($lockKey, 600, function () use ($buildTimeout, $activate, $chunk, &$chunks, $commands, $contentRange, $dbForProject, $deploymentId, $deviceForFunctions, $fileSize, $deviceForLocal, $entrypoint, $fileTmpName, &$function, $path, &$metadata, $mergeUploadMetadata, $deployments, $queueForEvents, $response, $type): void {
                $deployment = $dbForProject->getDocument('deployments', $deploymentId);
                $uploaded = 0;

                if (!$deployment->isEmpty()) {
                    if (
                        $deployment->getAttribute('resourceId') !== $function->getId()
                        || $deployment->getAttribute('resourceType') !== 'functions'
                    ) {
                        throw new Exception(Exception::DEPLOYMENT_NOT_FOUND);
                    }

                    $chunks = $deployment->getAttribute('sourceChunksTotal', 1);
                    $uploaded = $deployment->getAttribute('sourceChunksUploaded', 0);
                    $metadata = $mergeUploadMetadata($deployment->getAttribute('sourceMetadata', []), $metadata);

                    if ($uploaded === $chunks) {
                        $queueForEvents->reset();

                        $response
                            ->setStatusCode(Response::STATUS_CODE_ACCEPTED)
                            ->dynamic($deployment, Response::MODEL_DEPLOYMENT);
                        return;
                    }
                }

                // Keep chunk writes and assembly under the same lock so another
                // request cannot count or assemble a partially written chunk.
                $chunksUploaded = $deviceForFunctions->upload(
                    $deviceForLocal->read($fileTmpName),
                    $path,
                    $metadata['content_type'] ?? '',
                    $chunk,
                    $chunks,
                    $metadata
                );

                if (empty($chunksUploaded)) {
                    throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed moving file');
                }

                $chunksUploaded = max($uploaded, $chunksUploaded, (int) ($metadata['chunks'] ?? 0));

                if ($chunksUploaded === $chunks && $uploaded < $chunks) {
                    $deviceForFunctions->finalize($path, $chunks, $metadata);

                    // A chunk can carry more or fewer bytes than its range announces.
                    if (!empty($contentRange) && $deviceForFunctions->getFileSize($path) !== $fileSize) {
                        $deviceForFunctions->delete($path);

                        // Marked failed and fully uploaded so a retry returns it instead of writing to the removed source.
                        $deployments->upload($function, $deployment->setAttributes([
                            'status' => 'failed',
                            'buildLogs' => 'Uploaded size does not match the size announced by Content-Range.',
                            'sourceChunksUploaded' => $chunks,
                        ]));

                        throw new Exception(Exception::STORAGE_INVALID_CONTENT_RANGE);
                    }

                    $fileSize = $deviceForFunctions->getFileSize($path);

                    $deployment = $deployments->createFromUpload($function, $deployment->setAttributes([
                        '$id' => $deploymentId,
                        'entrypoint' => $entrypoint,
                        'buildCommands' => $commands,
                        'startCommand' => $function->getAttribute('startCommand', ''),
                        'sourcePath' => $path,
                        'sourceSize' => $fileSize,
                        'totalSize' => $fileSize,
                        'sourceChunksTotal' => $chunks,
                        'sourceChunksUploaded' => $chunksUploaded,
                        'activate' => $activate,
                        'sourceMetadata' => $metadata,
                        'type' => $type,
                    ]), $buildTimeout);
                } else {
                    $deployment = $deployments->upload($function, $deployment->setAttributes([
                        'sourceChunksUploaded' => $chunksUploaded,
                        'sourceMetadata' => $metadata,
                    ]));
                }

                $metadata = null;

                if ($chunksUploaded === $chunks) {
                    $queueForEvents
                        ->setParam('functionId', $function->getId())
                        ->setParam('deploymentId', $deployment->getId());
                } else {
                    $queueForEvents->reset();
                }

                $response
                    ->setStatusCode(Response::STATUS_CODE_ACCEPTED)
                    ->dynamic($deployment, Response::MODEL_DEPLOYMENT);
            }, timeout: 120.0);
        } catch (LockContention) {
            $response->addHeader('Retry-After', '5');
            throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED, 'Deployment upload is busy. Try again.');
        }
    }

}
