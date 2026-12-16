<?php

namespace Appwrite\Platform\Modules\Integrity\Services;

use Appwrite\Platform\Modules\Integrity\Http\Challenges\Create as CreateChallenge;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\Create as CreateToken;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction('createIntegrityChallenge', CreateChallenge::class);
        $this->addAction('createIntegrityToken', CreateToken::class);
    }
}
