<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases\Collections;

use Appwrite\Event\Event;
use Appwrite\Event\Message\Database as DatabaseMessage;
use Appwrite\Event\Publisher\Database as DatabasePublisher;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response as UtopiaResponse;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Validator\Boolean;

class Delete extends Action
{
    public static function getName(): string
    {
        return 'deleteCollection';
    }

    protected function getResponseModel(): string
    {
        return UtopiaResponse::MODEL_COLLECTION;
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/databases/:databaseId/collections/:collectionId')
            ->desc('Delete collection')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'collections.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].collections.[collectionId].delete')
            ->label('audits.event', 'collection.delete')
            ->label('audits.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('usage.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('sdk', new Method(
                namespace: 'databases',
                group: $this->getSDKGroup(),
                name: self::getName(),
                description: '/docs/references/databases/delete-collection.md',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: SwooleResponse::STATUS_CODE_NOCONTENT,
                        model: UtopiaResponse::MODEL_NONE,
                    )
                ],
                contentType: ContentType::NONE,
                deprecated: new Deprecated(
                    since: '1.8.0',
                    replaceWith: 'tablesDB.deleteTable',
                ),
            ))
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('collectionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Collection ID.', false, ['dbForProject'])
            ->param('force', false, new Boolean(true), 'When true, immediately purge the collection instead of waiting for the soft-delete grace period.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('publisherForDatabase')
            ->inject('queueForEvents')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, string $collectionId, bool $force, UtopiaResponse $response, Database $dbForProject, callable $getDatabasesDB, DatabasePublisher $publisherForDatabase, Event $queueForEvents, Authorization $authorization): void
    {
        $database = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));
        if ($database->isEmpty() || $this->isDatabaseTypeMismatch($database)) {
            throw new Exception(Exception::DATABASE_NOT_FOUND, params: [$databaseId]);
        }

        $collection = $dbForProject->getDocument('database_' . $database->getSequence(), $collectionId);
        if ($collection->isEmpty() || ($this->isCollectionDeleted($collection) && !$force)) {
            throw new Exception($this->getNotFoundException(), params: [$collectionId]);
        }

        $databaseKey = 'database_' . $database->getSequence();
        if ($force) {
            if (!$dbForProject->deleteDocument($databaseKey, $collectionId)) {
                $type = $this->getContext();
                throw new Exception(Exception::GENERAL_SERVER_ERROR, "Failed to remove $type from DB");
            }
        } else {
            $collection = $dbForProject->updateDocument($databaseKey, $collectionId, new Document([
                'deletedAt' => DateTime::now(),
            ]));
        }

        $dbForProject->purgeCachedDocument($databaseKey, $collectionId);
        $this->purgeListCache($dbForProject, $database, $collectionId);

        $dbForDatabases = $getDatabasesDB($database, $collection);
        $dbForDatabases->purgeCachedCollection($databaseKey . '_collection_' . $collection->getSequence());

        $queueForEvents
            ->setParam('databaseId', $databaseId)
            ->setContext('database', $database)
            ->setParam($this->getEventsParamKey(), $collection->getId())
            ->setPayload($response->output($collection, $this->getResponseModel()));

        if ($force) {
            $publisherForDatabase->enqueue(new DatabaseMessage(
                project: $queueForEvents->getProject(),
                type: DATABASE_TYPE_DELETE_COLLECTION,
                database: $database,
                collection: $this->isCollectionsAPI() ? $collection : null,
                table: $this->isCollectionsAPI() ? null : $collection,
                events: Event::generateEvents($queueForEvents->getEvent(), $queueForEvents->getParams()),
            ));
        }

        $response->noContent();
    }
}
