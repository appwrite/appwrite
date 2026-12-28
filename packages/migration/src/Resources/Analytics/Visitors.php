<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

/**
 * Daily totals, with an empty value.
 */
class Visitors extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_VISITORS;
    }
}
