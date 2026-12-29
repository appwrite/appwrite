<?php

namespace Appwrite\Platform\Modules\Integrity;

use Appwrite\Platform\Modules\Integrity\Services\Http;
use Utopia\Platform;

class Module extends Platform\Module
{
    public function __construct()
    {
        $this->addService('http', new Http());
    }
}
