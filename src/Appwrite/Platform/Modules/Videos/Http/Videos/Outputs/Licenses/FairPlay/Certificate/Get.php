<?php

namespace Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\FairPlay\Certificate;

use Appwrite\Platform\Modules\Videos\Http\Videos\Outputs\Licenses\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Documents\User;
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

class Get extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'getFairPlayCertificate';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/videos/:videoId/outputs/:output/licenses/fairplay/certificate')
            ->desc('Get FairPlay certificate')
            ->groups(['api', 'videos'])
            ->label('scope', 'videos.read')
            ->label('resourceType', RESOURCE_TYPE_VIDEOS)
            ->label('sdk', new Method(
                namespace: 'videos',
                group: 'playback',
                name: 'getFairPlayCertificate',
                // Players fetch this before a FairPlay licence; apps never call it directly. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
                description: <<<EOT
                Get the FairPlay Streaming application certificate an Apple device encrypts its licence request to. The viewer must be allowed to read the video.
                EOT,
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
            ->param('output', '', new WhiteList(self::OUTPUTS, true), 'Streaming output the device plays: `cmaf`.', enum: new Enum(name: 'VideoOutput'))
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
        Response $response,
        Database $dbForProject,
        User $user,
        Authorization $authorization,
        Client $clientForVideos
    ): void {
        $this->certificate($videoId, $output, $response, $dbForProject, $user, $authorization, $clientForVideos);
    }
}
