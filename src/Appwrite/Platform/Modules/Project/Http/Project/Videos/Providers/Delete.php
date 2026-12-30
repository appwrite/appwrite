<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\System\System;

class Delete extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'deleteVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/project/videos/providers/:providerId')
            ->desc('Delete video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].delete')
            ->label('audits.event', 'project.video-provider.delete')
            ->label('audits.resource', 'project.video-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'deleteVideoProvider',
                description: <<<EOT
                Disconnect a video DRM provider and destroy its credentials. Protected videos stay encrypted: their keys are kept, so connecting a provider again licenses them again.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE,
                // Nothing licenses through a provider yet. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('providerId', '', new UID(), 'Video provider unique ID.')
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents
    ): void {
        $provider = $authorization->skip(fn () => $dbForProject->getDocument('videosDrmProviders', $providerId));

        if ($provider->isEmpty()) {
            throw new Exception(Exception::VIDEO_PROVIDER_NOT_FOUND);
        }

        $deleted = $authorization->skip(fn () => $dbForProject->deleteDocument('videosDrmProviders', $provider->getId()));

        if (!$deleted) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to remove video provider from DB');
        }

        $queueForEvents
            ->setParam('projectId', $project->getId())
            ->setParam('providerId', $provider->getId())
            ->setPayload($response->output($provider, Response::MODEL_VIDEO_PROVIDER));

        $response->noContent();
    }
}
