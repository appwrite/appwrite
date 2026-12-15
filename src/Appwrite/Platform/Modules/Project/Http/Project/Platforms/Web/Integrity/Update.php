<?php

namespace Appwrite\Platform\Modules\Project\Http\Project\Platforms\Web\Integrity;

use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\Integrity\Provider;
use Appwrite\Network\Platform;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProjectWebPlatformIntegrity';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/project/platforms/web/:platformId/integrity')
            ->desc('Update project web platform integrity')
            ->groups(['api', 'project'])
            ->label('scope', 'platforms.write')
            ->label('event', 'platforms.[platformId].update')
            ->label('audits.event', 'project.platform.update')
            ->label('audits.resource', 'project.platform/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'project',
                group: 'platforms',
                name: 'updateWebPlatformIntegrity',
                description: <<<EOT
                Set the captcha provider that proves requests come from this web app. The app solves a captcha, exchanges its token for an integrity token, and sends that with each request. The integrity policy decides whether requests without one are rejected. Pass a null provider to remove it.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_PLATFORM_WEB,
                    )
                ]
            ))
            ->param('platformId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Platform ID.', false, ['dbForPlatform'])
            ->param('provider', null, new Nullable(new WhiteList([Provider::Turnstile->value, Provider::ReCaptcha->value], true)), 'Captcha provider. Can be one of: turnstile, recaptcha. Pass null to remove it.', enum: new Enum(name: 'WebIntegrityProvider'))
            ->param('secret', '', new Text(512), 'Secret key of the captcha site, from the Cloudflare or Google dashboard. Required with a provider. Max length: 512 chars.', optional: true)
            ->inject('response')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->inject('project')
            ->callback($this->action(...));
    }

    public function action(
        string $platformId,
        ?string $provider,
        string $secret,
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

        if (Platform::mapDeprecatedType($platform->getAttribute('type', '')) !== Platform::TYPE_WEB) {
            throw new Exception(Exception::PLATFORM_METHOD_UNSUPPORTED);
        }

        if ($provider !== null && $secret === '') {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "secret" is required with a provider.');
        }

        $integrity = $provider === null ? [] : [
            'provider' => $provider,
            'secret' => $secret,
        ];

        $platform = $authorization->skip(fn () => $dbForPlatform->updateDocument('platforms', $platform->getId(), new Document([
            'integrity' => $integrity,
        ])));

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response->dynamic($platform, Response::MODEL_PLATFORM_WEB);
    }
}
