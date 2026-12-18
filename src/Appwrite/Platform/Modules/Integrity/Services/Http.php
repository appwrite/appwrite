<?php

namespace Appwrite\Platform\Modules\Integrity\Services;

use Appwrite\Platform\Modules\Integrity\Http\Tokens\Debug\Create as CreateDebugToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity\Create as CreatePlayIntegrityToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\PlayIntegrity\Update as UpdatePlayIntegrityToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\ProofOfWork\Create as CreateProofOfWorkToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\ProofOfWork\Update as UpdateProofOfWorkToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\Recaptcha\Create as CreateRecaptchaToken;
use Appwrite\Platform\Modules\Integrity\Http\Tokens\Turnstile\Create as CreateTurnstileToken;
use Utopia\Platform\Service;

class Http extends Service
{
    public function __construct()
    {
        $this->type = Service::TYPE_HTTP;

        $this->addAction(CreateProofOfWorkToken::getName(), CreateProofOfWorkToken::class);
        $this->addAction(UpdateProofOfWorkToken::getName(), UpdateProofOfWorkToken::class);
        $this->addAction(CreateTurnstileToken::getName(), CreateTurnstileToken::class);
        $this->addAction(CreateRecaptchaToken::getName(), CreateRecaptchaToken::class);
        $this->addAction(CreatePlayIntegrityToken::getName(), CreatePlayIntegrityToken::class);
        $this->addAction(UpdatePlayIntegrityToken::getName(), UpdatePlayIntegrityToken::class);
        $this->addAction(CreateDebugToken::getName(), CreateDebugToken::class);
    }
}
