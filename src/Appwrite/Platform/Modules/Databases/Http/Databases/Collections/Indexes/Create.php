<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Indexes;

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
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate as DuplicateException;
use Utopia\Database\Exception\Relationship as RelationshipException;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Relationship;
use Utopia\Database\RelationshipSide;
use Utopia\Database\RelationshipType;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\IndexDefinition as IndexValidator;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Platform\Enum;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Integer;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

class Create extends Action
{
    public static function getName(): string
    {
        return 'createIndex';
    }

    protected function getResponseModel(): string
    {
        return UtopiaResponse::MODEL_INDEX;
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_POST)
            ->setHttpPath('/v1/databases/:databaseId/collections/:collectionId/indexes')
            ->desc('Create index')
            ->groups(['api', 'database'])
            ->label('event', 'databases.[databaseId].collections.[collectionId].indexes.[indexId].create')
            ->label('scope', 'collections.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('audits.event', 'index.create')
            ->label('audits.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('usage.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('sdk', new Method(
                namespace: $this->getSDKNamespace(),
                group: $this->getSDKGroup(),
                name: self::getName(),
                description: '/docs/references/databases/create-index.md',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: SwooleResponse::STATUS_CODE_ACCEPTED,
                        model: $this->getResponseModel(),
                    )
                ],
                contentType: ContentType::JSON,
                deprecated: new Deprecated(
                    since: '1.8.0',
                    replaceWith: 'tablesDB.createIndex',
                ),
            ))
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('collectionId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Collection ID. You can create a new collection using the Database service [server integration](https://appwrite.io/docs/server/databases#databasesCreateCollection).', false, ['dbForProject'])
            ->param('key', null, fn (Database $dbForProject) => new Key(false, $dbForProject->getMaxUidLength()), 'Index Key.', false, ['dbForProject'])
            ->param('type', null, new WhiteList([IndexType::Key->value, IndexType::Fulltext->value, IndexType::Unique->value, IndexType::Spatial->value, IndexType::Trigram->value]), 'Index type.', enum: new Enum(name: 'DatabasesIndexType'))
            ->param('attributes', null, fn (Database $dbForProject) => new ArrayList(new Key(true, $dbForProject->getMaxUidLength()), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Array of attributes to index. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' attributes are allowed, each 32 characters long.', false, ['dbForProject'], example: '["username"]')
            ->param('orders', [], new ArrayList(new WhiteList(['ASC', 'DESC'], false, ColumnType::String->value), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Array of index orders. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE . ' orders are allowed.', true, enum: new Enum(name: 'OrderBy'))
            ->param('lengths', [], new ArrayList(new Nullable(new Integer()), APP_LIMIT_ARRAY_PARAMS_SIZE), 'Length of index. Maximum of ' . APP_LIMIT_ARRAY_PARAMS_SIZE, optional: true)
            ->param('description', '', new Text(1024, 0), 'Optional description for the index.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('publisherForDatabase')
            ->inject('queueForEvents')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, string $collectionId, string $key, string $type, array $attributes, array $orders, array $lengths, string $description, UtopiaResponse $response, Database $dbForProject, callable $getDatabasesDB, DatabasePublisher $publisherForDatabase, Event $queueForEvents, Authorization $authorization): void
    {
        $db = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));

        if ($db->isEmpty() || $this->isDatabaseTypeMismatch($db)) {
            throw new Exception(Exception::DATABASE_NOT_FOUND, params: [$databaseId]);
        }

        $collection = $dbForProject->getDocument('database_' . $db->getSequence(), $collectionId);

        if ($collection->isEmpty()) {
            throw new Exception($this->getGrandParentNotFoundException(), params: [$collectionId]);
        }

        $count = $dbForProject->count('indexes', [
            Query::equal('collectionInternalId', [$collection->getSequence()]),
            Query::equal('databaseInternalId', [$db->getSequence()])
        ], 61);

        $dbForDatabases = $getDatabasesDB($db, $collection);

        $limit = $dbForDatabases->getLimitForIndexes();

        if ($count >= $limit) {
            throw new Exception($this->getLimitException(), params: [$collectionId]);
        }

        $oldAttributes = \array_map(
            static fn (Document $attribute): array => $attribute->getArrayCopy(),
            $collection->getAttribute('attributes')
        );

        $oldAttributes[] = [
            'key' => '$id',
            'type' => ColumnType::String->value,
            'status' => 'available',
            'required' => true,
            'array' => false,
            'default' => null,
            'size' => Database::LENGTH_KEY
        ];
        $oldAttributes[] = [
            'key' => '$createdAt',
            'type' => ColumnType::Datetime->value,
            'status' => 'available',
            'signed' => false,
            'required' => false,
            'array' => false,
            'default' => null,
            'size' => 0
        ];
        $oldAttributes[] = [
            'key' => '$updatedAt',
            'type' => ColumnType::Datetime->value,
            'status' => 'available',
            'signed' => false,
            'required' => false,
            'array' => false,
            'default' => null,
            'size' => 0
        ];

        if ($this->supportsDefinedAttributes($dbForDatabases->getAdapter())) {
            foreach ($attributes as $i => $attribute) {
                $attributeIndex = \array_search($attribute, array_column($oldAttributes, 'key'));

                if ($attributeIndex === false) {
                    throw new Exception($this->getParentUnknownException(), params: [$attribute]);
                }

                $attributeStatus = $oldAttributes[$attributeIndex]['status'];
                $attributeType = $oldAttributes[$attributeIndex]['type'];
                $attributeArray = $oldAttributes[$attributeIndex]['array'] ?? false;

                if ($attributeType === ColumnType::Relationship->value) {
                    $rejection = $this->getRelationshipRejection($oldAttributes[$attributeIndex]['key'], $oldAttributes[$attributeIndex]['options'] ?? null);

                    if ($rejection !== null) {
                        throw new Exception($this->getParentInvalidTypeException(), $rejection);
                    }
                }

                if ($attributeStatus !== 'available' && !$this->isAvailable($dbForProject, $db, $collection, $attribute)) {
                    throw new Exception($this->getParentNotAvailableException(), params: [$oldAttributes[$attributeIndex]['key']]);
                }

                if (empty($lengths[$i])) {
                    $lengths[$i] = null;
                }

                if ($attributeArray === true) {
                    // Because of a bug in MySQL, we cannot create indexes on array attributes for now, otherwise queries break.
                    throw new Exception(Exception::INDEX_INVALID, 'Creating indexes on array attributes is not currently supported.');
                }
            }
        }

        $index = new Document([
            '$id' => Id::custom($db->getSequence() . '_' . $collection->getSequence() . '_' . $key),
            'key' => $key,
            'description' => $description,
            'status' => 'processing',
            'databaseInternalId' => $db->getSequence(),
            'databaseId' => $databaseId,
            'collectionInternalId' => $collection->getSequence(),
            'collectionId' => $collectionId,
            'type' => $type,
            'attributes' => $attributes,
            'lengths' => $lengths,
            'orders' => $orders,
        ]);

        $validator = new IndexValidator(
            $collection->getAttribute('attributes'),
            $collection->getAttribute('indexes'),
            $dbForDatabases->profile()
        );

        if (!$validator->isValid($index)) {
            throw new Exception($this->getInvalidTypeException(), $validator->getDescription());
        }

        try {
            $index = $dbForProject->createDocument('indexes', $index);
        } catch (DuplicateException) {
            throw new Exception($this->getDuplicateException(), params: [$key]);
        }

        $dbForProject->purgeCachedDocument('database_' . $db->getSequence(), $collectionId);

        $queueForEvents
            ->setContext('database', $db)
            ->setParam('databaseId', $databaseId)
            ->setParam('indexId', $index->getId())
            ->setParam('collectionId', $collection->getId())
            ->setParam('tableId', $collection->getId())
            ->setContext($this->getCollectionsEventsContext(), $collection);

        $publisherForDatabase->enqueue(new DatabaseMessage(
            project: $queueForEvents->getProject(),
            type: DATABASE_TYPE_CREATE_INDEX,
            database: $db,
            collection: $this->isCollectionsAPI() ? $collection : null,
            document: $this->isCollectionsAPI() ? $index : null,
            table: $this->isCollectionsAPI() ? null : $collection,
            row: $this->isCollectionsAPI() ? null : $index,
            events: Event::generateEvents($queueForEvents->getEvent(), $queueForEvents->getParams()),
        ));

        $response
            ->setStatusCode(SwooleResponse::STATUS_CODE_ACCEPTED)
            ->dynamic($index, $this->getResponseModel());
    }

    private function getRelationshipRejection(string $key, mixed $options): ?string
    {
        $prefix = 'Cannot create an index on relationship ' . $this->getParentContext() . ' "' . $key . '": its value is ';
        $unparseable = $prefix . 'not stored on this ' . $this->getGrandParentContext() . '.';

        if (!\is_array($options)) {
            return $unparseable;
        }

        $side = $options[Relationship::SIDE] ?? null;
        $side = RelationshipSide::tryFrom(\is_string($side) ? $side : '');

        if ($side === null) {
            return $unparseable;
        }

        try {
            $relationship = Relationship::fromArray($options);
        } catch (RelationshipException) {
            return $unparseable;
        }

        return match (true) {
            $relationship->hasColumn($side) => null,
            $relationship->type === RelationshipType::ManyToMany => $prefix . 'stored in a junction ' . $this->getGrandParentContext() . '.',
            default => $prefix . 'stored on the related ' . $this->getGrandParentContext() . '.',
        };
    }

    /**
     * The worker marks an attribute available before it purges the cached collection, so for that moment the
     * collection still embeds the old status; the attribute document itself is authoritative.
     */
    private function isAvailable(Database $dbForProject, Document $database, Document $collection, string $key): bool
    {
        return $dbForProject->getDocument('attributes', $database->getSequence() . '_' . $collection->getSequence() . '_' . $key)->getAttribute('status') === 'available';
    }
}
