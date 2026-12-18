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
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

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
                Set up Play Integrity for this Android app: the Google Cloud service account that decodes its tokens and the number of the Google Cloud project it belongs to. The app prepares a standard Play Integrity request with that project number, answers an Appwrite challenge with a Play Integrity token, and sends the integrity token it gets back with each request. A token passes when Google Play recognizes the app (any version of it, if you allow unrecognized versions), the device meets the device level you ask for and, when the platform lists certificate fingerprints, the app is signed with one of them. The integrity policy decides whether requests without one are rejected. Settings left out keep their stored values. Pass a null service account to remove Play Integrity.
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
            ->param('serviceAccountJSON', '', new Nullable(new Text(8192)), 'JSON key of a Google Cloud service account in the project linked to the app in Play Console. Leave it out to keep the stored one, or pass null to remove Play Integrity. Max length: 8192 chars.', true)
            ->param('cloudProjectNumber', null, new Nullable(new Text(32)), 'Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens. Leave it out to keep the stored one.', true)
            ->param('deviceIntegrity', null, new Nullable(new WhiteList([PlayIntegrity::DEVICE_NONE, PlayIntegrity::DEVICE_BASIC, PlayIntegrity::DEVICE_DEVICE, PlayIntegrity::DEVICE_STRONG], true)), 'Device level a request must meet: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass.', true, enum: new Enum(name: 'PlayIntegrityDevice'))
            ->param('allowUnrecognizedVersion', null, new Nullable(new Boolean()), 'Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false.', true)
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
        ?string $cloudProjectNumber,
        ?string $deviceIntegrity,
        ?bool $allowUnrecognizedVersion,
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

        $current = $platform->getAttribute('integrity') ?? [];

        if ($serviceAccountJSON === '') {
            $serviceAccountJSON = $current['secret'] ?? null;
            if ($serviceAccountJSON === null) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is required: no service account is stored for this platform yet.');
            }
        } elseif ($serviceAccountJSON !== null) {
            try {
                new PlayIntegrity($serviceAccountJSON);
            } catch (\InvalidArgumentException $e) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is invalid: ' . $e->getMessage());
            }
        }

        $cloudProjectNumber ??= $current['cloudProjectNumber'] ?? '';
        $deviceIntegrity ??= $current['deviceIntegrity'] ?? PlayIntegrity::DEVICE_NONE;
        $allowUnrecognizedVersion ??= $current['allowUnrecognizedVersion'] ?? false;

        if ($serviceAccountJSON !== null && !\ctype_digit($cloudProjectNumber)) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "cloudProjectNumber" must be the Google Cloud project number, digits only.');
        }

        $integrity = $serviceAccountJSON === null ? [] : [
            'provider' => Provider::PlayIntegrity->value,
            'secret' => $serviceAccountJSON,
            'cloudProjectNumber' => $cloudProjectNumber,
            'deviceIntegrity' => $deviceIntegrity,
            'allowUnrecognizedVersion' => $allowUnrecognizedVersion,
        ];

        $platform = $authorization->skip(fn () => $dbForPlatform->updateDocument('platforms', $platform->getId(), new Document([
            'integrity' => $integrity,
        ])));

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response->dynamic($platform, Response::MODEL_PLATFORM_ANDROID);
    }
}
