<?php

namespace Appwrite\Platform\Modules\Sites\Http\Deployments;

use Appwrite\Bus\Events\RuleCreated;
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
use Utopia\Bus\Bus;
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
            ->setHttpPath('/v1/sites/:siteId/deployments')
            ->desc('Create deployment')
            ->groups(['api', 'sites'])
            ->label('scope', 'sites.write')
            ->label('resourceType', RESOURCE_TYPE_SITES)
            ->label('event', 'sites.[siteId].deployments.[deploymentId].create')
            ->label('audits.event', 'deployment.create')
            ->label('audits.resource', 'site/{request.siteId}')
            ->label('usage.resource', 'site/{request.siteId}')
            ->label('sdk', new Method(
                namespace: 'sites',
                group: 'deployments',
                name: 'createDeployment',
                description: <<<EOT
                Create a new site code deployment. Use this endpoint to upload a new version of your site code. To activate your newly uploaded code, you'll need to update the site's deployment to use your new deployment ID.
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
            ->param('siteId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Site ID.', false, ['dbForProject'])
            ->param('installCommand', null, new Nullable(new Text(8192, 0)), 'Install Commands.', true)
            ->param('buildCommand', null, new Nullable(new Text(8192, 0)), 'Build Commands.', true)
            ->param('outputDirectory', null, new Nullable(new Text(8192, 0)), 'Output Directory.', true)
            ->param('code', [], new File(), 'Tar or gzip-compressed tar file with your code package. When used with the Appwrite CLI, pass the path to your code directory, and the CLI will automatically package your code. Use a path that is within the current directory.', skipValidation: true)
            ->param('activate', false, new Boolean(true), 'Automatically activate the deployment when it is finished building.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('dbForPlatform')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('deviceForSites')
            ->inject('deviceForLocal')
            ->inject('deployments')
            ->inject('buildTimeout')
            ->inject('plan')
            ->inject('authorization')
            ->inject('bus')
            ->inject('platform')
            ->inject('locks')
            ->callback($this->action(...));
    }

    public function action(
        string $siteId,
        ?string $installCommand,
        ?string $buildCommand,
        ?string $outputDirectory,
        mixed $code,
        mixed $activate,
        Request $request,
        Response $response,
        Database $dbForProject,
        Database $dbForPlatform,
        Document $project,
        Event $queueForEvents,
        Device $deviceForSites,
        Device $deviceForLocal,
        Deployments $deployments,
        int $buildTimeout,
        array $plan,
        Authorization $authorization,
        Bus $bus,
        array $platform,
        Locks $locks,
    ) {
        $activate = \strval($activate) === 'true' || \strval($activate) === '1';

        $site = $dbForProject->getDocument('sites', $siteId);

        if ($site->isEmpty()) {
            throw new Exception(Exception::SITE_NOT_FOUND);
        }

        if ($installCommand === null) {
            $installCommand = $site->getAttribute('installCommand', '');
        }

        if ($buildCommand === null) {
            $buildCommand = $site->getAttribute('buildCommand', '');
        }

        if ($outputDirectory === null) {
            $outputDirectory = $site->getAttribute('outputDirectory', '');
        }

        $file = $request->getFiles('code');

        // GraphQL multipart spec adds files with index keys
        if (empty($file)) {
            $file = $request->getFiles(0);
        }

        if (empty($file)) {
            throw new Exception(Exception::STORAGE_FILE_EMPTY, 'No file sent');
        }

        $siteSizeLimit = (int) System::getEnv('_APP_COMPUTE_SIZE_LIMIT', '30000000');

        if (isset($plan['deploymentSize'])) {
            $siteSizeLimit = $plan['deploymentSize'] * 1000 * 1000;
        }

        $fileExt = new FileExt([FileExt::TYPE_GZIP, FileExt::TYPE_TAR]);
        $fileSizeValidator = new FileSize($siteSizeLimit);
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

        if (!$fileSizeValidator->isValid($fileSize) && $siteSizeLimit !== 0) { // Check if file size is exceeding allowed limit
            throw new Exception(Exception::DEPLOYMENT_INVALID_FILE_SIZE);
        }

        if (!$upload->isValid($fileTmpName)) {
            throw new Exception(Exception::STORAGE_INVALID_FILE);
        }

        // Save to storage
        $fileSize ??= $deviceForLocal->getFileSize($fileTmpName);
        $path = $deviceForSites->getPath($deploymentId . '.' . \pathinfo($fileName, PATHINFO_EXTENSION));

        $lockKey = 'sites:deployment:' . $project->getId() . ':' . $siteId . ':' . $deploymentId;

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

        $commands = [];
        if (!empty($installCommand)) {
            $commands[] = $installCommand;
        }
        if (!empty($buildCommand)) {
            $commands[] = $buildCommand;
        }

        try {
            $locks->withLock($lockKey, 600, function () use ($activate, $authorization, $bus, &$chunks, $commands, $contentRange, $dbForPlatform, $dbForProject, $deploymentId, $deployments, $deviceForSites, $fileSize, &$metadata, $outputDirectory, $path, $platform, $project, &$site, $type, &$completed, $response): void {
                $deployment = $dbForProject->getDocument('deployments', $deploymentId);

                if (!$deployment->isEmpty()) {
                    if (
                        // Resume / completed short-circuit must not cross resources.
                        $deployment->getAttribute('resourceId') !== $site->getId()
                        || $deployment->getAttribute('resourceType') !== 'sites'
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
                    $deviceForSites->prepare($path, $metadata['content_type'] ?? '', $chunks, $metadata);

                    if (!empty($contentRange)) {
                        $deployment = $deployments->upload($site, $deployment->setAttributes([
                            '$id' => $deploymentId,
                            'buildCommands' => \implode(' && ', $commands),
                            'startCommand' => $site->getAttribute('startCommand', ''),
                            'buildOutput' => $outputDirectory,
                            'adapter' => $site->getAttribute('adapter', ''),
                            'fallbackFile' => $site->getAttribute('fallbackFile', ''),
                            'sourcePath' => $path,
                            'sourceSize' => $fileSize,
                            'totalSize' => $fileSize,
                            'sourceChunksTotal' => $chunks,
                            'sourceChunksUploaded' => 0,
                            'activate' => $activate,
                            'sourceMetadata' => $metadata,
                            'type' => $type,
                        ]));

                        $sitesDomain = $platform['sitesDomain'];
                        $domain = Id::unique() . "." . $sitesDomain;

                        // TODO: (@Meldiron) Remove after 1.7.x migration
                        $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
                        $ruleId = $isMd5 ? md5($domain) : Id::unique();

                        $rule = $authorization->skip(
                            fn () => $dbForPlatform->createDocument('rules', new Document([
                                '$id' => $ruleId,
                                'projectId' => $project->getId(),
                                'projectInternalId' => $project->getSequence(),
                                'domain' => $domain,
                                'type' => 'deployment',
                                'trigger' => 'deployment',
                                'deploymentId' => $deployment->isEmpty() ? '' : $deployment->getId(),
                                'deploymentInternalId' => $deployment->isEmpty() ? '' : $deployment->getSequence(),
                                'deploymentResourceType' => 'site',
                                'deploymentResourceId' => $site->getId(),
                                'deploymentResourceInternalId' => $site->getSequence(),
                                'status' => 'verified',
                                'certificateId' => '',
                                'search' => implode(' ', [$ruleId, $domain]),
                                'owner' => 'Appwrite',
                                'region' => $project->getAttribute('region')
                            ]))
                        );
                        $bus->dispatch(new RuleCreated($rule->getArrayCopy()));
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
            $locks->withLock($lockKey, 600, function () use ($buildTimeout, $activate, $authorization, $bus, $commands, $contentRange, $chunk, &$chunks, $dbForPlatform, $dbForProject, $deploymentId, $deployments, $deviceForLocal, $deviceForSites, $fileSize, $fileTmpName, &$metadata, $mergeUploadMetadata, $outputDirectory, $path, $platform, $project, $queueForEvents, $response, &$site, $type): void {
                $deployment = $dbForProject->getDocument('deployments', $deploymentId);
                $uploaded = 0;

                if (!$deployment->isEmpty()) {
                    if (
                        $deployment->getAttribute('resourceId') !== $site->getId()
                        || $deployment->getAttribute('resourceType') !== 'sites'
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
                $chunksUploaded = $deviceForSites->upload(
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
                    $deviceForSites->finalize($path, $chunks, $metadata);

                    // A chunk can carry more or fewer bytes than its range announces.
                    if (!empty($contentRange) && $deviceForSites->getFileSize($path) !== $fileSize) {
                        $deviceForSites->delete($path);

                        // Marked failed and fully uploaded so a retry returns it instead of writing to the removed source.
                        $deployments->upload($site, $deployment->setAttributes([
                            'status' => 'failed',
                            'buildLogs' => 'Uploaded size does not match the size announced by Content-Range.',
                            'sourceChunksUploaded' => $chunks,
                        ]));

                        throw new Exception(Exception::STORAGE_INVALID_CONTENT_RANGE);
                    }

                    $fileSize = $deviceForSites->getFileSize($path);
                    $isNewDeployment = $deployment->isEmpty();
                    $deployment = $deployments->createFromUpload($site, $deployment->setAttributes([
                        '$id' => $deploymentId,
                        'buildCommands' => \implode(' && ', $commands),
                        'startCommand' => $site->getAttribute('startCommand', ''),
                        'buildOutput' => $outputDirectory,
                        'adapter' => $site->getAttribute('adapter', ''),
                        'fallbackFile' => $site->getAttribute('fallbackFile', ''),
                        'sourcePath' => $path,
                        'sourceSize' => $fileSize,
                        'totalSize' => $fileSize,
                        'sourceChunksTotal' => $chunks,
                        'sourceChunksUploaded' => $chunksUploaded,
                        'activate' => $activate,
                        'sourceMetadata' => $metadata,
                        'type' => $type,
                    ]), $buildTimeout);

                    if ($isNewDeployment) {
                        $sitesDomain = $platform['sitesDomain'];
                        $domain = Id::unique() . "." . $sitesDomain;

                        // TODO: (@Meldiron) Remove after 1.7.x migration
                        $isMd5 = System::getEnv('_APP_RULES_FORMAT') === 'md5';
                        $ruleId = $isMd5 ? md5($domain) : Id::unique();

                        $rule = $authorization->skip(
                            fn () => $dbForPlatform->createDocument('rules', new Document([
                                '$id' => $ruleId,
                                'projectId' => $project->getId(),
                                'projectInternalId' => $project->getSequence(),
                                'domain' => $domain,
                                'type' => 'deployment',
                                'trigger' => 'deployment',
                                'deploymentId' => $deployment->getId(),
                                'deploymentInternalId' => $deployment->getSequence(),
                                'deploymentResourceType' => 'site',
                                'deploymentResourceId' => $site->getId(),
                                'deploymentResourceInternalId' => $site->getSequence(),
                                'status' => 'verified',
                                'certificateId' => '',
                                'search' => implode(' ', [$ruleId, $domain]),
                                'owner' => 'Appwrite',
                                'region' => $project->getAttribute('region')
                            ]))
                        );
                        $bus->dispatch(new RuleCreated($rule->getArrayCopy()));
                    }
                } else {
                    $deployment = $dbForProject->updateDocument('deployments', $deploymentId, new Document([
                        'sourceChunksUploaded' => $chunksUploaded,
                        'sourceMetadata' => $metadata,
                    ]));
                }

                $metadata = null;

                if ($chunksUploaded === $chunks) {
                    $queueForEvents
                        ->setParam('siteId', $site->getId())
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
