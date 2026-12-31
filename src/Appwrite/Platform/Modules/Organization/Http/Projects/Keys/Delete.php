<?php

namespace Appwrite\Platform\Modules\Organization\Http\Projects\Keys;

use Appwrite\Auth\Key;
use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Scope\HTTP;

class Delete extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'deleteProjectKey';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/organization/projects/:projectId/keys/:keyId')
            ->desc('Delete project key')
            ->groups(['api', 'organization'])
            ->label('scope', [self::SCOPE_WRITE, 'keys.write'])
            ->label('event', 'keys.[keyId].delete')
            ->label('audits.event', 'project.key.delete')
            ->label('audits.resource', 'project.key/{request.keyId}')
            ->label('sdk', new Method(
                namespace: 'organization',
                group: 'keys',
                name: 'deleteProjectKey',
                description: <<<EOT
                Delete a project key by its unique ID. Once deleted, the key can no longer be used to authenticate API calls.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY, AuthType::ORGANIZATION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_NOCONTENT,
                        model: Response::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE
            ))
            ->param('projectId', '', new UID(), 'Project unique ID.')
            ->param('keyId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Key ID.', false, ['dbForPlatform'])
            ->inject('response')
            ->inject('dbForPlatform')
            ->inject('queueForEvents')
            ->inject('team')
            ->inject('authorization')
            ->inject('apiKey')
            ->inject('auditContext')
            ->callback($this->action(...));
    }

    public function action(
        string $projectId,
        string $keyId,
        Response $response,
        Database $dbForPlatform,
        Event $queueForEvents,
        Document $team,
        Authorization $authorization,
        ?Key $apiKey,
        AuditContext $auditContext,
    ) {
        $project = $this->getProject($projectId, $team, $dbForPlatform, $apiKey, self::SCOPE_WRITE);

        // The request may run through the console project; events and audits belong to the resolved project
        $queueForEvents->setProject($project);
        $auditContext->project = $project;
        $key = $authorization->skip(fn () => $dbForPlatform->getDocument('keys', $keyId));

        if ($key->isEmpty() || $key->getAttribute('resourceType', '') !== 'projects' || $key->getAttribute('resourceInternalId', '') !== $project->getSequence()) {
            // The cached project may still list a key deleted before
            $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

            throw new Exception(Exception::KEY_NOT_FOUND);
        }

        $deleted = $authorization->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $key, $project) {
            $deleted = $dbForPlatform->deleteDocument('keys', $key->getId());

            // The cached project lists the key
            $dbForPlatform->silent(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

            return $deleted;
        }));

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        // Deleted before, and found only in the cache
        if (!$deleted) {
            $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('keys', $key->getId()));

            throw new Exception(Exception::KEY_NOT_FOUND);
        }

        $queueForEvents->setParam('keyId', $key->getId());

        $response->noContent();
    }
}
