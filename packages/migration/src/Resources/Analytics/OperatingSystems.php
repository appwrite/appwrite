<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class OperatingSystems extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_OPERATING_SYSTEMS;
    }
}
