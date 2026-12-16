<?php

namespace Appwrite\Platform\Modules\Databases\Http\VectorsDB\Collections;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Databases\Http\Databases\Collections\Action as CollectionAction;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Database\Validator\RoutePermissions;
use Appwrite\Utopia\Response as UtopiaResponse;
use Utopia\Database\Collection\Update as CollectionUpdate;
use Utopia\Database\Database;
use Utopia\Database\Permission;
use Utopia\Database\Validator\Authorization;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;

class Update extends CollectionAction
{
    public static function getName(): string
    {
        return 'updateVectorsDBCollection';
    }

    protected function getResponseModel(): string
    {
        return UtopiaResponse::MODEL_VECTORSDB_COLLECTION;
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/vectorsdb/:databaseId/collections/:collectionId')
            ->desc('Update collection')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'vectorsdb.collections.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].collections.[collectionId].update')
            ->label('audits.event', 'collection.update')
            ->label('audits.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('usage.resource', 'database/{request.databaseId}/collection/{request.collectionId}')
            ->label('sdk', new Method(
                namespace: 'vectorsDB',
                group: 'collections',
                name: 'updateCollection',
                description: '/docs/references/vectorsdb/update-collection.md',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: SwooleResponse::STATUS_CODE_OK,
                        model: UtopiaResponse::MODEL_VECTORSDB_COLLECTION,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->param('databaseId', '', new UID(), 'Database ID.')
            ->param('collectionId', '', new UID(), 'Collection ID.')
            ->param('name', null, new Text(128), 'Collection name. Max length: 128 chars.')
            ->param('dimension', null, new Range(MIN_VECTOR_DIMENSION, MAX_VECTOR_DIMENSION), 'Embedding dimensions.', true, example: '4')
            ->param('permissions', null, new RoutePermissions(APP_LIMIT_ARRAY_PARAMS_SIZE), 'An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions).', true)
            ->param('documentSecurity', null, new Nullable(new Boolean(true)), 'Enables configuring permissions for individual documents. A user needs one of document or collection level permissions to access a document. [Learn more about permissions](https://appwrite.io/docs/permissions).', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Is collection enabled? When set to \'disabled\', users cannot access the collection but Server SDKs with and API key can still read and write to the collection. No data is lost when this is toggled.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the collection.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('getDatabasesDB')
            ->inject('queueForEvents')
            ->inject('authorization')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, string $collectionId, ?string $name, ?int $dimensions, ?array $permissions, ?bool $documentSecurity, ?bool $enabled, ?string $description, UtopiaResponse $response, Database $dbForProject, callable $getDatabasesDB, Event $queueForEvents, Authorization $authorization): void
    {
        $database = $authorization->skip(fn () => $dbForProject->getDocument('databases', $databaseId));
        if ($database->isEmpty() || $this->isDatabaseTypeMismatch($database)) {
            throw new Exception(Exception::DATABASE_NOT_FOUND);
        }

        $collection = $dbForProject->getDocument('database_' . $database->getSequence(), $collectionId);
        if ($collection->isEmpty()) {
            throw new Exception($this->getNotFoundException());
        }

        // The verbatim list, not $permissions: the row stores the grants with every column
        // dropped, so inheriting from there would quietly widen them and replay that onto the
        // collection -- an update of `enabled` alone would drop every column grant it had.
        $permissions ??= $collection->getAttribute('columnPermissions') ?: $collection->getPermissions();

        // Map aggregate permissions into the multiple permissions they represent.
        $permissions = Permission::aggregate($permissions);

        // Kept in the two forms the two stores want: the row's permissions decide who may see
        // the collection in a listing, and the read gate matches the stored string, so a column
        // left there would hide it from the role it was granted to -- which the library refuses
        // outright. The verbatim list is kept beside it to report and to replay.
        $columnPermissions = Permission::hasColumns($permissions) ? $permissions : [];
        $rowPermissions = Permission::withoutColumns($permissions);

        // Omitted flags keep their stored values, so an update that only renames cannot turn document security off or re-enable a disabled collection.
        $documentSecurity ??= $collection->getAttribute('documentSecurity', false);
        $enabled ??= $collection->getAttribute('enabled', true);
        $description ??= $collection->getAttribute('description', '');

        $dbForDatabases = $getDatabasesDB($database, $collection);
        $update = fn () => $dbForDatabases->updateCollection(
            'database_' . $database->getSequence() . '_collection_' . $collection->getSequence(),
            new CollectionUpdate(permissions: $permissions, documentSecurity: $documentSecurity),
        );

        // The collection first, the metadata row second, as in the Databases update. The
        // collection is where the permissions are judged -- a column that does not exist is
        // refused there, before anything is written -- so a refusal leaves nothing behind.
        // Written the other way round, the row would already report a grant the collection
        // never accepted, and the next update would replay it onto the table.
        //
        // Scoped only when one of them names a column, so the library's refusal stays the
        // backstop for a request that never asked for the feature.
        $columnPermissions === []
            ? $update()
            : $dbForDatabases->withColumnPermissions($update);

        $updated = $dbForProject->updateDocument(
            'database_' . $database->getSequence(),
            $collectionId,
            $collection
                ->setAttribute('name', $name ?? $collection->getAttribute('name'))
                ->setAttribute('dimension', $dimensions ?? $collection->getAttribute('dimension'))
                ->setAttribute('$permissions', $rowPermissions)
                ->setAttribute('columnPermissions', $columnPermissions)
                ->setAttribute('documentSecurity', $documentSecurity)
                ->setAttribute('enabled', $enabled)
                ->setAttribute('description', $description)
                ->setAttribute('search', \implode(' ', [$collectionId, $name ?? $collection->getAttribute('name'), $description]))
        );

        $queueForEvents
            ->setContext('database', $database)
            ->setParam('databaseId', $databaseId)
            ->setParam($this->getEventsParamKey(), $updated->getId());

        $response->dynamic($updated, $this->getResponseModel());
    }
}
