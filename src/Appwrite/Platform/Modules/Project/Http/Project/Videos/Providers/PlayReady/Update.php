<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\PlayReady;

use Appwrite\Event\Event;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Appwrite\Video\Provider;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updatePlayReadyVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/videos/providers/playready/:providerId')
            ->desc('Update PlayReady video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].update')
            ->label('audits.event', 'project.video-provider.update')
            ->label('audits.resource', 'project.video-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'updatePlayReadyVideoProvider',
                description: <<<EOT
                Update a PlayReady video provider. Leave out what should stay as it is.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_VIDEO_PROVIDER,
                    )
                ],
            ))
            ->param('providerId', '', new UID(), 'Video provider unique ID.')
            ->param('name', null, new Nullable(new Text(128)), 'Video provider name. Max length: 128 chars.', true)
            ->param('endpoint', null, new Nullable(new Text(2048, 0)), 'PlayReady licence server URL. It may carry the placeholders `{kid}`, `{kid:base64}`, `{key:base64}`, `{key:hex}` and `{type}`. Pass an empty string to clear it.', true)
            ->param('seed', null, new Nullable(new Text(256, 0)), 'Key seed the licence server derives content keys from, base64 of at least 30 bytes. Pass an empty string to clear it. It can neither change nor be cleared while videos hold keys made from it. Stored encrypted and never returned.', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Whether the provider licenses protected videos.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->inject('publicURL')
            ->inject('clientForVideos')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        ?string $name,
        ?string $endpoint,
        ?string $seed,
        ?bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Client $clientForVideos
    ): void {
        if ($endpoint !== null && $endpoint !== '') {
            $this->assertEndpoint($endpoint, $publicURL);
        }

        $this->update(
            Provider::PLAYREADY,
            $providerId,
            $name,
            $enabled,
            ['seed' => $seed],
            ['endpoint' => $endpoint],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $clientForVideos,
        );
    }
}
