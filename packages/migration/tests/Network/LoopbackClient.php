<?php

namespace Utopia\Migration\Tests\Network;

use Override;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Psr7\Uri;

final readonly class LoopbackClient implements ClientInterface
{
    public function __construct(private ClientInterface $client, private Server $server)
    {
    }

    #[Override]
    public function sendRequest(RequestInterface $request): ResponseInterface
    {
        $uri = Uri::parse($this->server->getURL())
            ->withPath($request->getUri()->getPath())
            ->withQuery($request->getUri()->getQuery());

        return $this->client->sendRequest($request->withUri($uri));
    }
}
