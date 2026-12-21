<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests\Zone;

use PHPUnit\Framework\TestCase;
use Utopia\DNS\Client;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Zone;
use Utopia\DNS\Zone\Reader;
use Utopia\DNS\Zone\Resolver;

final class ReaderTest extends TestCase
{
    public function testReadsCommonNamesAndTheTargetsTheyPointAt(): void
    {
        $this->assertEqualsCanonicalizing([
            'example.com A 203.0.113.10',
            'example.com NS ns1.example.net',
            'example.com MX in.example.com',
            'in.example.com A 203.0.113.20',
            'shop.example.com CNAME shops.example.net',
            '_dmarc.example.com TXT v=DMARC1; p=none',
            '_sip._tls.example.com SRV sip.example.net',
        ], $this->read([$this->client([
            new Record('example.com', Record::TYPE_A, rdata: '203.0.113.10'),
            new Record('example.com', Record::TYPE_NS, rdata: 'ns1.example.net'),
            new Record('example.com', Record::TYPE_MX, rdata: 'in.example.com', priority: 10),
            new Record('in.example.com', Record::TYPE_A, rdata: '203.0.113.20'),
            new Record('shop.example.com', Record::TYPE_CNAME, rdata: 'shops.example.net'),
            new Record('_dmarc.example.com', Record::TYPE_TXT, rdata: 'v=DMARC1; p=none'),
            new Record('_sip._tls.example.com', Record::TYPE_SRV, rdata: 'sip.example.net', priority: 1, weight: 2, port: 443),
        ])]));
    }

    public function testReadsADelegatedNameAsItsNameservers(): void
    {
        $this->assertSame(['dev.example.com NS ns1.example.net'], $this->read([$this->client([
            new Record('dev.example.com', Record::TYPE_NS, rdata: 'ns1.example.net'),
        ])]));
    }

    public function testReadsAWildcardOnce(): void
    {
        $this->assertEqualsCanonicalizing([
            '*.example.com A 203.0.113.10',
            '*.example.com CAA 0 issue "letsencrypt.org"',
            '*.example.com SRV sip.example.net',
            'www.example.com A 203.0.113.11',
        ], $this->read([$this->client([
            new Record('*.example.com', Record::TYPE_A, rdata: '203.0.113.10'),
            new Record('*.example.com', Record::TYPE_CAA, rdata: '0 issue "letsencrypt.org"'),
            new Record('*.example.com', Record::TYPE_SRV, rdata: 'sip.example.net', priority: 1, weight: 2, port: 443),
            new Record('www.example.com', Record::TYPE_A, rdata: '203.0.113.11'),
        ])]));
    }

    public function testAsksTheNextServerWhenOneStopsAnswering(): void
    {
        $records = [new Record('www.example.com', Record::TYPE_A, rdata: '203.0.113.10')];

        // The first answers for the zone, so it is used, and fails afterwards
        $this->assertSame(['www.example.com A 203.0.113.10'], $this->read([
            $this->client($records, failAfter: 1),
            $this->client($records, delay: 2000),
        ]));
    }

    public function testSkipsANameEveryServerRefuses(): void
    {
        $this->assertSame(['git.example.com CNAME git.corp.example.com'], $this->read([$this->client([
            new Record('git.example.com', Record::TYPE_CNAME, rdata: 'git.corp.example.com'),
        ], refuse: 'git.corp.example.com')]));
    }

    public function testFailsWhenNoServerAnswers(): void
    {
        $this->expectException(\RuntimeException::class);

        $this->read([$this->client([], failAfter: 0)]);
    }

    /**
     * @param list<Client> $clients
     * @return list<string>
     */
    private function read(array $clients): array
    {
        return array_map(
            fn (Record $record): string => "{$record->name} " . Record::typeCodeToName($record->type) . " {$record->rdata}",
            new Reader($clients)->read('Example.com.'),
        );
    }

    /**
     * A nameserver holding the records.
     *
     * @param list<Record> $records
     */
    private function client(array $records, ?int $failAfter = null, string $refuse = '', int $delay = 0): Client
    {
        $soa = new Record('example.com', Record::TYPE_SOA, ttl: 3600, rdata: 'ns1.example.net hostmaster.example.net 1 7200 3600 1209600 300');

        return new class (new Zone('example.com', $records, $soa), $failAfter, $refuse, $delay) extends Client {
            private int $queries = 0;

            public function __construct(private readonly Zone $zone, private readonly ?int $failAfter, private readonly string $refuse, private readonly int $delay)
            {
                parent::__construct(useTcp: true);
            }

            #[\Override]
            public function query(Message $message): Message
            {
                if ($this->failAfter !== null && $this->queries++ >= $this->failAfter) {
                    throw new \Exception('timed out');
                }
                usleep($this->delay);
                if ($message->questions[0]->name === $this->refuse) {
                    return Message::response($message->header, Message::RCODE_REFUSED, questions: $message->questions, authoritative: false);
                }

                return Resolver::lookup($message, $this->zone);
            }
        };
    }
}
