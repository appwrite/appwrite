<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Renditions;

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
        return 'deleteRendition';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/videos/:videoId/renditions/:renditionId')
            ->desc('Delete rendition')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].renditions.[renditionId].delete')
            ->label('audits.event', 'rendition.delete')
            ->label('audits.resource', 'video/{request.videoId}/rendition/{request.renditionId}')
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'renditions',
                name: 'deleteRendition',
                description: '/docs/references/videos/delete-rendition.md',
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
            ->param('renditionId', '', new UID(), 'Rendition unique ID.')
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
        string $renditionId,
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

        $rendition = $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->getDocument('videosRenditions', $renditionId),
            APP_VIDEOS_SUBQUERIES,
        ));

        if ($rendition->isEmpty() || $rendition->getAttribute('videoInternalId') !== $video->getSequence()) {
            throw new Exception(Exception::VIDEO_RENDITION_NOT_FOUND);
        }

        // Encode exits if the row is gone while still pending. After claim the
        // worker still writes through started → ended → ready, so delete
        // must wait. Same retention as abortStaleRenditions.
        if (\in_array($rendition->getAttribute('status'), [
            self::STATUS_STARTED,
            self::STATUS_ENDED,
        ], true)) {
            $retention = (int) System::getEnv('_APP_MAINTENANCE_RETENTION_RENDITION', '43200');
            $cutoff = DateTime::addSeconds(new \DateTime(), -1 * $retention);
            // Instants, not strings: the row's date carries a `T` and an offset,
            // the cutoff a space and none, and as strings every row updated on
            // the cutoff's own day looks newer than it.
            $utc = new \DateTimeZone('UTC');
            if (new \DateTime((string) $rendition->getUpdatedAt(), $utc) > new \DateTime($cutoff, $utc)) {
                throw new Exception(Exception::VIDEO_RENDITION_IN_PROGRESS);
            }
        }

        $this->deleteRendition(
            $dbForProject,
            $authorization,
            $publisherForDeletes,
            $project,
            $rendition
        );

        // Deleting a rendition does not bump the video's $updatedAt, so the
        // video key is what takes the cached segments down. The other
        // qualities share that key and are re-fetched on the next miss.
        $segmentCache->purge($project->getId(), $video->getId());

        $queueForEvents
            ->setParam('videoId', $video->getId())
            ->setParam('renditionId', $rendition->getId())
            ->setPayload($response->output($rendition, Response::MODEL_VIDEO_RENDITION));

        $response->noContent();
    }
}
