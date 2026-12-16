<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Platforms\Android\Integrity;

use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Abuse\PlayIntegrity;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProjectAndroidPlatformIntegrity';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/platforms/android/:platformId/integrity')
            ->desc('Update project Android platform integrity')
            ->groups(['api', 'project'])
            ->label('scope', 'platforms.write')
            ->label('event', 'platforms.[platformId].update')
            ->label('audits.event', 'project.platform.update')
            ->label('audits.resource', 'project.platform/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'platforms',
                name: 'updateAndroidPlatformIntegrity',
                description: <<<EOT
                Set the Google Cloud service account that decodes Play Integrity tokens for this Android app. The app requests a Play Integrity token, exchanges it for an integrity token, and sends that with each request. A token passes when Google Play recognizes the app, the device meets device integrity and, when the platform lists certificate fingerprints, the app is signed with one of them. The integrity policy decides whether requests without one are rejected. Pass a null service account to remove it.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PLATFORM_ANDROID,
                    )
                ]
            ))
            ->param('platformId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Platform ID.', false, ['dbForPlatform'])
            ->param('serviceAccountJSON', null, new Nullable(new Text(8192, requireNonBlank: true)), 'JSON key of a Google Cloud service account in the project linked to the app in Play Console. Pass null to remove it. Max length: 8192 chars.')
            ->inject('response')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $platformId,
        ?string $serviceAccountJSON,
        Response $response,
        QueueEvent $queueForEvents,
        Database $dbForPlatform,
        Authorization $authorization,
        Document $project,
    ) {
        $platform = $authorization->skip(fn () => $dbForPlatform->getDocument('platforms', $platformId));

        if ($platform->isEmpty() || $platform->getAttribute('projectInternalId', '') !== $project->getSequence()) {
            throw new Exception(Exception::PLATFORM_NOT_FOUND);
        }

        if (Platform::mapDeprecatedType($platform->getAttribute('type', '')) !== Platform::TYPE_ANDROID) {
            throw new Exception(Exception::PLATFORM_METHOD_UNSUPPORTED);
        }

        if ($serviceAccountJSON !== null) {
            try {
                new PlayIntegrity($serviceAccountJSON);
            } catch (\InvalidArgumentException $e) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is invalid: ' . $e->getMessage());
            }
        }

        $integrity = $serviceAccountJSON === null ? [] : [
            'provider' => Provider::PlayIntegrity->value,
            'secret' => $serviceAccountJSON,
        ];

        $platform = $authorization->skip(fn () => $dbForPlatform->updateDocument('platforms', $platform->getId(), new Document([
            'integrity' => $integrity,
        ])));

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response->dynamic($platform, Response::MODEL_PLATFORM_ANDROID);
    }
}
