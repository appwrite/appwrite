<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\ClearKey;

use Appwrite\Event\Event;
use Appwrite\Locking\Locks;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Video\Provider;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updateClearKeyVideoDrmProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/videos/providers/clearkey/:providerId')
            ->desc('Update Clear Key video DRM provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].update')
            ->label('audits.event', 'project.video-drm-provider.update')
            ->label('audits.resource', 'project.video-drm-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'updateClearKeyVideoDrmProvider',
                description: <<<EOT
                Update a Clear Key video DRM provider. Available in development mode only.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_VIDEO_DRM_PROVIDER,
                    )
                ],
                // Development mode only. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('providerId', '', new UID(), 'Video DRM provider unique ID.')
            ->param('name', null, new Nullable(new Text(128)), 'Video DRM provider name. Max length: 128 chars.', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Whether the provider licenses protected videos.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->inject('publicURL')
            ->inject('videoDrmProvider')
            ->inject('locks')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        ?string $name,
        ?bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Provider $videoDrmProvider,
        Locks $locks
    ): void {
        $this->update(
            Provider::CLEARKEY,
            $providerId,
            $name,
            $enabled,
            [],
            [],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $publicURL,
            $videoDrmProvider,
            $locks,
        );
    }
}
