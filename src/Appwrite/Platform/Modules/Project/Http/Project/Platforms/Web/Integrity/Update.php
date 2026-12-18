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
                Set the provider that proves requests come from this web app: Appwrite's proof-of-work challenge, or a captcha. The app answers the challenge or solves the captcha, exchanges it for an integrity token, and sends that with each request. The integrity policy decides whether requests without one are rejected. New web platforms have no provider, so they cannot get a token until one is set; pass null to remove it again.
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
            ->param('provider', '', new Nullable(new WhiteList([Provider::ProofOfWork->value, Provider::Turnstile->value, Provider::ReCaptcha->value], true)), 'Integrity provider. Can be one of: proof-of-work, turnstile, recaptcha, or null to remove it.', enum: new Enum(name: 'WebIntegrityProvider'))
            ->param('secret', '', new Text(512), 'Secret key of the captcha site, from the Cloudflare or Google dashboard. Required with turnstile and recaptcha. Max length: 512 chars.', optional: true)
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

        $integrity = match ($provider) {
            null => [],
            Provider::ProofOfWork->value => ['provider' => $provider],
            default => ['provider' => $provider, 'secret' => $secret],
        };

        if (($integrity['secret'] ?? null) === '') {
            throw new Exception(Exception::GENERAL_ARGUMENT_INVALID, 'Param "secret" is required with a captcha provider.');
        }

        $platform = $authorization->skip(fn () => $dbForPlatform->updateDocument('platforms', $platform->getId(), new Document([
            'integrity' => $integrity,
        ])));

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('platformId', $platform->getId());

        $response->dynamic($platform, Response::MODEL_PLATFORM_WEB);
    }
}
