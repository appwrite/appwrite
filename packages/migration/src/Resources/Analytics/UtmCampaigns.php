<?php

namespace Utopia\Migration\Resources\Analytics;

use Utopia\Migration\Resource;

class UtmCampaigns extends Breakdown
{
    public static function getName(): string
    {
        return Resource::TYPE_ANALYTICS_UTM_CAMPAIGNS;
    }
}
