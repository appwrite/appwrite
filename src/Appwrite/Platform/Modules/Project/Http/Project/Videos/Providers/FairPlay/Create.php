<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Videos\Providers\FairPlay;

use Appwrite\Event\Event;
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
        return 'createFairPlayVideoProvider';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/videos/providers/fairplay')
            ->desc('Create FairPlay video provider')
            ->groups(['api', 'project'])
            ->label('scope', 'project.videos.providers.write')
            ->label('event', 'projects.[projectId].providers.[providerId].create')
            ->label('audits.event', 'project.video-provider.create')
            ->label('audits.resource', 'project.video-provider/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'providers',
                name: 'createFairPlayVideoProvider',
                description: <<<EOT
                Connect the FairPlay Streaming credentials Apple issued your account, so protected videos play in Safari and on Apple devices. Apple devices fetch the application certificate from Appwrite. The private key and the application secret key are stored encrypted and never returned.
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
            ->param('certificate', '', new Text(8192), 'FairPlay Streaming application certificate, as base64 of its DER encoding.')
            ->param('privateKey', '', new Text(8192), 'Private key of the application certificate, PEM. Stored encrypted and never returned.')
            ->param('secret', '', new Text(32, 32), 'Application secret key (ASK), 32 hex characters. Stored encrypted and never returned.')
            ->param('duration', 0, new Range(0, 31536000), 'Seconds a licence stays usable on a device. 0 leaves it unlimited.', true)
            ->param('enabled', true, new Boolean(), 'Whether the provider licenses protected videos.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('project')
            ->inject('authorization')
            ->inject('queueForEvents')
            ->inject('clientForVideos')
            ->callback($this->action(...));
    }

    public function action(
        string $providerId,
        string $name,
        string $certificate,
        string $privateKey,
        string $secret,
        int $duration,
        bool $enabled,
        Response $response,
        Database $dbForProject,
        Document $project,
        Authorization $authorization,
        Event $queueForEvents,
        Client $clientForVideos
    ): void {
        $this->create(
            Provider::FAIRPLAY,
            $providerId,
            $name,
            $enabled,
            ['certificate' => $certificate, 'privateKey' => $privateKey, 'secret' => $secret],
            ['duration' => $duration],
            $response,
            $dbForProject,
            $project,
            $authorization,
            $queueForEvents,
            $clientForVideos,
        );
    }
}
