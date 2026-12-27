<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Attributes;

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
use Utopia\Database\Capability;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\IndexDependency as IndexDependencyValidator;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Query\Schema\ColumnType;

class Delete extends Action
{
    public static function getName(): string
    {
        return 'deleteAttribute';
    }

    protected function getResponseModel(): string|array
    {
        return UtopiaResponse::MODEL_NONE;
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_DELETE)
            ->setHttpPath('/v1/databases/:databaseId/collections/:collectionId/attributes/:key')
            ->desc('Delete attribute')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'collections.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].collections.[collectionId].attributes.[attributeId].update')
            ->label('audits.event', 'attribute.delete')
            ->label('audits.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('usage.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('sdk', new Method(
                namespace: $this->getSDKNamespace(),
                group: $this->getSDKGroup(),
                name: self::getName(),
                description: '/docs/references/databases/delete-attribute.md',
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
                    replaceWith: 'tablesDB.deleteColumn',
                ),
            ))
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('collectionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Collection ID.', false, ['dbForProject'])
            ->param('key', '', fn (Database $dbForProject) => new Key(false, $dbForProject->getMaxUidLength()), 'Attribute Key.', false, ['dbForProject'])
            ->inject('response')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('publisherForDatabase')
            ->inject('queueForEvents')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, string $collectionId, string $key, UtopiaResponse $response, Database $dbForProject, callable $getDatabasesDB, DatabasePublisher $publisherForDatabase, Event $queueForEvents, Authorization $authorization): void
    {
        $db = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));
        if ($db->isEmpty() || $this->isDatabaseTypeMismatch($db)) {
            throw new Exception(Exception::DATABASE_NOT_FOUND, params: [$databaseId]);
        }

        $dbForDatabases = $getDatabasesDB($db);

        $collection = $dbForProject->getDocument('database_' . $db->getSequence(), $collectionId);
        if ($collection->isEmpty()) {
            throw new Exception($this->getParentNotFoundException(), params: [$collectionId]);
        }

        $attribute = $dbForProject->getDocument('attributes', $db->getSequence() . '_' . $collection->getSequence() . '_' . $key);
        if ($attribute->isEmpty()) {
            throw new Exception($this->getNotFoundException(), params: [$key]);
        }

        $validator = new IndexDependencyValidator(
            $collection->getAttribute('indexes'),
            $dbForDatabases->getAdapter()->supports(Capability::IndexArrayCast),
        );

        if (!$validator->isValid($attribute)) {
            throw new Exception($this->getIndexDependencyException(), params: [$key]);
        }

        $available = $attribute->getAttribute('status') === 'available';

        if ($available) {
            $attribute->setAttribute('status', 'deleting');
            $attribute = $dbForProject->updateDocument('attributes', $attribute->getId(), new Document(['status' => 'deleting']));
        }

        // The worker only mirrors the library's index changes onto available records, so an index still
        // being built would keep the deleted column. Read after marking the column, since creating an index
        // checks the column again after storing the index, and the cached collection can lag behind both.
        $indexes = $authorization->skip(fn () => $dbForProject->find('indexes', [
            Query::equal('collectionInternalId', [$collection->getSequence()]),
            Query::equal('databaseInternalId', [$db->getSequence()]),
            Query::limit($dbForProject->getLimitForIndexes()),
        ]));

        foreach ($indexes as $index) {
            if ($index->getAttribute('status') === 'processing' && \in_array($key, $index->getAttribute('attributes', []), true)) {
                if ($available) {
                    $dbForProject->updateDocument('attributes', $attribute->getId(), new Document(['status' => 'available']));
                }

                throw new Exception($this->getIndexDependencyException(), params: [$key]);
            }
        }

        $dbForProject->purgeCachedDocument('database_' . $db->getSequence(), $collectionId);
        $dbForDatabases->purgeCachedCollection('database_' . $db->getSequence() . '_collection_' . $collection->getSequence());

        if ($attribute->getAttribute('type') === ColumnType::Relationship->value) {
            $options = $attribute->getAttribute('options');
            if ($options['twoWay']) {
                $relatedCollection = $dbForProject->getDocument('database_' . $db->getSequence(), $options['relatedCollection']);
                if ($relatedCollection->isEmpty()) {
                    throw new Exception($this->getParentNotFoundException(), params: [$options['relatedCollection']]);
                }

                $relatedAttribute = $dbForProject->getDocument('attributes', $db->getSequence() . '_' . $relatedCollection->getSequence() . '_' . $options['twoWayKey']);
                if ($relatedAttribute->isEmpty()) {
                    throw new Exception($this->getNotFoundException(), params: [$options['twoWayKey']]);
                }

                if ($relatedAttribute->getAttribute('status') === 'available') {
                    $relatedAttribute->setAttribute('status', 'deleting');
                    $dbForProject->updateDocument('attributes', $relatedAttribute->getId(), new Document(['status' => 'deleting']));
                }

                $dbForProject->purgeCachedDocument('database_' . $db->getSequence(), $options['relatedCollection']);
                $dbForDatabases->purgeCachedCollection('database_' . $db->getSequence() . '_collection_' . $relatedCollection->getSequence());
            }
        }

        $type = $attribute->getAttribute('type');
        $format = $attribute->getAttribute('format');

        $model = $this->getModel($type, $format);

        $queueForEvents
            ->setContext('database', $db)
            ->setParam('databaseId', $databaseId)
            ->setParam('collectionId', $collection->getId())
            ->setParam('tableId', $collection->getId())
            ->setParam('attributeId', $attribute->getId())
            ->setParam('columnId', $attribute->getId())
            ->setPayload($response->output($attribute, $model))
            ->setContext($this->getCollectionsEventsContext(), $collection);

        $publisherForDatabase->enqueue(new DatabaseMessage(
            project: $queueForEvents->getProject(),
            type: DATABASE_TYPE_DELETE_ATTRIBUTE,
            database: $db,
            collection: $this->isCollectionsAPI() ? null : $collection,
            document: $this->isCollectionsAPI() ? null : $attribute,
            table: $this->isCollectionsAPI() ? $collection : null,
            row: $this->isCollectionsAPI() ? $attribute : null,
            events: Event::generateEvents($queueForEvents->getEvent(), $queueForEvents->getParams()),
        ));

        $response->noContent();
    }
}
