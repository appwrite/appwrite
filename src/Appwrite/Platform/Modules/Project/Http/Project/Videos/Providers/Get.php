<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers;

use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;

class Get extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'getVideoDrmProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_GET)
            ->setHttpPath('/v1/project/videos/providers/:providerId')
            ->desc('Get video DRM provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.read')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'getVideoDrmProvider',
                description: <<<EOT
                Get a video DRM provider by its unique ID. Credentials are never returned.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_VIDEO_DRM_PROVIDER,
                    )
                ],
            ))
            ->param('providerId', '', new UID(), 'Video DRM provider unique ID.')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        Response $response,
        Database $dbForProject,
        Authorization $authorization
    ): void {
        $provider = $authorization->skip(fn () => $dbForProject->getDocument('videosDrmProviders', $providerId));

        if ($provider->isEmpty()) {
            throw new Exception(Exception::VIDEO_DRM_PROVIDER_NOT_FOUND);
        }

        $response->dynamic($provider, Response::MODEL_VIDEO_DRM_PROVIDER);
    }
}
