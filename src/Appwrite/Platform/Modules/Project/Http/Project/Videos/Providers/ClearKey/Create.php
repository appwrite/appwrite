<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\ClearKey;

use Appwrite\Event\Event;
use Appwrite\Locking\Locks;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Appwrite\Video\Provider;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

/**
 * W3C Clear Key has no account: the provider row only says the project uses it.
 */
class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createClearKeyVideoDrmProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/videos/providers/clearkey')
            ->desc('Create Clear Key video DRM provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].create')
            ->label('audits.event', 'project.video-drm-provider.create')
            ->label('audits.resource', 'project.video-drm-provider/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'createClearKeyVideoDrmProvider',
                description: <<<EOT
                Connect the W3C Clear Key system, which hands keys to the browser in the open. Available in development mode only.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_VIDEO_DRM_PROVIDER,
                    )
                ],
                // Development mode only. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('providerId', '', new CustomId(), 'Video DRM provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.')
            ->param('name', '', new Text(128), 'Video DRM provider name. Max length: 128 chars.')
            ->param('enabled', true, new Boolean(), 'Whether the provider licenses protected videos.', true)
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
        string $name,
        bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Provider $videoDrmProvider,
        Locks $locks
    ): void {
        $this->create(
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
