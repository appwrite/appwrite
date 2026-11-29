<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Captions\Manifest;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Manifest\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Span\Span;
use Utopia\Storage\Device;
use Utopia\Validator\WhiteList;

class Get extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'getCaptionManifest';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/videos/:videoId/outputs/:output/captions/:captionId/manifest')
            ->desc('Get caption manifest')
            ->groups(['api', 'videos'])
            ->label('scope', ['videos.play', 'videos.read'])
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('usage.resource', 'video/{request.videoId}')
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'playback',
                name: 'getCaptionManifest',
                description: '/docs/references/videos/get-caption-manifest.md',
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::ANY,
                type: MethodType::LOCATION,
                locationAuth: ['Project', 'Environment', 'ImpersonateUserId'],
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('output', '', new WhiteList(self::OUTPUTS, true), 'Streaming output format.', enum: new Enum(name: 'VideoOutput'))
            ->param('captionId', '', new UID(), 'Caption unique ID.')
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('user')
            ->inject('authorization')
            ->inject('deviceForVideos')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        string $output,
        string $captionId,
        Request $request,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Device $deviceForVideos
    ): void {
        $video = $this->authorizeVideo($dbForProject, $authorization, $user, $videoId);

        // The HLS playlist is built from the caption's own segments list. DASH
        // and CMAF serve the file itself and have no use for it.
        $read = fn () => $dbForProject->getDocument('videosCaptions', $captionId);
        $caption = $authorization->skip(fn () => $output === self::OUTPUT_HLS
            ? self::nested($dbForProject, $read)
            : $dbForProject->skipFilters($read, APP_VIDEOS_SUBQUERIES));

        if (
            $caption->isEmpty()
            || $caption->getAttribute('videoInternalId') !== $video->getSequence()
            || $caption->getAttribute('status') !== self::STATUS_READY
        ) {
            throw new Exception(Exception::VIDEO_CAPTION_NOT_FOUND);
        }

        // DASH and CMAF-DASH address the WebVTT file directly from the MPD's
        // <BaseURL> (mimeType text/vtt). CMAF-HLS keeps its playlist on the hls
        // output, because this same cmaf path is what the MPD fetches.
        if ($output === self::OUTPUT_DASH || $output === self::OUTPUT_CMAF) {
            $path = $caption->getAttribute('path', '');

            if (empty($path) || !$deviceForVideos->exists($path)) {
                throw new Exception(Exception::VIDEO_CAPTION_NOT_FOUND);
            }

            if ($this->captionBytesNotModified($request, $response, $caption)) {
                return;
            }

            $response
                ->setContentType('text/vtt')
                ->send((string) $deviceForVideos->read($path));

            return;
        }

        // No default: null means the list was not loaded, and the query runs.
        $segments = $caption->getAttribute('segments');
        Span::add('video.nested', $segments !== null);

        $segments ??= $this->getSegments($dbForProject, $authorization, 'videosCaptionsSegments', [
            Query::equal('captionInternalId', [$caption->getSequence()]),
        ]);

        if (empty($segments)) {
            throw new Exception(Exception::VIDEO_CAPTION_SEGMENT_NOT_FOUND);
        }

        $baseUri = $this->baseUri($video, $output) . '/captions/' . $caption->getId() . '/segments/';

        $entries = [];

        foreach ($segments as $segment) {
            $entries[] = [
                'duration' => $segment->getAttribute('duration', 0),
                'url' => $this->withProject($baseUri . $segment->getId(), $request, $video),
            ];
        }

        $manifest = $this->renderView('hls-captions', [
            'targetDuration' => \max(1, (int) \ceil((float) $caption->getAttribute('targetDuration', 1))),
            'segments' => $entries,
        ]);

        $this->sendManifest($response, $manifest, 'application/x-mpegurl');
    }
}
