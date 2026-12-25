<?php

namespace Tests\E2E\Traits;

use Tests\E2E\Client;
use Utopia\System\System;

trait WithoutHandover
{
    /**
     * A client whose requests Rust answers itself or fails, instead of handing them to PHP.
     */
    protected function clientWithoutHandover(): Client
    {
        $client = clone $this->client;
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $client->setEndpoint($rust);
            $client->addHeader('x-appwrite-fallback', '1');
        }

        return $client;
    }
}
