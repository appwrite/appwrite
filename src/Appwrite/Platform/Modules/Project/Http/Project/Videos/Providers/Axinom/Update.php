<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Axinom;

use Appwrite\Event\Event;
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
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updateAxinomVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/videos/providers/axinom/:providerId')
            ->desc('Update Axinom video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].update')
            ->label('audits.event', 'project.video-provider.update')
            ->label('audits.resource', 'project.video-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'updateAxinomVideoProvider',
                description: <<<EOT
                Update an Axinom video provider. Leave out what should stay as it is. Changing an endpoint requires the communication key again, since it is only used for the licence services it was given for.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_VIDEO_PROVIDER,
                    )
                ],
                // Nothing licenses through a provider yet. Preview SDK builds show it.
                hide: System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled',
            ))
            ->param('providerId', '', new UID(), 'Video provider unique ID.')
            ->param('name', null, new Nullable(new Text(128)), 'Video provider name. Max length: 128 chars.', true)
            ->param('communicationKeyId', null, new Nullable(new Text(36, 0)), 'ID of the tenant\'s communication key, a GUID. Pass an empty string to clear it.', true)
            ->param('communicationKey', null, new Nullable(new Text(44, 0)), 'The tenant\'s communication key, 32 bytes in base64. Pass an empty string to clear it. Stored encrypted and never returned.', true)
            ->param('widevineEndpoint', null, new Nullable(new Text(2048, 0)), 'URL of the tenant\'s Widevine licence service. Pass an empty string to license no Widevine device.', true)
            ->param('playreadyEndpoint', null, new Nullable(new Text(2048, 0)), 'URL of the tenant\'s PlayReady licence service. Pass an empty string to license no PlayReady device.', true)
            ->param('fairplayEndpoint', null, new Nullable(new Text(2048, 0)), 'URL of the tenant\'s FairPlay licence service. Pass an empty string to license no FairPlay device.', true)
            ->param('fairplayCertificate', null, new Nullable(new Text(8192, 0)), 'FairPlay application certificate issued by Apple, DER in base64. Pass an empty string to clear it. Never the private key.', true)
            ->param('duration', null, new Nullable(new Range(0, 31536000)), 'Seconds a licence stays usable on a device. 0 leaves it to the tenant\'s own policy.', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Whether the provider licenses protected videos.', true)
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
        ?string $name,
        ?string $communicationKeyId,
        ?string $communicationKey,
        ?string $widevineEndpoint,
        ?string $playreadyEndpoint,
        ?string $fairplayEndpoint,
        ?string $fairplayCertificate,
        ?int $duration,
        ?bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        PublicURL $publicURL,
        Provider $videoProvider
    ): void {
        $this->update(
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
