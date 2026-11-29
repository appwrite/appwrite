<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Renditions;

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
use Appwrite\Utopia\Response;
use Utopia\Abuse\Adapter\TimeLimit;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\WhiteList;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createRendition';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/videos/:videoId/renditions')
            ->desc('Create rendition')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.write')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('event', 'videos.[videoId].renditions.[renditionId].create')
            ->label('audits.event', 'rendition.create')
            ->label('audits.resource', 'video/{request.videoId}/rendition/{response.$id}')
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'renditions',
                name: 'createRendition',
                description: '/docs/references/videos/create-rendition.md',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_ACCEPTED,
                        model: Response::MODEL_VIDEO_RENDITION,
                    )
                ]
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('profileId', '', new UID(), 'Video profile unique ID to encode against.')
            ->param('output', '', new WhiteList(self::OUTPUTS, true), 'Streaming output format to package as.', enum: new Enum(name: 'VideoOutput'))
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
        string $profileId,
        string $output,
        Response $response,
        Database $dbForProject,
        Document $project,
        User $user,
        Authorization $authorization,
        callable $timelimit,
        Event $queueForEvents,
        VideoPublisher $publisherForVideos
    ): void {
        // Each encode spends the project's compute, so only the console and API keys may start one.
        $roles = $authorization->getRoles();
        if (!$user->isKey($roles) && !$user->isPrivileged($roles)) {
            throw new Exception(Exception::USER_UNAUTHORIZED, 'Renditions can only be created from the console or with an API key.');
        }

        $video = $this->getAuthorizedVideo($dbForProject, $authorization, $user, $videoId);

        $profile = $authorization->skip(fn () => $dbForProject->getDocument('videosProfiles', $profileId));

        if ($profile->isEmpty()) {
            throw new Exception(Exception::VIDEO_PROFILE_NOT_FOUND);
        }

        $codec = self::normalizeCodec($profile->getAttribute('codec'));
        $this->assertCodecEnabled($codec);
        $this->assertCodecSupportsOutput($codec, $output);

        $existing = $authorization->skip(fn () => $dbForProject->skipFilters(
            fn () => $dbForProject->find('videosRenditions', [
                Query::equal('videoInternalId', [$video->getSequence()]),
                Query::equal('profileId', [$profile->getId()]),
                Query::equal('output', [$output]),
                Query::limit(1),
            ]),
            APP_VIDEOS_SUBQUERIES,
        ));
        if (!empty($existing)) {
            throw new Exception(Exception::VIDEO_RENDITION_ALREADY_EXISTS);
        }

        $isRateLimited = $timelimit(
            'projectId:{projectId},videoId:{videoId}',
            self::RENDITION_LIMIT,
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

        $width = (int) $profile->getAttribute('width', 0);
        $height = (int) $profile->getAttribute('height', 0);
        $videoBitRate = (int) $profile->getAttribute('videoBitRate', 0);
        $audioBitRate = (int) $profile->getAttribute('audioBitRate', 0);

        try {
            $rendition = $authorization->skip(fn () => $dbForProject->createDocument('videosRenditions', new Document([
                '$id' => Id::unique(),
                'videoId' => $video->getId(),
                'videoInternalId' => $video->getSequence(),
                'profileId' => $profile->getId(),
                'profileInternalId' => $profile->getSequence(),
                'name' => $width . 'X' . $height . '@' . ($videoBitRate + $audioBitRate),
                'width' => $width,
                'height' => $height,
                'videoBitRate' => $videoBitRate,
                'audioBitRate' => $audioBitRate,
                'output' => $output,
                'codec' => $codec,
                'status' => self::STATUS_PENDING,
                'progress' => '0',
            ])));
        } catch (DuplicateException) {
            throw new Exception(Exception::VIDEO_RENDITION_ALREADY_EXISTS);
        }

        // The video carries its renditions, so its cached copy is now stale.
        $dbForProject->purgeCachedDocument('videos', $video->getId());

        $publisherForVideos->enqueue(new VideoMessage(
            project: $project,
            action: VideoAction::Encode,
            video: $video,
            profile: $profile,
            rendition: $rendition,
            output: $output,
        ));

        $queueForEvents
            ->setParam('videoId', $video->getId())
            ->setParam('renditionId', $rendition->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_ACCEPTED)
            ->dynamic($rendition, Response::MODEL_VIDEO_RENDITION);
    }
}
