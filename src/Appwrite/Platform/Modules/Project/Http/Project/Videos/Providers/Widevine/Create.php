<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Widevine;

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
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createWidevineVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/videos/providers/widevine')
            ->desc('Create Widevine video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].create')
            ->label('audits.event', 'project.video-provider.create')
            ->label('audits.resource', 'project.video-provider/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'createWidevineVideoProvider',
                description: <<<EOT
                Connect a Widevine account, so protected videos play in Chrome, Firefox and Edge and on Android. Appwrite signs each licence request with the account's signing key and IV, which are stored encrypted and never returned.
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
            ->param('signer', '', new Text(128), 'Widevine account name, which signs the licence requests and names the provider they are issued for.')
            ->param('secret', '', new Text(64, 64), 'Signing key of the Widevine account, 64 hex characters. Stored encrypted and never returned.')
            ->param('iv', '', new Text(32, 32), 'Signing IV of the Widevine account, 32 hex characters. Stored encrypted and never returned.')
            ->param('endpoint', '', new Text(2048, 0), 'Widevine licence service URL, without a path. Defaults to the production service, `https://license.widevine.com`; Google\'s test account uses `https://license.uat.widevine.com`.', true)
            ->param('duration', 0, new Range(0, 31536000), 'Seconds a licence stays usable on a device. 0 leaves it to the account\'s own policy.', true)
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
        string $signer,
        string $secret,
        string $iv,
        string $endpoint,
        int $duration,
        bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Client $clientForVideos
    ): void {
        if ($endpoint !== '') {
            $this->assertEndpoint($endpoint, $publicURL);
        }

        $this->create(
            Provider::WIDEVINE,
            $providerId,
            $name,
            $enabled,
            ['secret' => $secret, 'iv' => $iv],
            ['signer' => $signer, 'endpoint' => $endpoint, 'duration' => $duration],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $clientForVideos,
        );
    }
}
