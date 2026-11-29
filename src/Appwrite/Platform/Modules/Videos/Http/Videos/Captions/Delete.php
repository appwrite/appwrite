<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Captions;

use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Base;
use Appwrite\Platform\Modules\Videos\SegmentCache;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

class Delete extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'deleteCaption';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/videos/:videoId/captions/:captionId')
            ->desc('Delete caption')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].captions.[captionId].delete')
            ->label('audits.event', 'caption.delete')
            ->label('audits.resource', 'video/{request.videoId}/caption/{request.captionId}')
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'captions',
                name: 'deleteCaption',
                description: '/docs/references/videos/delete-caption.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('captionId', '', new UID(), 'Caption unique ID.')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('user')
            ->inject('authorization')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('publisherForDeletes')
            ->inject('purgeVideoSegmentCache')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        string $captionId,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Document $project,
        Event $queueForEvents,
        DeletePublisher $publisherForDeletes,
        SegmentCache $segmentCache
    ): void {
        $video = $this->getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);
        $this->assertCanUpdateVideo($authorization, $user, $video);

        $caption = $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->getDocument('videosCaptions', $captionId),
            APP_VIDEOS_SUBQUERIES,
        ));

        if ($caption->isEmpty() || $caption->getAttribute('videoInternalId') !== $video->getSequence()) {
            throw new Exception(Exception::VIDEO_CAPTION_NOT_FOUND);
        }

        // Delete only while the row still matches the guard. A snapshot check
        // then an unconditional deleteDocument races the worker's pending→started
        // claim. Same retention window as abortStaleRenditions / rendition delete.
        $scope = [
            Query::equal('videoInternalId', [$video->getSequence()]),
        ];

        $deleted = $authorization->skip(fn () => self::deleteDocumentIf(
            $dbForProject,
            'videosCaptions',
            $caption->getId(),
            [
                ...$scope,
                Query::notEqual('status', [self::STATUS_STARTED]),
            ]
        ));

        if (!$deleted) {
            $retention = (int) System::getEnv('_APP_MAINTENANCE_RETENTION_RENDITION', '43200');
            $cutoff = DateTime::addSeconds(new \DateTime(), -1 * $retention);
            $deleted = $authorization->skip(fn () => self::deleteDocumentIf(
                $dbForProject,
                'videosCaptions',
                $caption->getId(),
                [
                    ...$scope,
                    Query::equal('status', [self::STATUS_STARTED]),
                    Query::lessThanEqual('$updatedAt', $cutoff),
                ]
            ));
        }

        if (!$deleted) {
            $current = $authorization->skip(fn () => $dbForProject->skipFilters(
                fn () => $dbForProject->getDocument('videosCaptions', $captionId),
                APP_VIDEOS_SUBQUERIES,
            ));
            if ($current->isEmpty() || $current->getAttribute('videoInternalId') !== $video->getSequence()) {
                throw new Exception(Exception::VIDEO_CAPTION_NOT_FOUND);
            }

            throw new Exception(Exception::VIDEO_CAPTION_IN_PROGRESS);
        }

        // The video carries its captions, so its cached copy is now stale.
        $dbForProject->purgeCachedDocument('videos', $video->getId());

        $this->deleteCaption(
            $dbForProject,
            $authorization,
            $publisherForDeletes,
            $project,
            $caption
        );

        $queueForEvents
            ->setParam('videoId', $video->getId())
            ->setParam('captionId', $caption->getId())
            ->setPayload($response->output($caption, Response::MODEL_VIDEO_CAPTION));

        // The row is already gone and file cleanup is queued. Public segments
        // stay cached under the video key until this purge.
        $segmentCache->purge($project->getId(), $video->getId());

        $response->noContent();
    }
}
