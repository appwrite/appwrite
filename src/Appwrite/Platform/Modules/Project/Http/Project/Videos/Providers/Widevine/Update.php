<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\Widevine;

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
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Update extends Base
{
    use HTTP;

    public static function getName()
    {
        return 'updateWidevineVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/videos/providers/widevine/:providerId')
            ->desc('Update Widevine video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].update')
            ->label('audits.event', 'project.video-provider.update')
            ->label('audits.resource', 'project.video-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'updateWidevineVideoProvider',
                description: <<<EOT
                Update a Widevine video provider. Leave out what should stay as it is. Changing the endpoint requires the signing key and IV again, since they are only used for the service they were given for.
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
            ->param('signer', null, new Nullable(new Text(128, 0)), 'Widevine account name. Pass an empty string to clear it.', true)
            ->param('secret', null, new Nullable(new Text(64, 0)), 'Signing key of the Widevine account, 64 hex characters. Pass an empty string to clear it. Stored encrypted and never returned.', true)
            ->param('iv', null, new Nullable(new Text(32, 0)), 'Signing IV of the Widevine account, 32 hex characters. Pass an empty string to clear it. Stored encrypted and never returned.', true)
            ->param('endpoint', null, new Nullable(new Text(2048, 0)), 'Widevine licence service URL, without a path. Pass an empty string to use the production service again.', true)
            ->param('duration', null, new Nullable(new Range(0, 31536000)), 'Seconds a licence stays usable on a device. 0 leaves it to the account\'s own policy.', true)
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
        ?string $signer,
        ?string $secret,
        ?string $iv,
        ?string $endpoint,
        ?int $duration,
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
