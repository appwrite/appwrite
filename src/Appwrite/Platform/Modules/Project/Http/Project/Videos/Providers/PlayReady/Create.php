<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\PlayReady;

use Appwrite\Event\Event;
use Appwrite\Network\Validator\PublicURL;
use Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Base;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Appwrite\Video\Provider;
use Utopia\Client\Client;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createPlayReadyVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/videos/providers/playready')
            ->desc('Create PlayReady video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].create')
            ->label('audits.event', 'project.video-provider.create')
            ->label('audits.resource', 'project.video-provider/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'createPlayReadyVideoProvider',
                description: <<<EOT
                Connect a PlayReady licence server, so protected videos play in Edge and on Windows, Xbox and smart TVs. Appwrite forwards each device's licence request to the server. The endpoint may carry placeholders that are filled in for each request: `{kid}`, `{kid:base64}`, `{key:base64}`, `{key:hex}` and `{type}`. Give a key seed instead when the server derives keys from one: the key then never travels.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_VIDEO_PROVIDER,
                    )
                ],
            ))
            ->param('providerId', '', new CustomId(), 'Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.')
            ->param('name', '', new Text(128), 'Video provider name. Max length: 128 chars.')
            ->param('endpoint', '', new Text(2048), 'PlayReady licence server URL. It may carry the placeholders `{kid}`, `{kid:base64}`, `{key:base64}`, `{key:hex}` and `{type}`.')
            ->param('seed', '', new Text(256, 0), 'Key seed the licence server derives content keys from, base64 of at least 30 bytes. When set, Appwrite derives each video\'s key from its ID the same way. Stored encrypted and never returned.', true)
            ->param('enabled', true, new Boolean(), 'Whether the provider licenses protected videos.', true)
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
        string $name,
        string $endpoint,
        string $seed,
        bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Client $clientForVideos
    ): void {
        $this->assertEndpoint($endpoint, $publicURL);

        $this->create(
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
