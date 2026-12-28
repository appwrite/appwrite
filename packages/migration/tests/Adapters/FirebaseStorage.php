<?php

namespace Utopia\Migration\Tests\Adapters;

use Override;
use Psr\Http\Client\ClientInterface;
use Utopia\Migration\Sources\Firebase;
use Utopia\Migration\Tests\Network\LoopbackClient;
use Utopia\Migration\Tests\Network\Server;

final class FirebaseStorage extends Firebase
{
    public function __construct(private readonly Server $server)
    {
        parent::__construct([
            'project_id' => 'project',
            'client_email' => 'fixture@example.com',
            'private_key' => \openssl_pkey_new(),
        ]);
    }

    #[Override]
    protected function client(?array $resolve = null): ClientInterface
    {
        return new LoopbackClient(parent::client($resolve), $this->server);
    }
}
