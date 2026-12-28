<?php

namespace Appwrite\Platform\Modules\Integrity\Services;

use Appwrite\Platform\Modules\Integrity\Http\Tokens\Debug\Create as CreateDebugToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity\Create as CreatePlayIntegrityToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity\Update as UpdatePlayIntegrityToken;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction(CreatePlayIntegrityToken::getName(), CreatePlayIntegrityToken::class);
        $this->addAction(UpdatePlayIntegrityToken::getName(), UpdatePlayIntegrityToken::class);
        $this->addAction(CreateDebugToken::getName(), CreateDebugToken::class);
    }
}
