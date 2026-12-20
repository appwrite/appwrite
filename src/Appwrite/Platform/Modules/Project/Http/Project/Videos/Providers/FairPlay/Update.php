<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\FairPlay;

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
        return 'updateFairPlayVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/videos/providers/fairplay/:providerId')
            ->desc('Update FairPlay video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.drm.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].update')
            ->label('audits.event', 'project.video-provider.update')
            ->label('audits.resource', 'project.video-provider/{request.providerId}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'updateFairPlayVideoProvider',
                description: <<<EOT
                Update a FairPlay video provider. Leave out what should stay as it is. A new endpoint needs the certificate and the secret again, because they belong to the key server they were given for.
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
            ->param('certificate', null, new Nullable(new Text(8192, 0)), 'FairPlay Streaming application certificate, as base64 of its DER encoding. Pass an empty string to clear it.', true)
            ->param('endpoint', null, new Nullable(new Text(2048, 0)), 'URL of your FairPlay key server. Pass an empty string to clear it.', true)
            ->param('secret', null, new Nullable(new Text(256, 0)), 'Secret shared with your key server, at least 32 characters. Pass an empty string to clear it. Stored encrypted and never returned.', true)
            ->param('duration', null, new Nullable(new Range(0, 31536000)), 'Seconds a licence stays usable on a device. 0 leaves it unlimited.', true)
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
        ?string $certificate,
        ?string $endpoint,
        ?string $secret,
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
            Provider::FAIRPLAY,
            $providerId,
            $name,
            $enabled,
            ['certificate' => $certificate, 'secret' => $secret],
            ['endpoint' => $endpoint, 'duration' => $duration],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $clientForVideos,
        );
    }
}
