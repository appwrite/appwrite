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
use Appwrite\Utopia\Response;
use Utopia\Abuse\PlayIntegrity;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProjectAndroidPlatform';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/project/platforms/android/:platformId')
            ->desc('Update project Android platform')
            ->groups(['api', 'project'])
            ->label('scope', 'platforms.write')
            ->label('event', 'platforms.[platformId].update')
            ->label('audits.event', 'project.platform.update')
            ->label('audits.resource', 'project.platform/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'platforms',
                name: 'updateAndroidPlatform',
                description: <<<EOT
                Update an Android platform by its unique ID. Use this endpoint to update the platform's name, application ID, signing certificate fingerprints or Play Integrity settings.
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
            ->param('name', null, new Text(128, requireNonBlank: true), 'Platform name. Max length: 128 chars.')
            ->param('applicationId', '', new Text(256, requireNonBlank: true), 'Android application ID. Max length: 256 chars.')
            ->param('fingerprints', null, new Nullable(new ArrayList(new Fingerprint(), APP_LIMIT_ARRAY_PARAMS_SIZE)), 'SHA-256 fingerprints of the certificates your app is signed with, such as "14:6D:E9:...:2B:6A". Passkeys created in the app are accepted when its signature matches one. Find them under App signing in Play Console, or with `./gradlew signingReport`. Omit to keep the current list, or pass an empty array to clear it.', optional: true)
            ->param('serviceAccountJSON', null, new Nullable(new Text(8192, 0)), 'JSON key of a Google Cloud service account in the project linked to the app in Play Console. Turns on Play Integrity, so the app can get integrity tokens. Omit to keep the current one, or pass an empty string to turn Play Integrity off. Max length: 8192 chars.', optional: true)
            ->param('googleProjectNumber', null, new Nullable(new Text(32)), 'Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens. Omit to keep the current one.', optional: true)
            ->param('deviceIntegrity', null, new Nullable(new WhiteList([PlayIntegrity::DEVICE_NONE, PlayIntegrity::DEVICE_BASIC, PlayIntegrity::DEVICE_DEVICE, PlayIntegrity::DEVICE_STRONG], true)), 'Device level Play Integrity must report: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass. Omit to keep the current one.', optional: true, enum: new Enum(name: 'PlayIntegrityDevice'))
            ->param('allowUnrecognizedVersion', null, new Nullable(new Boolean()), 'Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false. Omit to keep the current one.', optional: true)
            ->inject('response')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $platformId,
        string $name,
        string $applicationId,
        ?array $fingerprints,
        ?string $serviceAccountJSON,
        ?string $googleProjectNumber,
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

        if ($platform->getAttribute('type', '') !== Platform::TYPE_ANDROID) {
            throw new Exception(Exception::PLATFORM_METHOD_UNSUPPORTED);
        }

        $updates = new Document([
            'name' => $name,
            'key' => $applicationId,
        ]);
        if ($fingerprints !== null) {
            $updates->setAttribute('fingerprints', \array_values(\array_unique(\array_map(\strtoupper(...), $fingerprints))));
        }

        $integrity = $platform->getAttribute('integrity') ?? [];
        if ($serviceAccountJSON === '') {
            $updates->setAttribute('integrity', []);
        } elseif ($serviceAccountJSON !== null || $googleProjectNumber !== null || $deviceIntegrity !== null || $allowUnrecognizedVersion !== null) {
            if ($serviceAccountJSON !== null) {
                try {
                    new PlayIntegrity($serviceAccountJSON);
                } catch (\InvalidArgumentException $e) {
                    throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is invalid: ' . $e->getMessage());
                }
            } elseif (empty($integrity['secret'])) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "serviceAccountJSON" is required to set up Play Integrity.');
            }

            $googleProjectNumber ??= $integrity['googleProjectNumber'] ?? '';
            if (!\ctype_digit($googleProjectNumber)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "googleProjectNumber" must be the Google Cloud project number, digits only.');
            }

            $updates->setAttribute('integrity', [
                'provider' => Provider::PlayIntegrity->value,
                'secret' => $serviceAccountJSON ?? $integrity['secret'],
                'googleProjectNumber' => $googleProjectNumber,
                'deviceIntegrity' => $deviceIntegrity ?? $integrity['deviceIntegrity'] ?? PlayIntegrity::DEVICE_NONE,
                'allowUnrecognizedVersion' => $allowUnrecognizedVersion ?? $integrity['allowUnrecognizedVersion'] ?? false,
            ]);
        }

        try {
            $platform = $authorization->skip(fn () => $dbForPlatform->updateDocument('platforms', $platform->getId(), $updates));
        } catch (Duplicate) {
            throw new Exception(Exception::PLATFORM_ALREADY_EXISTS);
        }

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response->dynamic($platform, Response::MODEL_PLATFORM_ANDROID);
    }
}
