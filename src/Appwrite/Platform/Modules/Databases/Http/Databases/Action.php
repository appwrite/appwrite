<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases;

use Appwrite\Extend\Exception;
use Appwrite\Platform\Action as AppwriteAction;
use Appwrite\Utopia\Cache\ListCache;
use Appwrite\Utopia\Database\Attribute;
use Closure;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Feature\Relationships as FeatureRelationships;
use Utopia\Database\Adapter\Feature\Spatial as FeatureSpatial;
use Utopia\Database\Capability;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Authorization as AuthorizationException;
use Utopia\Database\Exception\NotFound as NotFoundException;
use Utopia\Database\Exception\Relationship as RelationshipException;
use Utopia\Database\Exception\Structure as StructureException;
use Utopia\Database\Operator;
use Utopia\Database\Query;
use Utopia\Query\Schema\ColumnType;

class Action extends AppwriteAction
{
    public const string LIST_CACHE_FIELD_DOCUMENTS = 'documents';
    public const string LIST_CACHE_FIELD_TOTAL = 'total';
    public const string LIST_CACHE_FIELD_OPERATIONS = 'operations';

    private const string GRANT_REFUSED = 'Permissions must be one of';

    private string $context = DATABASE_TYPE_LEGACY;

    public function getDatabaseType(): string
    {
        return $this->context;
    }

    protected function supportsDefinedAttributes(Adapter $adapter): bool
    {
        return $adapter->supports(Capability::DefinedAttributes);
    }

    protected function supportsSpatial(Adapter $adapter): bool
    {
        return $adapter->hasFeature(FeatureSpatial::class);
    }

    /**
     * Pool is a proxy and does not implement Feature interfaces, so instanceof
     * is always false. Ask the inner adapter via hasFeature().
     */
    protected function supportsRelationships(Adapter $adapter): bool
    {
        return $adapter->hasFeature(FeatureRelationships::class);
    }

    /**
     * Database types this path may operate on. Single source of truth shared by
     * the list filter ({@see getDatabaseTypeQueryFilters()}) and the by-id guard
     * ({@see isDatabaseTypeMismatch()}) so they cannot diverge.
     *
     * TablesDB and the legacy databases API are the same product either side of a
     * rename, so each serves both types; DocumentsDB and VectorsDB are scoped to
     * their own. Every database carries a non-null `type` (set on create and
     * backfilled to 'legacy' by migration V23), so null is not represented.
     *
     * @return string[]
     */
    protected function getAllowedDatabaseTypes(): array
    {
        return match ($this->getDatabaseType()) {
            DATABASE_TYPE_TABLESDB => [DATABASE_TYPE_TABLESDB, DATABASE_TYPE_LEGACY],
            DATABASE_TYPE_LEGACY => [DATABASE_TYPE_LEGACY, DATABASE_TYPE_TABLESDB],
            default => [$this->getDatabaseType()],
        };
    }

    /**
     * A database resolved by id must be one of the path's allowed types; otherwise
     * it is treated as not-found rather than proceeding to a type-mismatched backend
     * operation that surfaces as an opaque 500.
     *
     * The legacy path was previously exempt, which left it resolving by id what its
     * own list refused to return: `GET /v1/databases/{id}` answered for a DocumentsDB
     * or VectorsDB database that `GET /v1/databases` had never listed, and
     * `/collections` on one then 500'd against a table shaped for another product.
     */
    protected function isDatabaseTypeMismatch(Document $database): bool
    {
        return !in_array($database->getAttribute('type', ''), $this->getAllowedDatabaseTypes(), true);
    }

    /**
     * A collection or table carrying a non-null `deletedAt` timestamp is in its
     * soft-delete grace window and must behave as deleted to standard callers.
     */
    protected function isCollectionDeleted(Document $collection): bool
    {
        return $collection->getAttribute('deletedAt') !== null;
    }

    /**
     * Resolve the public or internal ID referenced by a relationship attribute.
     */
    protected function getRelatedCollectionId(Document $relationship): string
    {
        $options = $relationship->getAttribute('options', []);

        return (string) (($options['relatedCollection'] ?? '') ?: $relationship->getAttribute('relatedCollection', ''));
    }

    /**
     * Fetch an active collection/table metadata document or throw the caller's not-found exception.
     */
    protected function resolveActiveCollection(
        Database $dbForProject,
        Document $database,
        string $collectionId,
        string $notFoundException,
    ): Document {
        $collection = $dbForProject->getAuthorization()->skip(fn (): Document => $dbForProject->getDocument(
            'database_' . $database->getSequence(),
            $collectionId,
        ));

        if ($collection->isEmpty() || $this->isCollectionDeleted($collection)) {
            throw new Exception($notFoundException, params: [$collectionId]);
        }

        return $collection;
    }

    /**
     * Reject writes whose non-empty relationship fields target a missing or soft-deleted collection.
     *
     * @param array<string, mixed> $data
     * @param Closure(string): Document $resolveMeta
     * @param Closure(string, Document): Document $resolveSchema
     */
    protected function assertActiveRelationships(
        array $data,
        Document $schema,
        Closure $resolveMeta,
        Closure $resolveSchema,
        string $notFoundException,
    ): void {
        foreach (Attribute::relationships($schema) as $key => $relationship) {
            $value = $data[$key] ?? null;
            if (empty($value)) {
                continue;
            }

            $relatedId = $this->getRelatedCollectionId($relationship);
            $meta = $resolveMeta($relatedId);
            if ($meta->isEmpty() || $this->isCollectionDeleted($meta)) {
                throw new Exception($notFoundException, params: [$meta->isEmpty() ? $relatedId : $meta->getId()]);
            }

            $relations = \is_array($value) && \array_is_list($value) ? $value : [$value];
            $relatedSchema = null;

            foreach ($relations as $relation) {
                if ($relation instanceof Document) {
                    $relation = $relation->getArrayCopy();
                }

                if (\is_array($relation) && !\array_is_list($relation)) {
                    $relatedSchema ??= $resolveSchema($relatedId, $meta);
                    $this->assertActiveRelationships($relation, $relatedSchema, $resolveMeta, $resolveSchema, $notFoundException);
                }
            }
        }
    }

    /**
     * Legacy and TablesDB also match a missing type so list and get agree when
     * V25 did not backfill a preexisting row.
     *
     * @return Query[]
     */
    protected function getTransactionTypeQueryFilters(): array
    {
        $types = $this->getAllowedDatabaseTypes();
        $equal = Query::equal('type', $types);

        if (!\in_array(DATABASE_TYPE_LEGACY, $types, true)) {
            return [$equal];
        }

        return [Query::or([
            $equal,
            Query::isNull('type'),
        ])];
    }

    /**
     * Transactions created before `type` was stored belong to the legacy family.
     */
    protected function isTransactionTypeMismatch(Document $transaction): bool
    {
        $type = $transaction->getAttribute('type') ?: DATABASE_TYPE_LEGACY;

        return !\in_array($type, $this->getAllowedDatabaseTypes(), true);
    }

    public function setHttpPath(string $path): self
    {
        if (\str_contains($path, '/tablesdb')) {
            $this->context = DATABASE_TYPE_TABLESDB;
        }
        if (\str_contains($path, '/documentsdb')) {
            $this->context = DATABASE_TYPE_DOCUMENTSDB;
        }
        if (\str_contains($path, '/vectorsdb')) {
            $this->context = DATABASE_TYPE_VECTORSDB;
        }
        parent::setHttpPath($path);
        return $this;
    }

    /**
     * Parse operator strings in data array and convert them to Operator objects.
     *
     * @param array $data The data array that may contain operator JSON strings or arrays
     * @param Document $collection The collection document to check for relationship attributes
     * @return array The data array with operators converted to Operator objects
     * @throws Exception If an operator string is invalid
     */
    protected function parseOperators(array $data, Document $collection): array
    {
        $relationshipKeys = [];
        foreach ($collection->getAttribute('attributes', []) as $attribute) {
            if ($attribute->getAttribute('type') === ColumnType::Relationship->value) {
                $relationshipKeys[$attribute->getAttribute('key')] = true;
            }
        }

        foreach ($data as $key => $value) {
            if (!\is_string($key)) {
                // Bulk rows read back from transaction logs are Documents
                if ($value instanceof Document) {
                    $value = $value->getArrayCopy();
                }
                if (\is_array($value)) {
                    $data[$key] = $this->parseOperators($value, $collection);
                }
                continue;
            }

            if (\str_starts_with($key, '$')) {
                continue;
            }

            if (isset($relationshipKeys[$key])) {
                continue;
            }

            // Handle operator as JSON string (from API requests)
            if (\is_string($value)) {
                $decoded = \json_decode($value, true);

                if (
                    \is_array($decoded) &&
                    isset($decoded['method']) &&
                    \is_string($decoded['method']) &&
                    Operator::isMethod($decoded['method'])
                ) {
                    try {
                        $data[$key] = Operator::parse($value);
                    } catch (\Exception $e) {
                        throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Invalid operator for attribute "' . $key . '": ' . $e->getMessage());
                    }
                }
            }
            // Handle operator as array (from transaction logs after serialization)
            elseif (
                \is_array($value) &&
                isset($value['method']) &&
                \is_string($value['method']) &&
                Operator::isMethod($value['method'])
            ) {
                try {
                    $data[$key] = Operator::parseOperator($value);
                } catch (\Exception $e) {
                    throw new Exception(Exception::GENERAL_BAD_REQUEST, 'Invalid operator for attribute "' . $key . '": ' . $e->getMessage());
                }
            } elseif (\is_array($value)) {
                $data[$key] = $this->parseOperators($value, $collection);
            }
        }

        return $data;
    }

    /**
     * Stable Redis key for a collection's cached list responses.
     *
     * All variations (schema × roles × queries) for a single collection live as
     * fields inside this one Redis hash, so purging every cached entry for a
     * collection is a single O(1) DEL regardless of how many variations have
     * been cached.
     */
    protected function getListCacheKey(Database $dbForProject, Document $database, string $collectionId): string
    {
        return \sprintf(
            '%s-cache:%s:%s:%s:database:%s:collection:%s',
            $dbForProject->getCacheName(),
            $dbForProject->getHostname() ?? '',
            $dbForProject->getNamespace(),
            $dbForProject->getTenant(),
            $database->getSequence(),
            $collectionId,
        );
    }

    /**
     * Hash field for a single variation of a cached list response.
     *
     * Scoped by the collection schema (attributes + indexes), its permissions
     * and documentSecurity, the caller's authorization roles, the exact query
     * set, and the field type — so users with different permissions never
     * share entries and permission changes take effect immediately.
     *
     * @param Document $collection Collection document (for schema and permissions hash)
     * @param array<mixed> $roles Caller authorization roles
     * @param array<Query|string> $queries Queries for this list call
     * @param string $type LIST_CACHE_FIELD_DOCUMENTS, LIST_CACHE_FIELD_TOTAL or LIST_CACHE_FIELD_OPERATIONS
     */
    protected function getListCacheField(Document $collection, array $roles, array $queries, string $type): string
    {
        $schemaHash = \md5(
            \json_encode($collection->getAttribute('attributes', []))
            . \json_encode($collection->getAttribute('indexes', []))
            . \json_encode($collection->getPermissions())
            . \json_encode($collection->getAttribute('documentSecurity', false))
        );

        $serialized = \array_map(
            static fn (mixed $query): mixed => $query instanceof Query ? $query->toArray() : $query,
            $queries,
        );

        return \sprintf(
            '%s:%s:%s:%s',
            $schemaHash,
            \md5(\json_encode($roles)),
            \md5(\json_encode($serialized)),
            $type,
        );
    }

    protected function getListCache(Database $dbForProject, Document $database, string $collectionId): ListCache
    {
        return new ListCache($dbForProject->getCache(), $this->getListCacheKey($dbForProject, $database, $collectionId));
    }

    /**
     * Purge every cached list response for a collection and change its version.
     *
     * One DEL on the collection's Redis hash, clearing all variations at once.
     */
    protected function purgeListCache(Database $dbForProject, Document $database, string $collectionId): bool
    {
        return $this->getListCache($dbForProject, $database, $collectionId)->purge();
    }

    /**
     * Run a write, purging the collection's cached list responses before and after it when it sets document
     * permissions.
     *
     * Only a collection with document security reads through document permissions, so only its cached responses can
     * keep serving rows to a caller whose read was revoked.
     *
     * @template T
     * @param callable(): T $write
     * @return T
     */
    protected function withPermissionPurge(Database $dbForProject, Document $database, Document $collection, bool $setsPermissions, callable $write): mixed
    {
        $caches = $setsPermissions && $collection->getAttribute('documentSecurity', false)
            ? [$this->getListCache($dbForProject, $database, $collection->getId())]
            : [];

        return ListCache::purged($caches, $write);
    }

    /**
     * Adds staged operations to a transaction. The status and limit are checked again under
     * a lock on the transaction, so concurrent staging cannot pass the limit, and a commit
     * cannot claim the transaction between these checks and the write.
     *
     * @param array<Document> $logs
     * @throws Exception
     */
    protected function stage(Database $dbForProject, string $transactionId, array $logs, int $max): Document
    {
        $current = new Document();
        $expired = false;

        $transaction = $dbForProject->withTransaction(function () use ($dbForProject, $transactionId, $logs, $max, &$current, &$expired) {
            $current = $dbForProject->getDocument('transactions', $transactionId, forUpdate: true);
            $expired = new \DateTime() > new \DateTime($current->getAttribute('expiresAt', 'now'));

            // Returned rather than thrown, withTransaction() retries on exceptions it does not know
            if ($current->getAttribute('status', '') !== 'pending' || $expired || $current->getAttribute('operations', 0) + \count($logs) > $max) {
                return new Document();
            }

            $dbForProject->createDocuments('transactionLogs', $logs);

            return $dbForProject->increaseDocumentAttribute('transactions', $transactionId, 'operations', \count($logs));
        });

        // The increment purges the cache before COMMIT, so a concurrent read can cache the old count again
        $dbForProject->purgeCachedDocument('transactions', $transactionId);

        if ($current->getAttribute('status', '') !== 'pending') {
            throw new Exception(Exception::TRANSACTION_NOT_READY);
        }

        if ($expired) {
            throw new Exception(Exception::TRANSACTION_EXPIRED);
        }

        if ($transaction->isEmpty()) {
            throw new Exception(
                Exception::TRANSACTION_LIMIT_EXCEEDED,
                'Transaction already has ' . $current->getAttribute('operations', 0) . ' operations, adding ' . \count($logs) . ' would exceed the maximum of ' . $max
            );
        }

        return $transaction;
    }

    /**
     * The library refuses a related document granting a role the caller does not hold with the roles it holds, as
     * main's message did; any other refusal keeps the default message.
     */
    protected function unauthorized(AuthorizationException $error): Exception
    {
        $message = \str_starts_with($error->getMessage(), self::GRANT_REFUSED) ? $error->getMessage() : null;

        return new Exception(Exception::USER_UNAUTHORIZED, $message, previous: $error);
    }

    /**
     * Refuse a write when it is staged, not first when its transaction commits, answering as the write itself would.
     *
     * @param callable(): void $authorize Database::authorizeCreate() or Database::authorizeUpdate() for the staged write, judged on the transaction's staged view
     * @throws Exception
     */
    protected function authorizeStagedWrite(callable $authorize, string $notFoundType, string $collectionId): void
    {
        try {
            $authorize();
        } catch (AuthorizationException $error) {
            throw new Exception(Exception::USER_UNAUTHORIZED, $error->getMessage(), previous: $error);
        } catch (NotFoundException $error) {
            throw new Exception($notFoundType, previous: $error, params: [$collectionId]);
        } catch (RelationshipException $error) {
            throw new Exception(Exception::RELATIONSHIP_VALUE_INVALID, $error->getMessage(), previous: $error);
        } catch (StructureException $error) {
            throw new Exception(Exception::GENERAL_BAD_REQUEST, $error->getMessage(), previous: $error);
        }
    }
}
