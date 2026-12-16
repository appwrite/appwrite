<?php

namespace Appwrite\Platform\Modules\Databases\Http\Databases;

use Appwrite\Event\Event;
use Appwrite\Extend\Exception;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response as UtopiaResponse;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends Action
{
    public static function getName(): string
    {
        return 'updateDatabase';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/databases/:databaseId')
            ->desc('Update database')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'databases.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].update')
            ->label('audits.event', 'database.update')
            ->label('audits.resource', 'database/{response.$id}')
            ->label('usage.resource', 'database/{response.$id}')
            ->label('sdk', [
                new Method(
                    namespace: 'databases',
                    group: 'databases',
                    name: 'update',
                    description: '/docs/references/databases/update.md',
                    auth: [AuthType::ADMIN, AuthType::KEY],
                    responses: [
                        new SDKResponse(
                            code: SwooleResponse::STATUS_CODE_OK,
                            model: UtopiaResponse::MODEL_DATABASE,
                        )
                    ],
                    contentType: ContentType::JSON,
                    deprecated: new Deprecated(
                        since: '1.8.0',
                        replaceWith: 'tablesDB.update',
                    )
                ),
            ])
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('name', null, new Text(128), 'Database name. Max length: 128 chars.', true)
            ->param('enabled', null, new Nullable(new Boolean()), 'Is database enabled? When set to \'disabled\', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled. By default, the current setting is kept.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the database.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->callback($this->action(...));
    }

    public function action(string $databaseId, ?string $name, ?bool $enabled, ?string $description, UtopiaResponse $response, Database $dbForProject, Event $queueForEvents): void
    {
        $database = $dbForProject->withTransaction(function () use ($dbForProject, $databaseId, $name, $description, $enabled): Document {
            $database = $dbForProject->getDocument('databases', $databaseId, forUpdate: true);

            if ($database->isEmpty() || $this->isDatabaseTypeMismatch($database)) {
                throw new Exception(Exception::DATABASE_NOT_FOUND, params: [$databaseId]);
            }

            $updates = new Document();

            if ($name) {
                $updates->setAttribute('name', $name);
            }

            if (!\is_null($description)) {
                $updates->setAttribute('description', $description);
            }

            if (!\is_null($enabled)) {
                $updates->setAttribute('enabled', $enabled);
            }

            $searchName = $name ?: $database->getAttribute('name');

            return $dbForProject->updateDocument('databases', $databaseId, $updates
                ->setAttribute('search', implode(' ', [$databaseId, $searchName, $description ?? $database->getAttribute('description', '')])));
        });

        $queueForEvents
            ->setParam('databaseId', $database->getId())
            ->setContext('database', $database);

        $response->dynamic($database, UtopiaResponse::MODEL_DATABASE);
    }
}
