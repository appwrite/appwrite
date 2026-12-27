<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos;

use Appwrite\Event\Event;
use Appwrite\Event\Message\Video as VideoMessage;
use Appwrite\Event\Message\VideoAction;
use Appwrite\Event\Publisher\Video as VideoPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\PermissionType;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createVideo';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/videos')
            ->desc('Create video')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].create')
            ->label('audits.event', 'video.create')
            ->label('audits.resource', 'video/{response.$id}')
            ->label('usage.resource', 'video/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'videos',
                name: 'create',
                description: '/docs/references/videos/create-video.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_VIDEO,
                    )
                ]
            ))
            ->param('videoId', '', new CustomId(), 'Video ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.')
            ->param('bucketId', '', new UID(), 'Storage bucket unique ID holding the source file.')
            ->param('fileId', '', new UID(), 'Source file unique ID.')
            ->param('name', '', new Text(2048), 'Video name. Defaults to the source file name. Max length: 2048 chars.', true)
            ->param('permissions', null, new Nullable(new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write])), 'An array of permission strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions).', true)
            ->param('protection', self::PROTECTION_NONE, new WhiteList(self::PROTECTIONS, true), 'How the video is protected. `drm` encrypts its renditions, which then play only with a licence from one of the project\'s video providers. Only API keys and console users can protect a video.', true, enum: new Enum(name: 'VideoProtection'))
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('user')
            ->inject('authorization')
            ->inject('timelimit')
            ->inject('queueForEvents')
            ->inject('publisherForVideos')
            ->inject('targetUser')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        string $bucketId,
        string $fileId,
        string $name,
        ?array $permissions,
        string $protection,
        Request $request,
        Response $response,
        Database $dbForProject,
        Document $project,
        User $user,
        Authorization $authorization,
        callable $timelimit,
        Event $queueForEvents,
        VideoPublisher $publisherForVideos,
        User $targetUser,
    ): void {
        $file = $this->assertFileAccess($dbForProject, $authorization, $user, $request->getScopes(), $bucketId, $fileId);

        $mimeType = $file->getAttribute('mimeType', '');
        $isSupported = \in_array($mimeType, self::SOURCE_MIME_TYPES, true);

        foreach (self::SOURCE_MIME_PREFIXES as $prefix) {
            if (\str_starts_with($mimeType, $prefix)) {
                $isSupported = true;
                break;
            }
        }

        if (!$isSupported || \in_array($mimeType, self::SOURCE_MIME_EXCLUDED, true)) {
            throw new Exception(Exception::VIDEO_NOT_VALID);
        }

        if ($name === '') {
            $name = (string) $file->getAttribute('name', '');
        }

        $isAPIKey = $user->isKey($authorization->getRoles());
        $isPrivilegedUser = $user->isPrivileged($authorization->getRoles());

        // Protection decides what the project's DRM accounts are asked to license,
        // so it is the project's call, like creating a rendition.
        if ($protection !== self::PROTECTION_NONE && !$isAPIKey && !$isPrivilegedUser) {
            throw new Exception(Exception::USER_UNAUTHORIZED, 'Only API keys and console users can protect a video.');
        }

        $allowedPermissions = [
            PermissionType::Read,
            PermissionType::Update,
            PermissionType::Delete,
        ];

        $permissions = Permission::aggregate($permissions, $allowedPermissions);

        if (\is_null($permissions)) {
            $permissions = [];
            // Privileged console creates still need a document ACL — playback URLs
            // authorize against `$permissions`, not admin mode.
            if (!empty($targetUser->getId())) {
                foreach ($allowedPermissions as $permission) {
                    $permissions[] = (new Permission($permission->value, 'user', $targetUser->getId()))->toString();
                }
            }
        }

        $roles = $authorization->getRoles();
        if (!$isAPIKey && !$isPrivilegedUser) {
            foreach ([PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete] as $type) {
                foreach ($permissions as $permission) {
                    $permission = Permission::parse($permission);
                    if ($permission->getPermission() != $type->value) {
                        continue;
                    }
                    $role = (new Role(
                        $permission->getRole(),
                        $permission->getIdentifier(),
                        $permission->getDimension()
                    ))->toString();
                    if (!$authorization->hasRole($role)) {
                        throw new Exception(Exception::USER_UNAUTHORIZED, 'Permissions must be one of: (' . \implode(', ', $roles) . ')');
                    }
                }
            }
        }

        // An API key or a privileged console caller spends the project's encode budget. Any signed-in user holds
        // videos.write, so a client caller is counted on its own: one account cannot spend the budget the
        // project's own servers rely on, or lock every other user out of creating videos.
        $isRateLimited = $timelimit(
            self::videoAbuseKey($isAPIKey || $isPrivilegedUser),
            self::VIDEO_LIMIT,
            self::ENCODE_PERIOD,
            function (TimeLimit $timeLimit) use ($project, $user, $response): bool {
                $timeLimit = $timeLimit->withParams([
                    '{projectId}' => (string) $project->getId(),
                    '{userId}' => (string) $user->getId(),
                ]);

                $enabled = System::getEnv('_APP_OPTIONS_ABUSE', 'enabled') !== 'disabled';
                $result = $enabled ? $timeLimit->check() : $timeLimit->peek();

                $response
                    ->addHeader('X-RateLimit-Limit', (string) $result->limit)
                    ->addHeader('X-RateLimit-Remaining', (string) $result->remaining)
                    ->addHeader('X-RateLimit-Reset', (string) $result->reset);

                return $enabled && $result->limited;
            }
        );

        if ($isRateLimited) {
            throw new Exception(Exception::GENERAL_RATE_LIMIT_EXCEEDED);
        }

        $videoId = $videoId === 'unique()' ? Id::unique() : $videoId;

        try {
            $video = $authorization->skip(fn () => $dbForProject->createDocument('videos', new Document([
                '$id' => $videoId,
                '$permissions' => $permissions,
                'bucketId' => $file->getAttribute('bucketId', $bucketId),
                'bucketInternalId' => $file->getAttribute('bucketInternalId', ''),
                'fileId' => $file->getId(),
                'fileInternalId' => $file->getSequence(),
                'name' => $name,
                'size' => $file->getAttribute('sizeOriginal', 0),
                'captionsExtracted' => false,
                'timelineStatus' => self::STATUS_PENDING,
                'search' => \implode(' ', [$file->getId(), $name]),
                // Written only when set, so a project whose migration has not
                // added the attribute yet keeps creating clear videos.
                ...($protection !== self::PROTECTION_NONE ? ['protection' => $protection] : []),
            ])));
        } catch (DuplicateException) {
            throw new Exception(Exception::VIDEO_ALREADY_EXISTS);
        }

        $queueForEvents->setParam('videoId', $video->getId());

        $publisherForVideos->enqueue(new VideoMessage(
            project: $project,
            action: VideoAction::Timeline,
            video: $video,
        ));

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($video, Response::MODEL_VIDEO);
    }

    /**
     * The count a video create is kept against: the project's own for a trusted caller, and per user within the
     * project for a client caller.
     */
    public static function videoAbuseKey(bool $trusted): string
    {
        return $trusted
            ? 'url:/v1/videos,projectId:{projectId}'
            : 'url:/v1/videos,projectId:{projectId},userId:{userId}';
    }
}
