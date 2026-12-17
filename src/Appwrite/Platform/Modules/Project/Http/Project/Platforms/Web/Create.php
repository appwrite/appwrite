<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Platforms\Web;

use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\Network\Platform;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Id;
use Utopia\Database\Validator\Authorization;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Hostname;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

/**
 * WARNING: This kind of platform has most complex action, because it holds backwards compatibility too.
 * If possible, refer to any other type of platform for APIs, for more simpler endpoint.
 */
class Create extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'createProjectWebPlatform';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/project/platforms/web')
            ->httpAlias('/v1/projects/:projectId/platforms')
            ->desc('Create project web platform')
            ->groups(['api', 'project'])
            ->label('scope', 'platforms.write')
            ->label('event', 'platforms.[platformId].create')
            ->label('limits', ['platforms'])
            ->label('audits.event', 'project.platform.create')
            ->label('audits.resource', 'project.platform/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'platforms',
                name: 'createWebPlatform',
                description: <<<EOT
                Create a new web platform for your project. Use this endpoint to register a new platform where your users will run your application which will interact with the Appwrite API.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_CREATED,
                        model: Response::MODEL_PLATFORM_WEB,
                    )
                ],
            ))
            ->param('platformId', '', fn (Database $dbForPlatform) => new CustomId(false, $dbForPlatform->getMaxUidLength()), 'Platform ID. Custom IDs must be unique across projects on the same Appwrite instance. To generate an ID, use `ID.unique()` in an SDK or pass `unique()` in a REST request. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can\'t start with a special char. Max length is 36 chars.', false, ['dbForPlatform'])
            ->param('name', null, new Text(128, requireNonBlank: true), 'Platform name. Max length: 128 chars.')
            ->param('hostname', '', new Hostname(), 'Platform web hostname. Max length: 256 chars.', optional: true, example: 'app.example.com') // Optional for backwards compatibility
            ->param('key', '', new Text(256, requireNonBlank: true), 'Deprecated: Package name for Android or bundle ID for iOS or macOS. Max length: 256 chars.', optional: true, deprecated: true) // Exists for backwards compatibility
            ->param('type', '', new Text(256, requireNonBlank: true), 'Deprecated: Platform type. Max length: 256 chars.', optional: true, deprecated: true) // Exists for backwards compatibility
            ->inject('request')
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
        string $hostname,
        ?string $key, // For backwards compatibility
        ?string $type, // For backwards compatibility
        Request $request,
        Response $response,
        QueueEvent $queueForEvents,
        Document $project,
        Database $dbForPlatform,
        Authorization $authorization,
    ) {
        $key = $key ?? ''; // App platform attribute, backwards compatibility
        $type = $type ?? ''; // App platform attribute, backwards compatibility

        // Backwards compatibility
        // Used to have: type, name, key, hostname
        if (!empty($type)) {
            // Validate deprecated type, and rename to new type
            $deprecatedTypeMapping = [
                // Web
                'web' => Platform::TYPE_WEB,
                'flutter-web' => Platform::TYPE_WEB,
                'unity' => Platform::TYPE_WEB, // Was not officially supported anyway

                // Apple
                'flutter-macos' => Platform::TYPE_APPLE,
                'flutter-ios' => Platform::TYPE_APPLE,
                'react-native-ios' => Platform::TYPE_APPLE,
                'apple-ios' => Platform::TYPE_APPLE,
                'apple-macos' => Platform::TYPE_APPLE,
                'apple-watchos' => Platform::TYPE_APPLE,
                'apple-tvos' => Platform::TYPE_APPLE,

                // Android
                'flutter-android' => Platform::TYPE_ANDROID,
                'android' => Platform::TYPE_ANDROID,
                'react-native-android' => Platform::TYPE_ANDROID,

                'flutter-linux' => Platform::TYPE_LINUX,
                'flutter-windows' => Platform::TYPE_WINDOWS,
            ];

            $typeValidator = new WhiteList(\array_keys($deprecatedTypeMapping));
            if (!$typeValidator->isValid($request->getParam('type', ''))) {
                throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Param "type" is invalid: ' . $typeValidator->getDescription());
            }

            $type = $deprecatedTypeMapping[$request->getParam('type', '')] ?? '';
        }

        if (!empty($key)) {
            // Validate deprecated app id (key)
            $keyValidator = new Text(256, requireNonBlank: true);
            if (!$keyValidator->isValid($key)) {
                throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Param "key" is invalid: ' . $keyValidator->getDescription());
            }
        }

        if ($hostname !== '') {
            $hostnameValidator = new Text(253, requireNonBlank: true);
            if (!$hostnameValidator->isValid($hostname)) {
                throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Param "hostname" is invalid: ' . $hostnameValidator->getDescription());
            }
        }

        if (empty($key) && empty($type)) {
            // Modern request, validate hostname
            if (empty($hostname)) {
                throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "hostname" is not optional.');
            }
        }

        $platformId = ($platformId == 'unique()') ? Id::unique() : $platformId;

        $platform = new Document([
            '$id' => $platformId,
            '$permissions' => [],
            'projectInternalId' => $project->getSequence(),
            'projectId' => $project->getId(),
            'type' => $type ?: Platform::TYPE_WEB, // Preserve type for backwards compatibility
            'name' => $name,
            'key' => $key,
            'hostname' => $hostname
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
            ->dynamic($platform, Response::MODEL_PLATFORM_WEB);
    }
}
