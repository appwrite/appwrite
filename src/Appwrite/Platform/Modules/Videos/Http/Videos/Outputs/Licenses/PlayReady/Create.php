<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\PlayReady;

use Appwrite\Abuse\Limit;
use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\WhiteList;
use Utopia\Video\Protection;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createPlayReadyLicense';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/videos/:videoId/outputs/:output/licenses/playready')
            ->desc('Create PlayReady license')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.read')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('abuse', [Limit::attempts(['projectId', 'ip', 'url', 'param.videoId'], self::RATE, seconds: 60)])
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'playback',
                name: 'createPlayReadyLicense',
                // Players post here from the manifest; apps never call it directly. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
                description: <<<EOT
                Answer a PlayReady licence request for a protected video. Send the SOAP request exactly as the device's DRM module wrote it; the answer is the licence for that device. The viewer must be allowed to read the video.
                EOT,
                auth: [AuthType::ADMIN, AuthType::SESSION, AuthType::KEY, AuthType::JWT],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::ANY,
            ))
            ->param('videoId', '', new UID(), 'Video unique ID.')
            ->param('output', '', new WhiteList(self::OUTPUTS, true), 'Streaming output the device plays: `dash` or `cmaf`.', enum: new Enum(name: 'VideoOutput'))
            ->inject('request')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('user')
            ->inject('authorization')
            ->inject('clientForVideos')
            ->callback($this->action(...));
    }

    public function action(
        string $videoId,
        string $output,
        Request $request,
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Client $clientForVideos
    ): void {
        $this->license(
            Protection::PLAYREADY,
            'text/xml; charset=utf-8',
            $videoId,
            $output,
            $request,
            $response,
            $dbForProject,
            $user,
            $authorization,
            $clientForVideos,
        );
    }
}
