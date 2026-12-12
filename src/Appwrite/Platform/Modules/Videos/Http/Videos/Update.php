<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Base;
use Appwrite\Platform\Modules\Videos\SegmentCache;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\PermissionType;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Permissions;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updateVideo';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/videos/:videoId')
            ->desc('Update video')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].update')
            ->label('audits.event', 'video.update')
            ->label('audits.resource', 'video/{request.videoId}')
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'videos',
                name: 'update',
                description: '/docs/references/videos/update-video.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_VIDEO,
                    )
                ]
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('name', null, new Nullable(new Text(2048)), 'Video name. Max length: 2048 chars.', true)
            ->param('permissions', null, new Nullable(new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write])), 'An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions).', true)
            ->param('protection', null, new Nullable(new WhiteList(self::PROTECTIONS, true)), 'How the video is protected: `none`, or `drm` to encrypt its renditions. It can only change while the video has no renditions. Only API keys and console users can change it.', true, enum: new Enum(name: 'VideoProtection'))
            ->inject('response')
            ->inject('dbForProject')
            ->inject('user')
            ->inject('authorization')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('purgeVideoSegmentCache')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        ?string $name,
        ?array $permissions,
        ?string $protection,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Document $project,
        Event $queueForEvents,
        SegmentCache $segmentCache
    ): void {
        $current = $this->getAuthorizedVideo($dbForProject, $authorization, $user, $videoId, nested: true);

        $roles = $authorization->getRoles();
        $isAPIKey = $user->isKey($roles);
        $isPrivilegedUser = $user->isPrivileged($roles);

        $permissions = Permission::aggregate($permissions, [
            PermissionType::Read,
            PermissionType::Update,
            PermissionType::Delete,
        ]);

        if (!$isAPIKey && !$isPrivilegedUser && !\is_null($permissions)) {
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

        $updates = [];
        if ($name !== null) {
            $updates['name'] = $name;
            $updates['search'] = \implode(' ', [$current->getAttribute('fileId', ''), $name]);
        }
        if ($permissions !== null) {
            $updates['$permissions'] = $permissions;
        }

        $protecting = $protection !== null && $protection !== $current->getAttribute('protection', self::PROTECTION_NONE);

        if ($protecting) {
            if (!$isAPIKey && !$isPrivilegedUser) {
                throw new Exception(Exception::USER_UNAUTHORIZED, 'Only API keys and console users can change the protection of a video.');
            }

            $updates['protection'] = $protection;
        }

        $data = new Document($updates);

        if ($protecting) {
            $video = $this->protect($dbForProject, $authorization, $user, $current, $data);
        } elseif ($isAPIKey || $isPrivilegedUser) {
            $video = $authorization->skip(fn () => $dbForProject->updateDocument('videos', $current->getId(), $data));
        } else {
            $video = $dbForProject->updateDocument('videos', $current->getId(), $data);
        }

        // Drop Fastly's public segment copies for this video (old updatedAt URLs
        // share the Surrogate-Key). Rename and permission changes both land here.
        $segmentCache->purge($project->getId(), $video->getId());

        $queueForEvents->setParam('videoId', $video->getId());

        // Update skips subqueries; name and permissions do not change renditions.
        $video->setAttribute('renditions', $current->getAttribute('renditions', []));

        $response->dynamic($video, Response::MODEL_VIDEO);
    }

    /**
     * Writes an update that changes the video's protection, which only a
     * video without renditions can.
     *
     * The video row is the lock, and creating a rendition takes it too, so
     * the two never overlap: a rendition created first is counted here, and
     * one created after is packaged under the new protection. Otherwise a
     * rendition could keep the protection the video just left, and no
     * manifest would ever list it.
     */
    private function protect(Database $dbForProject, Authorization $authorization, User $user, Document $video, Document $data): Document
    {
        return $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $user, $video, $data): Document {
            $locked = self::getAuthorizedVideo($dbForProject, $authorization, $user, $video->getId(), lock: true);
            $previous = $locked->getAttribute('protection', self::PROTECTION_NONE);

            // Another request may have made the same change before the lock was granted.
            if ($previous !== $data->getAttribute('protection')) {
                // Media already packaged would be served under the other protection:
                // in the clear for a protected video, or locked for a clear one.
                $renditions = $authorization->skip(fn () => $dbForProject->count('videosRenditions', [
                    Query::equal('videoInternalId', [$locked->getSequence()]),
                ], 1));

                if ($renditions > 0) {
                    throw new Exception(Exception::VIDEO_PROTECTION_IN_USE);
                }

                // Back in the clear, the keys protect nothing and are destroyed.
                if ($previous === self::PROTECTION_DRM) {
                    $authorization->skip(fn () => self::deleteMatchingDocuments($dbForProject, 'videosDrmKeys', [
                        Query::equal('videoInternalId', [$locked->getSequence()]),
                    ]));
                }
            }

            return $authorization->skip(fn () => $dbForProject->updateDocument('videos', $locked->getId(), $data));
        });
    }
}
