<?php

namespace Appwrite\Platform\Modules\Integrity\Services;

use Appwrite\Platform\Modules\Integrity\Http\Integrity\Jwks\Get as GetJwks;
use Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Android\Create as CreateAndroidToken;
use Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Android\Update as UpdateAndroidToken;
use Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Debug\Create as CreateDebugToken;
use Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Debug\Delete as DeleteDebugToken;
use Appwrite\Platform\Modules\Integrity\Http\Integrity\Tokens\Debug\XList as ListDebugTokens;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction(CreateAndroidToken::getName(), CreateAndroidToken::class);
        $this->addAction(UpdateAndroidToken::getName(), UpdateAndroidToken::class);
        $this->addAction(CreateDebugToken::getName(), CreateDebugToken::class);
        $this->addAction(ListDebugTokens::getName(), ListDebugTokens::class);
        $this->addAction(DeleteDebugToken::getName(), DeleteDebugToken::class);
        $this->addAction(GetJwks::getName(), GetJwks::class);
    }
}
