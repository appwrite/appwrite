<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Captions;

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
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createCaption';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/videos/:videoId/captions')
            ->desc('Create caption')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].captions.[captionId].create')
            ->label('audits.event', 'caption.create')
            ->label('audits.resource', 'video/{request.videoId}/caption/{response.$id}')
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'captions',
                name: 'createCaption',
                description: '/docs/references/videos/create-caption.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_VIDEO_CAPTION,
                    )
                ]
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('bucketId', '', new UID(), 'Storage bucket unique ID holding the caption file.')
            ->param('fileId', '', new UID(), 'Caption file unique ID.')
            // The name is rendered into HLS/DASH manifests, which are quote- and
            // line-delimited; the allowlist keeps structural characters out at the door.
            ->param('name', '', new Text(128, allowList: [...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER, ...Text::NUMBERS, ' ', '-', '.', ',', '(', ')', '_', '\'']), 'Caption display name. Allowed characters: a-z, A-Z, 0-9, space, and - . , ( ) _ \'')
            ->param('language', '', new WhiteList(\array_column(Config::getParam('locale-languages'), 'code2')), 'Caption ISO 639-2 three-letter language code.')
            ->param('default', false, new Boolean(true), 'Make this the default caption track for the video.', true)
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('user')
            ->inject('authorization')
            ->inject('timelimit')
            ->inject('queueForEvents')
            ->inject('publisherForVideos')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        string $bucketId,
        string $fileId,
        string $name,
        string $language,
        bool $default,
        Request $request,
        Response $response,
        Database $dbForProject,
        Document $project,
        User $user,
        Authorization $authorization,
        callable $timelimit,
        Event $queueForEvents,
        VideoPublisher $publisherForVideos
    ): void {
        $video = $this->getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);
        $this->assertCanUpdateVideo($authorization, $user, $video);
        $file = $this->assertFileAccess($dbForProject, $authorization, $user, $request->getScopes(), $bucketId, $fileId);

        if (!\in_array($file->getAttribute('mimeType', ''), self::CAPTION_MIME_TYPES, true)) {
            throw new Exception(Exception::VIDEO_CAPTION_NOT_VALID);
        }

        $isRateLimited = $timelimit(
            'url:/v1/videos/captions,projectId:{projectId},videoId:{videoId}',
            self::CAPTION_LIMIT,
            self::ENCODE_PERIOD,
            function (TimeLimit $timeLimit) use ($project, $video, $response): bool {
                $timeLimit = $timeLimit->withParams([
                    '{projectId}' => (string) $project->getId(),
                    '{videoId}' => (string) $video->getId(),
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

        $caption = $authorization->skip(fn () => $dbForProject->createDocument('videosCaptions', new Document([
            '$id' => Id::unique(),
            'videoId' => $video->getId(),
            'videoInternalId' => $video->getSequence(),
            'bucketId' => $file->getAttribute('bucketId', $bucketId),
            'bucketInternalId' => $file->getAttribute('bucketInternalId', ''),
            'fileId' => $file->getId(),
            'fileInternalId' => $file->getSequence(),
            'name' => $name,
            'code' => $language,
            'default' => $default,
            'status' => self::STATUS_PENDING,
        ])));

        if ($default) {
            // After the insert, so a failed create cannot cost the video its
            // default track.
            $this->clearDefault($dbForProject, $authorization, $user, $video, $caption->getId());
        } else {
            // Uploads outrank auto-extracted tracks: when the current default is
            // an embedded track for the same language, the upload takes the flag
            // so players pick the authored file first. Runs after the insert so a
            // failed create cannot cost the video its default track. Nothing is
            // deleted — extraction runs once per video, so removing an extracted
            // track is irreversible and stays an explicit user action.
            $caption = $this->takeDefaultFromEmbedded($dbForProject, $authorization, $video, $caption);
        }

        // The video carries its captions, so its cached copy is now stale.
        $dbForProject->purgeCachedDocument('videos', $video->getId());

        $publisherForVideos->enqueue(new VideoMessage(
            project: $project,
            action: VideoAction::Caption,
            video: $video,
            caption: $caption,
        ));

        $queueForEvents
            ->setParam('videoId', $video->getId())
            ->setParam('captionId', $caption->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($caption, Response::MODEL_VIDEO_CAPTION);
    }

    /**
     * Demote an auto-extracted default track of the same language and hand the
     * flag to the just-created upload. An uploaded default (authored choice) is
     * left alone.
     *
     * Demote before promote: a failure between the two writes leaves the video
     * with no default rather than two, and players handle a missing default far
     * better than a pair of DEFAULT=YES tracks in one manifest.
     */
    private function takeDefaultFromEmbedded(
        Database $dbForProject,
        Authorization $authorization,
        Document $video,
        Document $caption
    ): Document {
        $current = $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->findOne('videosCaptions', [
                Query::equal('videoInternalId', [$video->getSequence()]),
                Query::equal('default', [true]),
            ]),
            APP_VIDEOS_SUBQUERIES,
        ));

        if ($current->isEmpty() || !empty($current->getAttribute('fileId', ''))) {
            return $caption;
        }

        $currentLanguage = (string) $current->getAttribute('code', '');
        $uploadedLanguage = (string) $caption->getAttribute('code', '');

        if ($currentLanguage !== $uploadedLanguage) {
            return $caption;
        }

        // updateDocument re-reads the row forUpdate; keep the caption filters off.
        $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->updateDocument(
                'videosCaptions',
                $current->getId(),
                new Document(['default' => false])
            ),
            APP_VIDEOS_SUBQUERIES,
        ));

        return $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->updateDocument(
                'videosCaptions',
                $caption->getId(),
                new Document(['default' => true])
            ),
            APP_VIDEOS_SUBQUERIES,
        ));
    }

    /**
     * Only one track per video may be the default, so demote any current holder.
     */
    private function clearDefault(Database $dbForProject, Authorization $authorization, User $user, Document $video, string $captionId): void
    {
        $isAPIKey = $user->isKey($authorization->getRoles());
        $isPrivilegedUser = $user->isPrivileged($authorization->getRoles());

        // The video row is the lock: two requests promoting different tracks
        // at once would otherwise each demote the other and leave no default.
        // Under the lock the later request wins, and its own row is re-asserted
        // in case the earlier one already demoted it. Session callers take that
        // lock through document ACL. API keys and privileged users are not on
        // the document's permission list, so they skip it. Caption rows have no
        // permissions; their writes stay skipped after the parent was authorized.
        // None of these reads uses a nested list, so the video filters are off.
        $dbForProject->skipFilters(fn () => $dbForProject->withTransaction(function () use ($dbForProject, $authorization, $video, $captionId, $isAPIKey, $isPrivilegedUser): void {
            if ($isAPIKey || $isPrivilegedUser) {
                $locked = $authorization->skip(fn () => $dbForProject->getDocument('videos', $video->getId(), forUpdate: true));
            } else {
                $locked = $dbForProject->getDocument('videos', $video->getId(), forUpdate: true);
            }

            if ($locked->isEmpty()) {
                throw new Exception(Exception::VIDEO_NOT_FOUND);
            }

            $authorization->skip(function () use ($dbForProject, $video, $captionId): void {
                $existing = $dbForProject->find('videosCaptions', [
                    Query::equal('videoInternalId', [$video->getSequence()]),
                    Query::equal('default', [true]),
                    Query::limit(APP_LIMIT_SUBQUERY),
                ]);

                $promoted = false;
                foreach ($existing as $caption) {
                    if ($caption->getId() === $captionId) {
                        $promoted = true;
                        continue;
                    }

                    $dbForProject->updateDocument('videosCaptions', $caption->getId(), new Document(['default' => false]));
                }

                if (!$promoted) {
                    $dbForProject->updateDocument('videosCaptions', $captionId, new Document(['default' => true]));
                }
            });
        }), APP_VIDEOS_SUBQUERIES);
    }
}
