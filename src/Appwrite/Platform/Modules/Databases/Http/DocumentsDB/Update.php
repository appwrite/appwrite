<?php

namespace Appwrite\Platform\Modules\Databases\Http\DocumentsDB;

use Appwrite\Platform\Modules\Databases\Http\Databases\Update as DatabaseUpdate;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\Utopia\Response as UtopiaResponse;
use Utopia\Database\Database;
use Utopia\Database\Validator\UID;
use Utopia\Http\Adapter\Swoole\Response as SwooleResponse;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Text;

class Update extends DatabaseUpdate
{
    public static function getName(): string
    {
        return 'updateDocumentsDBDatabase';
    }

    public function __construct()
    {
        $this
            ->setHttpMethod(self::HTTP_REQUEST_METHOD_PUT)
            ->setHttpPath('/v1/documentsdb/:databaseId')
            ->desc('Update database')
            ->groups(['api', 'database', 'schema'])
            ->label('scope', 'documentsdb.write')
            ->label('resourceType', RESOURCE_TYPE_DATABASES)
            ->label('event', 'databases.[databaseId].update')
            ->label('audits.event', 'database.update')
            ->label('audits.resource', 'database/{response.$id}')
            ->label('usage.resource', 'database/{response.$id}')
            ->label('sdk', new Method(
                namespace: 'documentsDB',
                group: 'documentsdb',
                name: 'update',
                description: '/docs/references/documentsdb/update.md',
                auth: [AuthType::ADMIN, AuthType::KEY],
                responses: [
                    new SDKResponse(
                        code: SwooleResponse::STATUS_CODE_OK,
                        model: UtopiaResponse::MODEL_DATABASE,
                    )
                ],
                contentType: ContentType::JSON
            ))
            ->param('databaseId', '', fn (Database $dbForProject) => new UID($dbForProject->getMaxUidLength()), 'Database ID.', false, ['dbForProject'])
            ->param('name', null, new Text(128), 'Database name. Max length: 128 chars.')
            ->param('enabled', null, new Nullable(new Boolean()), 'Is database enabled? When set to \'disabled\', users cannot access the database but Server SDKs with an API key can still read and write to the database. No data is lost when this is toggled. By default, the current setting is kept.', true)
            ->param('description', null, new Nullable(new Text(1024, 0)), 'Optional description for the database.', true)
            ->inject('response')
            ->inject('dbForProject')
            ->inject('queueForEvents')
            ->callback($this->action(...));
    }
}
