<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class MigrationReport extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_MIGRATION_REPORT);
    }
}
