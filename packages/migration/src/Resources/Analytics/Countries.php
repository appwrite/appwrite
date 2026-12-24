<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class Countries extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_COUNTRIES;
    }
}
