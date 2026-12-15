<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class ExitPages extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_EXIT_PAGES;
    }
}
