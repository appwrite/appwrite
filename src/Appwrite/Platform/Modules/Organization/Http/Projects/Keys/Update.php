<?php

namespace Appwrite\Platform\Modules\Organization\Http\Projects\Keys;

use Appwrite\Auth\Key;
use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event as QueueEvent;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\Datetime;
use Utopia\Database\Validator\UID;
use Utopia\Platform\Enum;
use Utopia\Platform\Scope\HTTP;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Update extends Action
{
    use HTTP;

    public static function getName()
    {
        return 'updateProjectKey';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(Action::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/organization/projects/:projectId/keys/:keyId')
            ->desc('Update project key')
            ->groups(['api', 'organization'])
            ->label('scope', [self::SCOPE_WRITE, 'keys.write'])
            ->label('event', 'keys.[keyId].update')
            ->label('audits.event', 'project.key.update')
            ->label('audits.resource', 'project.key/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'organization',
                group: 'keys',
                name: 'updateProjectKey',
                description: <<<EOT
                Update a project key by its unique ID. Use this endpoint to update the name, scopes, or expiration time of an API key.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY, AuthType::ORGANIZATION],
                responses: [
                    new SDKResponse(
                        code: Response::STATUS_CODE_OK,
                        model: Response::MODEL_KEY,
                    )
                ]
            ))
            ->param('projectId', '', new UID(), 'Project unique ID.')
            ->param('keyId', '', fn (Database $dbForPlatform) => new UID($dbForPlatform->getMaxUidLength()), 'Key ID.', false, ['dbForPlatform'])
            ->param('name', null, new Text(128), 'Key name. Max length: 128 chars.')
            ->param('scopes', [], new ArrayList(new WhiteList(array_keys(Config::getParam('projectScopes')), true), APP_LIMIT_ARRAY_SCOPES_SIZE), 'Key scopes list. Maximum of ' . APP_LIMIT_ARRAY_SCOPES_SIZE . ' scopes are allowed.', optional: false, example: '["users.read"]', enum: new Enum(name: 'ProjectKeyScopes'))
            ->param('expire', null, new Nullable(new Datetime()), 'Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format. Use null for unlimited expiration.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the key.', true)
            ->inject('response')
            ->inject('queueForEvents')
            ->inject('dbForPlatform')
            ->inject('team')
            ->inject('authorization')
            ->inject('apiKey')
            ->inject('bearer')
            ->inject('auditContext')
            ->inject('request')
            ->callback($this->action(...));
    }

    public function action(
        string $projectId,
        string $keyId,
        string $name,
        array $scopes,
        ?string $expire,
        ?string $description,
        Response $response,
        QueueEvent $queueForEvents,
        Database $dbForPlatform,
        Document $team,
        Authorization $authorization,
        ?Key $apiKey,
        ?object $bearer,
        AuditContext $auditContext,
        Request $request,
    ) {
        // A JWT stands in for its session for a few minutes; a key it left behind would outlive it
        if ($request->getHeaderLine('x-appwrite-jwt', '') !== '') {
            throw new Exception(Exception::KEY_CREATION_DENIED);
        }

        // A key hands out no more than it holds: no broader scopes and no later expiry
        if ($apiKey !== null && !$apiKey->mayCreate(API_KEY_STANDARD, $scopes, $expire)) {
            throw new Exception(Exception::KEY_CREATION_DENIED);
        }

        // A key made through an OAuth2 token reaches no further than the grant behind it
        if ($bearer !== null && !$bearer->mayCreate($apiKey?->getScopes() ?? [], $scopes, $expire)) {
            throw new Exception(Exception::KEY_CREATION_DENIED, 'An OAuth2 token can only give a key scopes it holds and an expiry no later than its grant\'s.');
        }

        $project = $this->getProject($projectId, $team, $dbForPlatform, $apiKey, self::SCOPE_WRITE);

        // The request may run through the console project; events and audits belong to the resolved project
        $queueForEvents->setProject($project);
        $auditContext->project = $project;

        $updates = new Document([
            'name' => $name,
            'scopes' => $scopes,
            'expire' => $expire,
        ]);

        if (!\is_null($description)) {
            $updates->setAttribute('description', $description);
        }

        try {
            // Locked, so the key cannot be given more between the check and the write
            $key = $authorization->skip(fn () => $dbForPlatform->withTransaction(function () use ($dbForPlatform, $project, $apiKey, $bearer, $keyId, $updates) {
                $key = $dbForPlatform->getDocument('keys', $keyId, forUpdate: true);

                if ($key->isEmpty() || $key->getAttribute('resourceType', '') !== 'projects' || $key->getAttribute('resourceInternalId', '') !== $project->getSequence()) {
                    throw new Exception(Exception::KEY_NOT_FOUND);
                }

                // A key can change another key only if its own grant covers it
                if ($apiKey !== null && !$apiKey->mayCreate(API_KEY_STANDARD, $key->getAttribute('scopes', []), $key->getAttribute('expire'))) {
                    throw new Exception(Exception::KEY_CREATION_DENIED);
                }

                // An OAuth2 token can change a key only if its grant covers it
                if ($bearer !== null && !$bearer->mayCreate($apiKey?->getScopes() ?? [], $key->getAttribute('scopes', []), $key->getAttribute('expire'))) {
                    throw new Exception(Exception::KEY_CREATION_DENIED, 'An OAuth2 token can only change a key its grant covers.');
                }

                $key = $dbForPlatform->updateDocument('keys', $key->getId(), $updates);

                // The cached project lists the key
                $dbForPlatform->silent(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

                return $key;
            }));
        } catch (Duplicate) {
            throw new Exception(Exception::KEY_ALREADY_EXISTS);
        }

        $authorization->skip(fn () => $dbForPlatform->purgeCachedDocument('projects', $project->getId()));

        $queueForEvents->setParam('keyId', $key->getId());

        $response->dynamic($key, Response::MODEL_KEY);
    }
}
