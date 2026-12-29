<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Platforms\Android;

use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\Network\Validator\Fingerprint;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Response;
use Utopia\Abuse\PlayIntegrity;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createProjectAndroidPlatform';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/platforms/android')
            ->desc('Create project Android platform')
            ->groups(['api', 'project'])
            ->label('scope', 'platforms.write')
            ->label('event', 'platforms.[platformId].create')
            ->label('limits', ['platforms'])
            ->label('audits.event', 'project.platform.create')
            ->label('audits.resource', 'project.platform/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'platforms',
                name: 'createAndroidPlatform',
                description: <<<EOT
                Create a new Android platform for your project. Use this endpoint to register a new Android platform where your users will run your application which will interact with the Appwrite API.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_PLATFORM_ANDROID,
                    )
                ],
            ))
            ->param('platformId', '', fn (Database $dbForPlatform) => new CustomId(false, $dbForPlatform->getMaxUidLength()), 'Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.', false, ['dbForPlatform'])
            ->param('name', null, new Text(128, requireNonBlank: true), 'Platform name. Max length: 128 chars.')
            ->param('applicationId', '', new Text(256, requireNonBlank: true), 'Android application ID. Max length: 256 chars.')
            ->param('fingerprints', [], new ArrayList(new Fingerprint(), APP_LIMIT_ARRAY_PARAMS_SIZE), 'SHA-256 fingerprints of the certificates your app is signed with, such as "14:6D:E9:...:2B:6A". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`.', optional: true)
            ->param('serviceAccountJSON', null, new Nullable(new Text(8192)), 'JSON key of a Google Cloud service account in the project linked to the app in Play Console. Turns on Play Integrity, so the app can get integrity tokens. Max length: 8192 chars.', optional: true)
            ->param('googleProjectNumber', null, new Nullable(new Text(32)), 'Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens.', optional: true)
            ->param('deviceIntegrity', null, new Nullable(new WhiteList([PlayIntegrity::DEVICE_NONE, PlayIntegrity::DEVICE_BASIC, PlayIntegrity::DEVICE_DEVICE, PlayIntegrity::DEVICE_STRONG], true)), 'Device level Play Integrity must report: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass.', optional: true, enum: new Enum(name: 'PlayIntegrityDevice'))
            ->param('allowUnrecognizedVersion', null, new Nullable(new Boolean()), 'Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false.', optional: true)
            ->inject('response')
            ->inject('queueForEvents')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $platformId,
        string $name,
        string $applicationId,
        array $fingerprints,
        ?string $serviceAccountJSON,
        ?string $googleProjectNumber,
        ?string $deviceIntegrity,
        ?bool $allowUnrecognizedVersion,
        Response $response,
        QueueEvent $queueForEvents,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
    ) {
        $integrity = null;
        if ($serviceAccountJSON !== null) {
            try {
                new PlayIntegrity($serviceAccountJSON);
            } catch (\InvalidArgumentException $e) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is invalid: ' . $e->getMessage());
            }

            if (!\ctype_digit($googleProjectNumber ?? '')) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "googleProjectNumber" must be the Google Cloud project number, digits only.');
            }

            $integrity = [
                'provider' => Provider::PlayIntegrity->value,
                'secret' => $serviceAccountJSON,
                'googleProjectNumber' => $googleProjectNumber,
                'deviceIntegrity' => $deviceIntegrity ?? PlayIntegrity::DEVICE_NONE,
                'allowUnrecognizedVersion' => $allowUnrecognizedVersion ?? false,
            ];
        } elseif ($googleProjectNumber !== null || $deviceIntegrity !== null || $allowUnrecognizedVersion !== null) {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is required to set up Play Integrity.');
        }

        $platformId = ($platformId == 'unique()') ? Id::unique() : $platformId;

        $platform = new Document([
            '$id' => $platformId,
            '$permissions' => [],
            'projectInternalId' => $project->getSequence(),
            'projectId' => $project->getId(),
            'type' => Platform::TYPE_ANDROID,
            'name' => $name,
            'key' => $applicationId,
            'hostname' => '',
            'fingerprints' => \array_values(\array_unique(\array_map(\strtoupper(...), $fingerprints))),
            'integrity' => $integrity,
        ]);

        try {
            $platform = $authorization->skip(fn () => $dbForPlatform->createDocument('platforms', $platform));
        } catch (DuplicateException) {
            throw new Exception(Exception::PLATFORM_ALREADY_EXISTS);
        }

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response
            ->setStatusCode(Response::STATUS_CODE_CREATED)
            ->dynamic($platform, Response::MODEL_PLATFORM_ANDROID);
    }
}
