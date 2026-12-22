<?php

declare(strict_types=1);

namespace Utopia\DNS\Resolver;

use Utopia\DNS\Client;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Edns;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Query;
use Utopia\DNS\Resolver;

class Proxy implements Resolver
{
    protected Client $client;

    /**
     * Create a new Proxy resolver
     *
     * @param string $server DNS server IP address
     * @param int $port DNS server port (default: 53)
     */
    public function __construct(protected string $server, protected int $port = 53)
    {
        $this->client = new Client($this->server, $this->port);
    }

    /**
     * Resolve DNS Record by proxying to another DNS server
     */
    public function resolve(Query $query): Message
    {
        $response = $this->client->query($query->message);

        // EDNS is between this server and its upstream (RFC 6891 section 6.1.1): the client gets its own options,
        // and an extended response code, which only fits in them, is a failure here
        $extended = Edns::fromMessage($response)->extendedResponseCode ?? 0;

        return Message::response(
            header: $response->header,
            responseCode: $extended === 0 ? $response->header->responseCode : Message::RCODE_SERVFAIL,
            questions: $response->questions,
            answers: $response->answers,
            authority: $response->authority,
            additional: array_values(array_filter($response->additional, fn (Record $record): bool => $record->type !== Record::TYPE_OPT)),
            authoritative: $response->header->authoritative,
            truncated: $response->header->truncated,
            recursionAvailable: $response->header->recursionAvailable,
        );
    }
}
