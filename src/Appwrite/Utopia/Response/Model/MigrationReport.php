<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class MigrationReport extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_MIGRATION_REPORT);
    }
}
