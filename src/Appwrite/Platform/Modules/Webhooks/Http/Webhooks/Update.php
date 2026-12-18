<?php

namespace Appwrite\Platform\Modules\Webhooks\Http\Webhooks;

use Appwrite\Event\Event as QueueEvent;
use Appwrite\Event\Validator\Event;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Conflict as ConflictException;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Domains\Validator\PublicDomain;
use Utopia\Platform\Action;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Boolean;
use Utopia\Validator\Multiple;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\URL;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateWebhook';
    }

    public function __construct()
    {
        $this->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/webhooks/:webhookId')
            ->httpAlias('/v1/projects/:projectId/webhooks/:webhookId')
            ->desc('Update webhook')
            ->groups(['api', 'webhooks'])
            ->label('scope', 'webhooks.write')
            ->label('event', 'webhooks.[webhookId].update')
            ->label('audits.event', 'webhooks.update')
            ->label('audits.resource', 'webhook/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'webhooks',
                group: null,
                name: 'update',
                description: <<<EOT
                Update a webhook by its unique ID. Use this endpoint to update the URL, events, or status of an existing webhook.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_WEBHOOK,
                    )
                ]
            ))
            ->param('webhookId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Webhook ID.', false, ['dbForPlatform'])
            ->param('name', null, new Text(128), 'Webhook name. Max length: 128 chars.')
            ->param('url', '', fn () => new Multiple([new URL(['http', 'https']), new PublicDomain()], Multiple::TYPE_STRING), 'Webhook URL.', example: 'https://example.com/webhook')
            ->param('events', null, new ArrayList(new Event(), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Events list. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' events are allowed.', example: '["users.*.create"]')
            ->param('enabled', null, new Nullable(new Boolean()), 'Enable or disable a webhook. By default, the current setting is kept.', true)
            ->param('tls', null, new Nullable(new Boolean()), 'Certificate verification, false for disabled or true for enabled. By default, the current setting is kept.', true)
            ->param('authUsername', null, new Nullable(new Text(255)), 'Webhook HTTP user. Max length: 255 chars. By default, the current user is kept.', true)
            ->param('authPassword', null, new Nullable(new PasswordFormat(new Text(2048))), 'Webhook HTTP password. Max length: 2048 chars. Omit to keep the current password; it is cleared when the URL changes or TLS verification is disabled.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the webhook.', true)
            ->inject('requestTimestamp')
            ->inject('response')
            ->inject('project')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(
        string $webhookId,
        string $name,
        string $url,
        array $events,
        ?bool $enabled,
        ?bool $tls,
        ?string $authUsername,
        ?string $authPassword,
        ?string $description,
        ?\DateTime $requestTimestamp,
        Response $response,
        Document $project,
        QueueEvent $queueForEvents,
        Database $dbForPlatform,
        Authorization $authorization
    ) {
        $webhook = $authorization->skip(fn () => $dbForPlatform->findOne('webhooks', [
            Query::equal('$id', [$webhookId]),
            Query::equal('projectInternalId', [$project->getSequence()]),
        ]));

        if ($webhook->isEmpty()) {
            throw new Exception(Exception::WEBHOOK_NOT_FOUND);
        }

        $enabled ??= $webhook->getAttribute('enabled', true);
        $tls ??= $webhook->getAttribute('security', false);
        $authUsername ??= $webhook->getAttribute('httpUser', '');

        $updates = new Document([
            'name' => $name,
            'events' => $events,
            'url' => $url,
            'security' => $tls,
            'httpUser' => $authUsername,
            'enabled' => $enabled,
        ]);

        // The stored password is bound to the endpoint it was set for. Keeping it across a URL change or
        // a TLS-verification downgrade would let a write-only key redirect it somewhere it can read.
        $sameEndpoint = $url === $webhook->getAttribute('url') && ($tls || !$webhook->getAttribute('security'));
        if ($authPassword !== null || !$sameEndpoint) {
            $updates->setAttribute('httpPass', $authPassword ?? '');
        }

        if ($enabled) {
            $updates->setAttribute('attempts', 0);
        }

        if (!\is_null($description)) {
            $updates->setAttribute('description', $description);
        }

        try {
            $webhook = $dbForPlatform->withRequestTimestamp($requestTimestamp, fn () => $authorization->skip(
                fn () => $dbForPlatform->updateDocument('webhooks', $webhook->getId(), $updates)
            ));
        } catch (ConflictException) {
            throw new Exception(Exception::WEBHOOK_UPDATE_CONFLICT);
        }

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('webhookId', $webhook->getId());

        $webhook->removeAttribute('signatureKey');

        $response->dynamic($webhook, Response::MODEL_WEBHOOK);
    }
}
