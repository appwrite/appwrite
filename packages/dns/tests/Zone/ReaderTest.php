<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests\Zone;

use PHPUnit\Framework\TestCase;
use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Zone;
use Utopia\DNS\Zone\Reader;
use Utopia\DNS\Zone\Resolver;

final class ZoneBatch extends Batch
{
    /** @var array<string, list<string>> names asked for by server */
    public array $asked = [];

    /**
     * @param list<string> $fail
     */
    public function __construct(private readonly Zone $zone, private readonly string $refuse, private readonly array $fail)
    {
        parent::__construct();
    }

    #[\Override]
    public function query(array $questions, float $timeout = 5): array
    {
        return array_map(function (array $asked): Message|\Throwable {
            [$server, $question] = $asked;
            $this->asked[$server][] = $question->name;
            if (\in_array("{$server} {$question->name}", $this->fail, true)) {
                return new \Exception('timed out');
            }
            $message = Message::query($question);
            if ($question->name === $this->refuse) {
                return Message::response($message->header, Message::RCODE_REFUSED, questions: $message->questions, authoritative: false);
            }

            return Resolver::lookup($message, $this->zone);
        }, $questions);
    }
}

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
        ], $this->read($this->batch([
            new Record('example.com', Record::TYPE_A, rdata: '203.0.113.10'),
            new Record('example.com', Record::TYPE_NS, rdata: 'ns1.example.net'),
            new Record('example.com', Record::TYPE_MX, rdata: 'in.example.com', priority: 10),
            new Record('in.example.com', Record::TYPE_A, rdata: '203.0.113.20'),
            new Record('shop.example.com', Record::TYPE_CNAME, rdata: 'shops.example.net'),
            new Record('_dmarc.example.com', Record::TYPE_TXT, rdata: 'v=DMARC1; p=none'),
            new Record('_sip._tls.example.com', Record::TYPE_SRV, rdata: 'sip.example.net', priority: 1, weight: 2, port: 443),
        ])));
    }

    public function testReadsADelegatedNameAsItsNameservers(): void
    {
        $this->assertSame(['dev.example.com NS ns1.example.net'], $this->read($this->batch([
            new Record('dev.example.com', Record::TYPE_NS, rdata: 'ns1.example.net'),
        ])));
    }

    public function testReadsAWildcardOnce(): void
    {
        $this->assertEqualsCanonicalizing([
            '*.example.com A 203.0.113.10',
            '*.example.com CAA 0 issue "letsencrypt.org"',
            '*.example.com SRV sip.example.net',
            'www.example.com A 203.0.113.11',
        ], $this->read($this->batch([
            new Record('*.example.com', Record::TYPE_A, rdata: '203.0.113.10'),
            new Record('*.example.com', Record::TYPE_CAA, rdata: '0 issue "letsencrypt.org"'),
            new Record('*.example.com', Record::TYPE_SRV, rdata: 'sip.example.net', priority: 1, weight: 2, port: 443),
            new Record('www.example.com', Record::TYPE_A, rdata: '203.0.113.11'),
        ])));
    }

    public function testAsksTheOtherServersWhatTheFirstFailsToAnswer(): void
    {
        $batch = $this->batch([
            new Record('www.example.com', Record::TYPE_A, rdata: '203.0.113.10'),
        ], fail: ['192.0.2.1 www.example.com']);

        $this->assertSame(['www.example.com A 203.0.113.10'], $this->read($batch, ['192.0.2.1', '192.0.2.2']));
        $this->assertSame(['example.com', 'www.example.com'], array_values(array_unique($batch->asked['192.0.2.2'])));
    }

    public function testSkipsANameEveryServerRefuses(): void
    {
        $this->assertSame(['git.example.com CNAME git.corp.example.com'], $this->read($this->batch([
            new Record('git.example.com', Record::TYPE_CNAME, rdata: 'git.corp.example.com'),
        ], refuse: 'git.corp.example.com')));
    }

    public function testFailsWhenNoServerAnswers(): void
    {
        $this->expectException(\RuntimeException::class);

        $this->read($this->batch([], fail: ['192.0.2.1 example.com']));
    }

    /**
     * @param list<string> $servers
     * @return list<string>
     */
    private function read(Batch $batch, array $servers = ['192.0.2.1']): array
    {
        return array_map(
            fn (Record $record): string => "{$record->name} " . Record::typeCodeToName($record->type) . " {$record->rdata}",
            new Reader($servers, $batch)->read('Example.com.'),
        );
    }

    /**
     * Nameservers holding the records.
     *
     * @param list<Record> $records
     * @param list<string> $fail "server name" pairs that get no answer
     */
    private function batch(array $records, string $refuse = '', array $fail = []): ZoneBatch
    {
        $soa = new Record('example.com', Record::TYPE_SOA, ttl: 3600, rdata: 'ns1.example.net hostmaster.example.net 1 7200 3600 1209600 300');

        return new ZoneBatch(new Zone('example.com', $records, $soa), $refuse, $fail);
    }
}
