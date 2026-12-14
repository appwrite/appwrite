<?php

namespace Appwrite\Platform\Modules\Databases\Services;

use Appwrite\Platform\Modules\Databases\Http\Init\Timeout;
use Appwrite\Platform\Modules\Databases\Http\Init\TransactionParam;
use Appwrite\Platform\Modules\Databases\Services\Registry\DocumentsDB as DocumentsDBRegistry;
use Appwrite\Platform\Modules\Databases\Services\Registry\Embeddings as EmbeddingsRegistry;
use Appwrite\Platform\Modules\Databases\Services\Registry\Legacy as LegacyRegistry;
use Appwrite\Platform\Modules\Databases\Services\Registry\TablesDB as TablesDBDBRegistry;
use Appwrite\Platform\Modules\Databases\Services\Registry\VectorsDB as VectorsDBRegistry;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction('projectDatabaseTimeout', Timeout::class);
        $this->addAction('databasesTransactionParam', TransactionParam::class);

        foreach ([
            LegacyRegistry::class,
            TablesDBDBRegistry::class,
            DocumentsDBRegistry::class,
            VectorsDBRegistry::class,
            EmbeddingsRegistry::class
        ] as $registrar) {
            new $registrar($this);
        }
    }
}
