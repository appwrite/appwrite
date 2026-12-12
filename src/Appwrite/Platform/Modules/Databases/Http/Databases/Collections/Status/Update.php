<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Status;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Action as CollectionAction;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response as UtopiaResponse;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\System\System;

class Update extends CollectionAction
{
    public static function getName(): string
    {
        return 'updateCollectionStatus';
    }

    protected function getResponseModel(): string
    {
        return UtopiaResponse::MODEL_COLLECTION;
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PATCH)
            ->setHttpPath('/v1/databases/:databaseId/collections/:collectionId/status')
            ->desc('Update collection status')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'collections.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].collections.[collectionId].update')
            ->label('audits.event', 'collection.update')
            ->label('audits.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('usage.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('sdk', new Method(
                namespace: 'databases',
                group: $this->getSDKGroup(),
                name: self::getName(),
                description: <<<EOT
                Restore a soft-deleted collection within its deletion grace period. Clears the pending deletion timestamp so the collection and its data become accessible again.
                EOT,
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: SwooleResponse::STATUS_CODE_OK,
                        model: $this->getResponseModel(),
                    )
                ],
                contentType: ContentType::JSON,
                deprecated: new Deprecated(
                    since: '1.8.0',
                    replaceWith: 'tablesDB.updateTableStatus',
                ),
            ))
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('collectionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Collection ID.', false, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('queueForEvents')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, string $collectionId, UtopiaResponse $response, Database $dbForProject, callable $getDatabasesDB, Event $queueForEvents, Authorization $authorization): void
    {
        $database = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));
        if ($database->isEmpty() || $this->isDatabaseTypeMismatch($database)) {
            throw new Exception(Exception::DATABASE_NOT_FOUND, params: [$databaseId]);
        }

        $databaseKey = 'database_' . $database->getSequence();
        $collection = $dbForProject->getDocument($databaseKey, $collectionId);
        if ($collection->isEmpty()) {
            throw new Exception($this->getNotFoundException(), params: [$collectionId]);
        }

        if (!$this->isCollectionDeleted($collection)) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST, ucfirst($this->getContext()) . ' is not deleted.');
        }

        $graceEnv = System::getEnv('_APP_DATABASE_DELETE_GRACE_PERIOD', (string) DATABASE_COLLECTION_DELETE_GRACE_PERIOD);
        $gracePeriod = \max(0, (int) ($graceEnv !== '' ? $graceEnv : DATABASE_COLLECTION_DELETE_GRACE_PERIOD));
        $deletedAtTimestamp = \strtotime((string) $collection->getAttribute('deletedAt'));
        if ($deletedAtTimestamp === false || ($deletedAtTimestamp + $gracePeriod) <= \time()) {
            throw new Exception($this->getNotFoundException(), params: [$collectionId]);
        }

        $collection = $dbForProject->updateDocument(
            $databaseKey,
            $collectionId,
            new Document(['deletedAt' => null]),
        );

        $dbForProject->purgeCachedDocument($databaseKey, $collectionId);
        $this->purgeListCache($dbForProject, $database, $collectionId);

        $dbForDatabases = $getDatabasesDB($database, $collection);
        $dbForDatabases->purgeCachedCollection($databaseKey . '_collection_' . $collection->getSequence());

        $queueForEvents
            ->setContext('database', $database)
            ->setParam('databaseId', $databaseId)
            ->setParam($this->getEventsParamKey(), $collection->getId());

        $this->addRowBytesInfo($collection, $dbForProject);

        $response->dynamic($collection, $this->getResponseModel());
    }
}
