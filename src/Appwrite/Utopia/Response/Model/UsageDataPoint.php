<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;

class UsageDataPoint extends SchemaModel
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_USAGE_DATA_POINT);
    }
}
