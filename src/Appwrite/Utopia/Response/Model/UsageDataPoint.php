<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model;

class UsageDataPoint extends Model
{
    public function __construct()
    {
        parent::__construct(Response::MODEL_USAGE_DATA_POINT);
    }
}
