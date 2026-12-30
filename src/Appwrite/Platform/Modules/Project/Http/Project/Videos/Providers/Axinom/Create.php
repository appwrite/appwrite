<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Axinom;

use Appwrite\Event\Event;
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
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Create extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'createAxinomVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/videos/providers/axinom')
            ->desc('Create Axinom video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].create')
            ->label('audits.event', 'project.video-provider.create')
            ->label('audits.resource', 'project.video-provider/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'createAxinomVideoProvider',
                description: <<<EOT
                Connect an Axinom DRM tenant, which licenses protected videos for Widevine, PlayReady and FairPlay. Appwrite passes each device's licence request to the tenant's licence service of that system, together with the video's key, encrypted and signed with the tenant's communication key. The provider licenses the systems it has an endpoint for, and FairPlay only with its certificate. The communication key is stored encrypted and never returned.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_VIDEO_PROVIDER,
                    )
                ],
                // Nothing licenses through a provider yet. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('providerId', '', new CustomId(), 'Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.')
            ->param('name', '', new Text(128), 'Video provider name. Max length: 128 chars.')
            ->param('communicationKeyId', '', new Text(36, 36), 'ID of the tenant\'s communication key, a GUID.')
            ->param('communicationKey', '', new Text(44, 44), 'The tenant\'s communication key, 32 bytes in base64. Stored encrypted and never returned.')
            ->param('widevineEndpoint', '', new Text(2048, 0), 'URL of the tenant\'s Widevine licence service, as `https://[tenant].drm-widevine-licensing.axprod.net/AcquireLicense`. Leave empty to license no Widevine device.', true)
            ->param('playreadyEndpoint', '', new Text(2048, 0), 'URL of the tenant\'s PlayReady licence service, as `https://[tenant].drm-playready-licensing.axprod.net/AcquireLicense`. Leave empty to license no PlayReady device.', true)
            ->param('fairplayEndpoint', '', new Text(2048, 0), 'URL of the tenant\'s FairPlay licence service, as `https://[tenant].drm-fairplay-licensing.axprod.net/AcquireLicense`. Leave empty to license no FairPlay device.', true)
            ->param('fairplayCertificate', '', new Text(8192, 0), 'FairPlay application certificate issued by Apple, DER in base64. Devices fetch it before they ask for a licence, so it is returned. Never the private key.', true)
            ->param('duration', 0, new Range(0, 31536000), 'Seconds a licence stays usable on a device. 0 leaves it to the tenant\'s own policy.', true)
            ->param('enabled', true, new Boolean(), 'Whether the provider licenses protected videos.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->inject('publicURL')
            ->inject('videoProvider')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        string $name,
        string $communicationKeyId,
        string $communicationKey,
        string $widevineEndpoint,
        string $playreadyEndpoint,
        string $fairplayEndpoint,
        string $fairplayCertificate,
        int $duration,
        bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Provider $videoProvider
    ): void {
        $this->create(
            Provider::AXINOM,
            $providerId,
            $name,
            $enabled,
            ['communicationKey' => $communicationKey],
            [
                'communicationKeyId' => $communicationKeyId,
                'widevineEndpoint' => $widevineEndpoint,
                'playreadyEndpoint' => $playreadyEndpoint,
                'fairplayEndpoint' => $fairplayEndpoint,
                'fairplayCertificate' => $fairplayCertificate,
                'duration' => $duration,
            ],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $publicURL,
            $videoProvider,
        );
    }
}
