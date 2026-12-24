<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class Pages extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_PAGES;
    }
}
