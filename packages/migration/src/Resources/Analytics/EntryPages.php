<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class EntryPages extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_ENTRY_PAGES;
    }
}
