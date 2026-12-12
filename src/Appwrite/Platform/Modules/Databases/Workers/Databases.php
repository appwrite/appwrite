<?php

namespace Appwrite\Platform\Modules\Databases\Workers;

use Appwrite\Alert\Monitors;
use Appwrite\Event\Message\Database as DatabaseMessage;
use Appwrite\Event\Message\StatsResources as StatsResourcesMessage;
use Appwrite\Event\Publisher\StatsResources as StatsResourcesPublisher;
use Appwrite\Event\Realtime;
use Utopia\Database\Attribute;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Exception\Authorization;
use Utopia\Database\Exception\Conflict;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Exception\Restricted;
use Utopia\Database\Exception\Schema;
use Utopia\Database\Exception\Structure;
use Utopia\Database\Exception\Unique;
use Utopia\Database\Index as IndexObject;
use Utopia\Database\Query;
use Utopia\Database\Relationship;
use Utopia\Database\SetType;
use Utopia\Platform\Action;
use Utopia\Query\OrderDirection;
use Utopia\Query\Schema\ColumnType;
use Utopia\Query\Schema\IndexType;
use Utopia\Queue\Message;
use Utopia\Queue\PermanentFailure;
use Utopia\Span\Span;
use Utopia\System\System;

class Databases extends Action
{
    public static function getName(): string
    {
        return 'databases';
    }

    /**
     * @throws \Exception
     */
    public function __construct()
    {
        $this
            ->desc('Databases worker')
            ->inject('message')
            ->inject('project')
            ->inject('dbForPlatform')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('queueForRealtime')
            ->inject('publisherForStatsResources')
            ->callback($this->action(...));
    }

    /**
     * @param Message $message
     * @param Document $project
     * @param Database $dbForPlatform
     * @param Database $dbForProject
     * @param Realtime $queueForRealtime
     * @param StatsResourcesPublisher|null $publisherForStatsResources
     * @return void
     * @throws PermanentFailure
     */
    public function action(Message $message, Document $project, Database $dbForPlatform, Database $dbForProject, callable $getDatabasesDB, Realtime $queueForRealtime, ?StatsResourcesPublisher $publisherForStatsResources = null): void
    {
        $payload = $message->getPayload();

        if (empty($payload)) {
            throw new PermanentFailure('Missing payload');
        }

        $databaseMessage = DatabaseMessage::fromArray($payload);

        $type = $databaseMessage->type;
        Span::add('payload.type', $type);

        $document = $databaseMessage->row ?? $databaseMessage->document ?? new Document();
        Span::add('database.document.id', $document->getId());

        $collection = $databaseMessage->table ?? $databaseMessage->collection ?? new Document();
        Span::add('database.collection.id', $collection->getId());

        $database = $databaseMessage->database ?? new Document();
        Span::add('database.id', $database->getId());
        Span::add('database.namespace', $dbForProject->getNamespace());
        Span::add('database.tenant', $dbForProject->getTenant());

        /**
         * @var Database $dbForDatabases
         */
        $dbForDatabases = $getDatabasesDB($database);
        Span::add('project.id', $project->getId());
        Span::add('type', $type);

        if ($database->isEmpty()) {
            throw new PermanentFailure('Missing database');
        }

        Span::add('database.id', $database->getId());

        if (\strval($type) === DATABASE_TYPE_DELETE_DATABASE) {
            // Monitors scoped to the database go with it; their alert history stays.
            (new Monitors($dbForPlatform))->deleteWatching($project, 'database', $database);

            // The hourly sweep skips deleted resources, so zero the gauge or its last size keeps counting for 24h.
            $publisherForStatsResources?->enqueue(new StatsResourcesMessage(
                project: $project,
                gauges: [
                    ['metric' => METRIC_STORAGE, 'value' => 0, 'service' => 'databases', 'resourceType' => 'database', 'resourceId' => $database->getId()],
                ],
            ));
        }

        match (\strval($type)) {
            DATABASE_TYPE_DELETE_DATABASE => $this->deleteDatabase($database, $dbForProject, $dbForDatabases),
            DATABASE_TYPE_DELETE_COLLECTION => $this->purgeCollection($database, $collection, $dbForProject, $dbForDatabases),
            DATABASE_TYPE_CREATE_ATTRIBUTE => $this->createAttribute($database, $collection, $document, $project, $dbForPlatform, $dbForProject, $dbForDatabases, $queueForRealtime),
            DATABASE_TYPE_DELETE_ATTRIBUTE => $this->deleteAttribute($database, $collection, $document, $project, $dbForPlatform, $dbForProject, $dbForDatabases, $queueForRealtime),
            DATABASE_TYPE_CREATE_INDEX => $this->createIndex($database, $collection, $document, $project, $dbForPlatform, $dbForProject, $dbForDatabases, $queueForRealtime),
            DATABASE_TYPE_DELETE_INDEX => $this->deleteIndex($database, $collection, $document, $project, $dbForPlatform, $dbForProject, $dbForDatabases, $queueForRealtime),
            default => throw new PermanentFailure('No database operation for type: ' . \strval($type)),
        };
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Document $attribute
     * @param Document $project
     * @param Database $dbForPlatform
     * @param Database $dbForProject
     * @param Database $dbForDatabases
     * @param Realtime $queueForRealtime
     * @return void
     * @throws Authorization
     * @throws Conflict
     * @throws \Exception
     * @throws \Throwable
     */
    private function createAttribute(
        Document $database,
        Document $collection,
        Document $attribute,
        Document $project,
        Database $dbForPlatform,
        Database $dbForProject,
        Database $dbForDatabases,
        Realtime $queueForRealtime
    ): void {
        if ($collection->isEmpty()) {
            throw new PermanentFailure('Missing collection/table');
        }
        if ($attribute->isEmpty()) {
            throw new PermanentFailure('Missing attribute/column');
        }

        $projectId = $project->getId();
        $event = "databases.[databaseId].collections.[collectionId].attributes.[attributeId].update";

        /**
         * TODO @christyjacob4 verify if this is still the case
         * Fetch attribute from the database, since with Resque float values are loosing information.
         */
        $attribute = $dbForProject->getDocument('attributes', $attribute->getId());

        if ($attribute->isEmpty()) {
            // Attribute was deleted before job was processed
            return;
        }

        $collectionId = $collection->getId();
        $key = $attribute->getAttribute('key', '');
        $type = $attribute->getAttribute('type', '');
        $size = $attribute->getAttribute('size', 0);
        $required = $attribute->getAttribute('required', false);
        $default = $attribute->getAttribute('default', null);

        // Cast default to correct PHP type after queue deserialization
        // Float/int/bool values may be converted to strings during serialization
        if ($default !== null) {
            $default = match ($type) {
                ColumnType::Double->value => \floatval($default),
                ColumnType::Integer->value => \intval($default),
                ColumnType::Boolean->value => \boolval($default),
                default => $default,
            };
        }

        $signed = $attribute->getAttribute('signed', true);
        $array = $attribute->getAttribute('array', false);
        $format = $attribute->getAttribute('format', '');
        $formatOptions = $attribute->getAttribute('formatOptions', []);
        $filters = $attribute->getAttribute('filters', []);
        $options = $attribute->getAttribute('options', []);
        $project = $dbForPlatform->getDocument('projects', $projectId);

        $relatedAttribute = new Document();
        $relatedCollection = new Document();

        try {
            switch ($type) {
                case ColumnType::Relationship->value:
                    $relatedCollection = $dbForProject->getDocument('database_' . $database->getSequence(), $options['relatedCollection']);
                    if ($relatedCollection->isEmpty()) {
                        throw new NotFound('Collection/Table not found');
                    }

                    $dbForDatabases->createRelationship('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), Relationship::fromArray([
                        'relatedCollection' => 'database_' . $database->getSequence() . '_collection_' . $relatedCollection->getSequence(),
                        'relationType' => $options['relationType'],
                        'twoWay' => $options['twoWay'],
                        'key' => $key,
                        'twoWayKey' => $options['twoWayKey'],
                        'onDelete' => $options['onDelete'],
                    ]));

                    if ($options['twoWay']) {
                        $relatedAttribute = $dbForProject->getDocument('attributes', $database->getSequence() . '_' . $relatedCollection->getSequence() . '_' . $options['twoWayKey']);
                        $dbForProject->updateDocument('attributes', $relatedAttribute->getId(), $relatedAttribute->setAttribute('status', 'available'));
                    }
                    break;
                default:
                    $dbForDatabases->createAttribute('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), Attribute::fromArray([
                        'key' => $key,
                        'type' => $type,
                        'size' => $size,
                        'required' => $required,
                        'default' => $default,
                        'signed' => $signed,
                        'array' => $array,
                        'format' => $format,
                        'formatOptions' => $formatOptions,
                        'filters' => $filters,
                    ]));
            }

            $dbForProject->updateDocument('attributes', $attribute->getId(), $attribute->setAttribute('status', 'available'));
        } catch (\Throwable $e) {
            if ($e instanceof DatabaseException) {
                $attribute->setAttribute('error', $e->getMessage());
                if (! $relatedAttribute->isEmpty()) {
                    $relatedAttribute->setAttribute('error', $e->getMessage());
                }
            }

            $dbForProject->updateDocument(
                'attributes',
                $attribute->getId(),
                $attribute->setAttribute('status', 'failed')
            );

            if (! $relatedAttribute->isEmpty()) {
                $dbForProject->updateDocument(
                    'attributes',
                    $relatedAttribute->getId(),
                    $relatedAttribute->setAttribute('status', 'failed')
                );
            }

            if ($this->isRejection($e)) {
                Span::add('database.attribute.rejected', $e->getMessage());

                return;
            }

            throw $e;
        } finally {
            if (! $relatedCollection->isEmpty()) {
                $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $relatedCollection->getId());
                $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $relatedCollection->getSequence());
            }

            $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $collectionId);
            $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $collection->getSequence());

            $this->trigger($database, $collection, $project, $event, $queueForRealtime, $attribute);
        }
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Document $attribute
     * @param Document $project
     * @param Database $dbForPlatform
     * @param Database $dbForProject
     * @param Database $dbForDatabases
     * @param Realtime $queueForRealtime
     * @return void
     * @throws Authorization
     * @throws Conflict
     * @throws \Exception
     * @throws \Throwable
     **/
    private function deleteAttribute(Document $database, Document $collection, Document $attribute, Document $project, Database $dbForPlatform, Database $dbForProject, Database $dbForDatabases, Realtime $queueForRealtime): void
    {
        if ($collection->isEmpty()) {
            throw new PermanentFailure('Missing collection/table');
        }
        if ($attribute->isEmpty()) {
            throw new PermanentFailure('Missing attribute/column');
        }

        $projectId = $project->getId();
        $event = 'databases.[databaseId].collections.[collectionId].attributes.[attributeId].delete';
        $collectionId = $collection->getId();
        $key = $attribute->getAttribute('key', '');
        $type = $attribute->getAttribute('type', '');
        $project = $dbForPlatform->getDocument('projects', $projectId);
        $options = $attribute->getAttribute('options', []);
        $relatedAttribute = new Document();
        $relatedCollection = new Document();
        // possible states at this point:
        // - available: should not land in queue; controller flips these to 'deleting'
        // - processing: hasn't finished creating
        // - deleting: was available, in deletion queue for first time
        // - failed: attribute was never created
        // - stuck: attribute was available but cannot be removed

        try {
            try {
                if ($type === ColumnType::Relationship->value) {
                    if ($options['twoWay']) {
                        $relatedCollection = $dbForProject->getDocument('database_' . $database->getSequence(), $options['relatedCollection']);
                        if ($relatedCollection->isEmpty()) {
                            throw new DatabaseException('Collection/Table not found');
                        }
                        $relatedAttribute = $dbForProject->getDocument('attributes', $database->getSequence() . '_' . $relatedCollection->getSequence() . '_' . $options['twoWayKey']);
                    }

                    $dbForDatabases->deleteRelationship('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), $key);
                } else {
                    $dbForDatabases->deleteAttribute('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), $key);
                }

                $dbForProject->deleteDocument('attributes', $attribute->getId());

                if (!$relatedAttribute->isEmpty()) {
                    $dbForProject->deleteDocument('attributes', $relatedAttribute->getId());
                }

            } catch (NotFound $e) {
                Span::add('database.attribute.not_found', $e->getMessage());

                $dbForProject->deleteDocument('attributes', $attribute->getId());

                if (!$relatedAttribute->isEmpty()) {
                    $dbForProject->deleteDocument('attributes', $relatedAttribute->getId());
                }

            } catch (\Throwable $e) {
                if ($e instanceof DatabaseException) {
                    $attribute->setAttribute('error', $e->getMessage());
                    if (!$relatedAttribute->isEmpty()) {
                        $relatedAttribute->setAttribute('error', $e->getMessage());
                    }
                }
                $dbForProject->updateDocument(
                    'attributes',
                    $attribute->getId(),
                    new Document([
                        'error' => $attribute->getAttribute('error'),
                        'status' => 'stuck',
                    ])
                );
                if (!$relatedAttribute->isEmpty()) {
                    $dbForProject->updateDocument(
                        'attributes',
                        $relatedAttribute->getId(),
                        new Document([
                            'error' => $relatedAttribute->getAttribute('error'),
                            'status' => 'stuck',
                        ])
                    );
                }

                throw $e;
            }

            // The underlying database removes/rebuilds indexes when attribute is removed
            // Update indexes table with changes
            /** @var Document[] $indexes */
            $indexes = $collection->getAttribute('indexes', []);

            foreach ($indexes as $index) {
                /** @var string[] $attributes */
                $attributes = $index->getAttribute('attributes', []);
                $lengths = $index->getAttribute('lengths', []);
                $orders = $index->getAttribute('orders', []);

                $found = \array_search($key, $attributes, true);

                if ($found !== false) {
                    // A length and an order belong to the attribute at their own position, so the removed
                    // attribute takes the ones at its position with it. Pruning by value instead drops every
                    // length and order equal to them, leaving the index covering more attributes than it has
                    // lengths or orders.
                    \array_splice($attributes, $found, 1);
                    \array_splice($lengths, $found, 1);
                    \array_splice($orders, $found, 1);

                    if (empty($attributes)) {
                        $dbForProject->deleteDocument('indexes', $index->getId());
                    } else {
                        $index
                            ->setAttribute('attributes', $attributes, SetType::Assign)
                            ->setAttribute('lengths', $lengths, SetType::Assign)
                            ->setAttribute('orders', $orders, SetType::Assign);

                        $exists = false;
                        foreach ($indexes as $existing) {
                            if (
                                $existing->getAttribute('key') !== $index->getAttribute('key')
                                && $existing->getAttribute('attributes') === $index->getAttribute('attributes')
                                && $existing->getAttribute('orders') === $index->getAttribute('orders')
                            ) {
                                $exists = true;
                                break;
                            }
                        }

                        if ($exists) {
                            $this->deleteIndex($database, $collection, $index, $project, $dbForPlatform, $dbForProject, $dbForDatabases, $queueForRealtime);
                        } else {
                            $dbForProject->updateDocument('indexes', $index->getId(), new Document([
                                'attributes' => $index->getAttribute('attributes'),
                                'lengths' => $index->getAttribute('lengths'),
                                'orders' => $index->getAttribute('orders'),
                            ]));
                        }
                    }
                }
            }
        } finally {
            $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $collectionId);
            $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $collection->getSequence());

            if (! $relatedCollection->isEmpty()) {
                $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $relatedCollection->getId());
                $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $relatedCollection->getSequence());
            }

            $this->trigger($database, $collection, $project, $event, $queueForRealtime, $attribute);
        }
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Document $index
     * @param Document $project
     * @param Database $dbForPlatform
     * @param Database $dbForProject
     * @param Database $dbForDatabases
     * @param Realtime $queueForRealtime
     * @return void
     * @throws Authorization
     * @throws Conflict
     * @throws Structure
     * @throws DatabaseException
     * @throws \Throwable
     */
    private function createIndex(Document $database, Document $collection, Document $index, Document $project, Database $dbForPlatform, Database $dbForProject, Database $dbForDatabases, Realtime $queueForRealtime): void
    {
        if ($collection->isEmpty()) {
            throw new PermanentFailure('Missing collection/table');
        }
        if ($index->isEmpty()) {
            throw new PermanentFailure('Missing index');
        }

        $projectId = $project->getId();
        $event = 'databases.[databaseId].collections.[collectionId].indexes.[indexId].update';
        $collectionId = $collection->getId();
        $key = $index->getAttribute('key', '');
        $type = $index->getAttribute('type', '');
        $attributes = $index->getAttribute('attributes', []);
        $lengths = $index->getAttribute('lengths', []);
        // Stored as the 'ASC'/'DESC' strings the endpoint validates, while the
        // index model takes Order cases and rejects anything else outright --
        // and an InvalidArgumentException is not a DatabaseException, so the
        // failure would be recorded with no message at all.
        $orders = \array_map(
            static fn (mixed $order): ?OrderDirection => OrderDirection::tryFrom(\is_string($order) ? \strtoupper($order) : ''),
            $index->getAttribute('orders', []),
        );
        $project = $dbForPlatform->getDocument('projects', $projectId);

        try {
            $dbForDatabases->createIndex('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), IndexObject::fromArray([
                'key' => $key,
                'type' => IndexType::from($type),
                'attributes' => $attributes,
                'lengths' => $lengths,
                'orders' => $orders,
            ]));
            $dbForProject->updateDocument('indexes', $index->getId(), $index->setAttribute('status', 'available'));
        } catch (\Throwable $e) {
            if ($e instanceof DatabaseException) {
                $index->setAttribute('error', $e->getMessage());
            }
            $dbForProject->updateDocument(
                'indexes',
                $index->getId(),
                $index->setAttribute('status', 'failed')
            );

            if ($this->isRejection($e)) {
                Span::add('database.index.rejected', $e->getMessage());

                return;
            }

            throw $e;
        } finally {
            $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $collectionId);
            $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $collection->getSequence());
            $this->trigger($database, $collection, $project, $event, $queueForRealtime, null, $index);
        }
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Document $index
     * @param Document $project
     * @param Database $dbForPlatform
     * @param Database $dbForProject
     * @param Database $dbForDatabases
     * @param Realtime $queueForRealtime
     * @return void
     * @throws Authorization
     * @throws Conflict
     * @throws Structure
     * @throws DatabaseException
     * @throws \Throwable
     */
    private function deleteIndex(Document $database, Document $collection, Document $index, Document $project, Database $dbForPlatform, Database $dbForProject, Database $dbForDatabases, Realtime $queueForRealtime): void
    {
        if ($collection->isEmpty()) {
            throw new PermanentFailure('Missing collection/table');
        }
        if ($index->isEmpty()) {
            throw new PermanentFailure('Missing index');
        }

        $projectId = $project->getId();
        $event = 'databases.[databaseId].collections.[collectionId].indexes.[indexId].delete';
        $key = $index->getAttribute('key');
        $project = $dbForPlatform->getDocument('projects', $projectId);

        try {
            try {
                $dbForDatabases->deleteIndex('database_' . $database->getSequence() . '_collection_' . $collection->getSequence(), $key);
            } catch (NotFound $e) {
                // An index the schema does not hold -- one that never finished creating, or one the schema
                // lost while its document stayed behind -- is already in the state the delete asks for, so
                // the document still goes. Recording it as stuck instead leaves the index undeletable: every
                // retry takes this same path.
                Span::add('database.index.not_found', $e->getMessage());
            }

            $dbForProject->deleteDocument('indexes', $index->getId());
            $index->setAttribute('status', 'deleted');
        } catch (NotFound $e) {
            Span::add('database.index.not_found', $e->getMessage());

            $dbForProject->deleteDocument('indexes', $index->getId());
            $index->setAttribute('status', 'deleted');
        } catch (\Throwable $e) {
            if ($e instanceof DatabaseException) {
                $index->setAttribute('error', $e->getMessage());
            }
            $dbForProject->updateDocument(
                'indexes',
                $index->getId(),
                $index->setAttribute('status', 'stuck')
            );

            throw $e;

        } finally {
            $dbForProject->purgeCachedDocument('database_' . $database->getSequence(), $collection->getId());
            $dbForDatabases->purgeCachedCollection('database_' . $database->getSequence() . '_collection_' . $collection->getSequence());
            $this->trigger($database, $collection, $project, $event, $queueForRealtime, null, $index);
        }
    }

    /**
     * Whether the database refused the attribute or index the customer asked for, rather than
     * failing to build it: a definition that breaks the schema rules (row width, column or index
     * count, index length, relationship), a unique index over rows that already repeat, or a
     * table, related table or column that no longer exists. The failed status and its error are
     * the job's result, and the job is acknowledged: every redelivery would fail identically
     * while holding one of the queue's ack-pending slots for its whole backoff.
     *
     * Any other Duplicate (the column or index already exists) still fails the job: it points
     * at a build left half done, which is ours to look at, not the customer's.
     */
    private function isRejection(\Throwable $e): bool
    {
        return $e instanceof Schema || $e instanceof Unique || $e instanceof NotFound;
    }

    protected function deleteDatabase(Document $database, Database $dbForProject, Database $dbForDatabases): void
    {
        $this->deleteByGroup('database_' . $database->getSequence(), [], $dbForProject, function ($collection) use ($database, $dbForProject, $dbForDatabases) {
            $this->deleteCollection($database, $collection, $dbForProject, $dbForDatabases);
        });

        $dbForProject->deleteCollection('database_' . $database->getSequence());
    }

    /**
     * Hard-purge a collection or table when deleted permanently or past its soft-delete grace period.
     */
    protected function purgeCollection(Document $database, Document $collection, Database $dbForProject, Database $dbForDatabases): void
    {
        if ($collection->isEmpty()) {
            throw new Exception('Missing collection/table');
        }

        $databaseKey = 'database_' . $database->getSequence();
        $current = $dbForProject->getDocument($databaseKey, $collection->getId());

        if (!$current->isEmpty()) {
            $deletedAt = $current->getAttribute('deletedAt');
            if ($deletedAt === null) {
                Span::add('skipped', 'restored');
                return;
            }

            $graceEnv = System::getEnv('_APP_DATABASE_DELETE_GRACE_PERIOD', (string) DATABASE_COLLECTION_DELETE_GRACE_PERIOD);
            $gracePeriod = \max(0, (int) ($graceEnv !== '' ? $graceEnv : DATABASE_COLLECTION_DELETE_GRACE_PERIOD));
            $deletedAtTimestamp = \strtotime((string) $deletedAt);
            if ($deletedAtTimestamp !== false && ($deletedAtTimestamp + $gracePeriod) > \time()) {
                Span::add('skipped', 'grace_period');
                return;
            }

            $this->deleteCollection($database, $current, $dbForProject, $dbForDatabases);

            try {
                $dbForProject->deleteDocument($databaseKey, $current->getId());
            } catch (NotFound) {
                Span::add('skipped', 'metadata_already_deleted');
            }
            $dbForProject->purgeCachedDocument($databaseKey, $current->getId());
            $dbForProject->purgeCachedCollection($databaseKey);
            return;
        }

        try {
            $this->deleteCollection($database, $collection, $dbForProject, $dbForDatabases);
        } catch (NotFound) {
            Span::add('skipped', 'already_deleted');
        }
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Database $dbForProject
     * @param Database $dbForDatabases
     * @return void
     * @throws Authorization
     * @throws Conflict
     * @throws DatabaseException
     * @throws Restricted
     * @throws Structure
     * @throws PermanentFailure
     */
    protected function deleteCollection(Document $database, Document $collection, Database $dbForProject, Database $dbForDatabases): void
    {
        if ($collection->isEmpty()) {
            throw new PermanentFailure('Missing collection/table');
        }

        $collectionId = $collection->getId();
        $collectionInternalId = $collection->getSequence();
        $databaseInternalId = $database->getSequence();

        try {
            $dbForDatabases->deleteCollection('database_' . $databaseInternalId . '_collection_' . $collection->getSequence());
        } catch (NotFound) {
            Span::add('skipped', 'physical_already_deleted');
        }

        /**
         * Related collections relating to current collection
         */
        $this->deleteByGroup(
            'attributes',
            [
                Query::equal('databaseInternalId', [$databaseInternalId]),
                Query::equal('type', [ColumnType::Relationship->value]),
                Query::notEqual('collectionInternalId', $collectionInternalId),
                Query::containsAny('options', ['"relatedCollection":"'. $collectionId .'"']),
            ],
            $dbForProject,
            function ($attribute) use ($dbForProject, $dbForDatabases, $databaseInternalId) {
                $dbForProject->purgeCachedDocument('database_' . $databaseInternalId, $attribute->getAttribute('collectionId'));
                $dbForDatabases->purgeCachedCollection('database_' . $databaseInternalId . '_collection_' . $attribute->getAttribute('collectionInternalId'));
            }
        );

        $this->deleteByGroup('attributes', [
            Query::equal('databaseInternalId', [$databaseInternalId]),
            Query::equal('collectionInternalId', [$collectionInternalId])
        ], $dbForProject);

        $this->deleteByGroup('indexes', [
            Query::equal('databaseInternalId', [$databaseInternalId]),
            Query::equal('collectionInternalId', [$collectionInternalId])
        ], $dbForProject);
    }


    /**
     * @param string $collectionId
     * @param array $queries
     * @param Database $database
     * @param callable|null $callback
     * @return void
     */
    protected function deleteByGroup(string $collectionId, array $queries, Database $database, ?callable $callback = null): void
    {
        Span::add('delete_by_group.collection.id', $collectionId);

        try {
            $count = $database->deleteDocuments(
                $collectionId,
                $queries,
                Database::BATCH_SIZE,
                $callback
            );
        } catch (\Throwable $th) {
            Span::add('delete_by_group.error', $th->getMessage());
            return;
        }

        Span::add('delete_by_group.count', $count);
    }

    /**
     * @param Document $database
     * @param Document $collection
     * @param Document $project
     * @param string $event
     * @param Realtime $queueForRealtime
     * @param Document|null $attribute
     * @param Document|null $index
     * @return void
     * @throws DatabaseException
     */
    protected function trigger(
        Document      $database,
        Document      $collection,
        Document      $project,
        string         $event,
        Realtime      $queueForRealtime,
        Document|null $attribute = null,
        Document|null $index = null,
    ): void {
        try {
            $queueForRealtime
                ->setProject($project)
                ->setSubscribers(['console'])
                ->setEvent($event)
                ->setParam('databaseId', $database->getId())
                ->setParam('tableId', $collection->getId())
                ->setParam('collectionId', $collection->getId());

            if (! empty($attribute)) {
                $queueForRealtime
                    ->setParam('columnId', $attribute->getId())
                    ->setParam('attributeId', $attribute->getId())
                    ->setPayload($attribute->getArrayCopy());
            }
            if (! empty($index)) {
                $queueForRealtime
                    ->setParam('indexId', $index->getId())
                    ->setPayload($index->getArrayCopy());
            }
            $queueForRealtime->trigger();
        } finally {
            $queueForRealtime->reset();
        }

    }
}
