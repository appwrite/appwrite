<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests\E2E;

use PHPUnit\Framework\TestCase;
use Utopia\DNS\Client;
use Utopia\DNS\DNSSEC\Keyset;
use Utopia\DNS\DNSSEC\PublicKey;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Domain;
use Utopia\DNS\Message\Edns;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

final class ClientTest extends TestCase
{
    public const int PORT = 5300;

    public function testTcpQueries(): void
    {
        $client = new Client('127.0.0.1', self::PORT, 5, true);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_A),
        ));

        $records = $response->answers;

        $this->assertCount(2, $records);
        $this->assertSame('dev2.appwrite.io', $records[0]->name);
        $this->assertSame(Record::TYPE_A, $records[0]->type);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(1800, $records[0]->ttl);
        // RRSet order is randomized for load balancing per RFC 2181
        $rdataValues = array_map(fn (\Utopia\DNS\Message\Record $r): string => $r->rdata, $records);
        $this->assertEqualsCanonicalizing(['142.6.0.1', '142.6.0.2'], $rdataValues);
    }

    public function testARecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('dev.appwrite.io', Record::TYPE_A),
        ));
        $records = $response->answers;

        $this->assertCount(1, $records);
        $this->assertInstanceOf(Record::class, $records[0]);
        $this->assertSame('dev.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(10, $records[0]->ttl);
        $this->assertSame(Record::TYPE_A, $records[0]->type);
        $this->assertSame('180.12.3.24', $records[0]->rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_A),
        ));
        $records = $response->answers;

        $this->assertCount(2, $records);
        $this->assertSame('dev2.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(1800, $records[0]->ttl);
        $this->assertSame(Record::TYPE_A, $records[0]->type);
        // RRSet order is randomized for load balancing per RFC 2181
        $rdataValues = array_map(fn (\Utopia\DNS\Message\Record $r): string => $r->rdata, $records);
        $this->assertEqualsCanonicalizing(['142.6.0.1', '142.6.0.2'], $rdataValues);

        $response = $client->query(Message::query(
            new Question('dev3.appwrite.io', Record::TYPE_A),
        ));
        $this->assertCount(0, $response->answers);
    }

    public function testAAAARecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('dev.appwrite.io', Record::TYPE_AAAA),
        ));
        $records = $response->answers;

        $this->assertCount(1, $records);
        $this->assertSame('dev.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(20, $records[0]->ttl);
        $this->assertSame(Record::TYPE_AAAA, $records[0]->type);
        $this->assertSame('2001:db8::ff00:42:8329', $records[0]->rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_AAAA),
        ));
        $records = $response->answers;

        $this->assertCount(2, $records);
        // RRSet order is randomized for load balancing per RFC 2181
        $rdataValues = array_map(fn (\Utopia\DNS\Message\Record $r): string => $r->rdata, $records);
        $this->assertEqualsCanonicalizing(['2001:db8::ff00:0:1', '2001:db8::ff00:0:2'], $rdataValues);

        $response = $client->query(Message::query(
            new Question('dev3.appwrite.io', Record::TYPE_AAAA),
        ));
        $this->assertCount(0, $response->answers);
    }

    public function testCnameRecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('alias.appwrite.io', Record::TYPE_CNAME),
        ));
        $records = $response->answers;

        $this->assertCount(1, $records);
        $this->assertSame('alias.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(30, $records[0]->ttl);
        $this->assertSame(Record::TYPE_CNAME, $records[0]->type);
        $this->assertSame('cloud.appwrite.io', $records[0]->rdata);

        $response = $client->query(Message::query(
            new Question('alias-missing.appwrite.io', Record::TYPE_CNAME),
        ));
        $records = $response->answers;

        $this->assertCount(0, $records);
    }

    public function testTxtRecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('dev.appwrite.io', Record::TYPE_TXT),
        ));
        $records = $response->answers;

        $this->assertCount(1, $records);
        $this->assertSame('dev.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(30, $records[0]->ttl);
        $this->assertSame(Record::TYPE_TXT, $records[0]->type);
        $this->assertSame('awesome-secret-key', $records[0]->rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_TXT),
        ));
        $this->assertCount(0, $response->answers);

        $response = $client->query(Message::query(
            new Question('dev3.appwrite.io', Record::TYPE_TXT),
        ));
        $this->assertCount(0, $response->answers);
    }

    public function testNsRecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('delegated.appwrite.io', Record::TYPE_NS),
        ));
        $this->assertCount(0, $response->answers);

        $authority = $response->authority;
        $this->assertCount(2, $authority);
        $this->assertSame('delegated.appwrite.io', $authority[0]->name);
        $this->assertSame(Record::CLASS_IN, $authority[0]->class);
        $this->assertSame(30, $authority[0]->ttl);
        $this->assertSame(Record::TYPE_NS, $authority[0]->type);
        $this->assertSame(Record::TYPE_NS, $authority[1]->type);
        $this->assertSame('ns1.test.io', $authority[0]->rdata);
        $this->assertSame('ns2.test.io', $authority[1]->rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_NS),
        ));
        $this->assertCount(0, $response->answers);
        $authority = $response->authority;
        $this->assertCount(1, $authority);
        $this->assertSame('appwrite.io', $authority[0]->name);
        $this->assertSame(Record::TYPE_SOA, $authority[0]->type);

        $response = $client->query(Message::query(
            new Question('dev3.appwrite.io', Record::TYPE_NS),
        ));
        $this->assertCount(0, $response->answers);
    }

    public function testCaaRecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('dev.appwrite.io', Record::TYPE_CAA),
        ));
        $records = $response->answers;

        $this->assertCount(1, $records);
        $this->assertSame('dev.appwrite.io', $records[0]->name);
        $this->assertSame(Record::CLASS_IN, $records[0]->class);
        $this->assertSame(Record::TYPE_CAA, $records[0]->type);

        $this->assertSame('0 issue "letsencrypt.org"', $records[0]->rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_CAA),
        ));
        $this->assertCount(0, $response->answers);

        $response = $client->query(Message::query(
            new Question('dev3.appwrite.io', Record::TYPE_CAA),
        ));
        $this->assertCount(0, $response->answers);
    }

    public function testSoaRecords(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $response = $client->query(Message::query(
            new Question('appwrite.io', Record::TYPE_SOA),
        ));
        $this->assertCount(0, $response->authority);

        $answers = $response->answers;
        $this->assertCount(1, $answers);
        $this->assertSame('appwrite.io', $answers[0]->name);
        $this->assertSame(Record::CLASS_IN, $answers[0]->class);
        $this->assertSame(30, $answers[0]->ttl);
        $this->assertSame(Record::TYPE_SOA, $answers[0]->type);

        $rdata = $answers[0]->rdata;
        $this->assertStringContainsString('ns1.appwrite.zone', $rdata);
        $this->assertStringContainsString('team.appwrite.io', $rdata);
        $this->assertStringContainsString('1 7200 1800 1209600 3600', $rdata);

        $response = $client->query(Message::query(
            new Question('dev2.appwrite.io', Record::TYPE_SOA),
        ));
        $answers = $response->answers;
        $this->assertCount(0, $answers);

        $authority = $response->authority;
        $this->assertCount(1, $authority);
        $this->assertSame('appwrite.io', $authority[0]->name);

        $rdata = $authority[0]->rdata;
        $this->assertStringContainsString('ns1.appwrite.zone', $rdata);
        $this->assertStringContainsString('team.appwrite.io', $rdata);
        $this->assertStringContainsString('1 7200 1800 1209600 3600', $rdata);
    }

    public function testInvalidServer(): void
    {
        try {
            new Client('not-ip-address', self::PORT);
            $this->fail('Expected invalid IP address exception');
        } catch (\Exception $e) {
            $this->assertSame('Server must be an IP address.', $e->getMessage());
        }

        try {
            new Client('ns1.digitalocean.com', self::PORT);
            $this->fail('Expected invalid IP address exception');
        } catch (\Exception $e) {
            $this->assertSame('Server must be an IP address.', $e->getMessage());
        }

        try {
            $client = new Client('172.64.52.210', self::PORT);
            $this->assertNotEmpty($client);
            $client = new Client('127.0.0.1', self::PORT);
            $this->assertNotEmpty($client);
        } catch (\Exception) {
            $this->fail('IPv4 threw unexpected error');
        }

        try {
            $client = new Client('::1', self::PORT);
            $this->assertNotEmpty($client);
            $client = new Client('2606:4700:52::ac40:34d2', self::PORT);
            $this->assertNotEmpty($client);
        } catch (\Exception) {
            $this->fail('IPv6 threw unexpected error');
        }
    }

    public function testTcpFallbackAfterUdpTruncation(): void
    {
        // Query for large.localhost TXT records - the response is large enough
        // to always trigger truncation over UDP (8 TXT records > 512 bytes)
        $question = new Question('large.localhost', Record::TYPE_TXT);
        $query = Message::query($question);

        // UDP query should be truncated (TC flag set) due to 512-byte limit
        $udpClient = new Client('127.0.0.1', self::PORT);
        $udpResponse = $udpClient->query($query);
        $this->assertTrue($udpResponse->header->truncated, 'UDP response should be truncated for large response');

        // TCP query should return full response without truncation
        $tcpClient = new Client('127.0.0.1', self::PORT, useTcp: true);
        $tcpResponse = $tcpClient->query($query);

        // TCP response should not be truncated
        $this->assertFalse($tcpResponse->header->truncated, 'TCP response should not be truncated');

        // TCP response should have all 8 TXT records from the zone file
        $this->assertCount(8, $tcpResponse->answers, 'TCP should return all 8 TXT records');

        // TCP response should have more answers than truncated UDP
        $this->assertGreaterThan(
            \count($udpResponse->answers),
            \count($tcpResponse->answers),
            'TCP should return more answers than truncated UDP',
        );
    }

    public function testSignedZone(): void
    {
        $client = new Client('127.0.0.1', self::PORT);
        $ask = fn (string $name, int $type, bool $dnssec = true): Message => $client->query(Message::query(
            new Question($name, $type),
            edns: new Edns(dnssec: $dnssec),
        ));

        $keys = $ask('signed.test', Record::TYPE_DNSKEY);
        $this->assertSame([Record::TYPE_DNSKEY, Record::TYPE_RRSIG], array_column($keys->answers, 'type'));
        $key = (string) hex2bin($keys->answers[0]->rdata);
        $this->assertSigned($keys->answers, $key);

        // EDNS is answered with EDNS, and signatures are sent only to clients that ask for them
        $this->assertTrue(Edns::fromMessage($keys)?->dnssec);
        $plain = $ask('signed.test', Record::TYPE_A, dnssec: false);
        $this->assertSame([Record::TYPE_A, Record::TYPE_A], array_column($plain->answers, 'type'));
        $this->assertFalse(Edns::fromMessage($plain)?->dnssec);
        $this->assertNull(Edns::fromMessage($client->query(Message::query(new Question('signed.test', Record::TYPE_A)))));

        foreach ([
            ['signed.test', Record::TYPE_A, [Record::TYPE_A, Record::TYPE_A, Record::TYPE_RRSIG]],
            ['www.signed.test', Record::TYPE_A, [Record::TYPE_CNAME, Record::TYPE_RRSIG]],
            // Only a name below this one has records: the wildcard above answers it
            ['empty.signed.test', Record::TYPE_A, [Record::TYPE_CNAME, Record::TYPE_RRSIG]],
            ['mail.signed.test', Record::TYPE_MX, [Record::TYPE_MX, Record::TYPE_RRSIG]],
        ] as [$name, $type, $expected]) {
            $response = $ask($name, $type);
            $this->assertSame($expected, array_column($response->answers, 'type'), $name);
            $this->assertSigned($response->answers, $key);
        }

        // What is missing is proven by listing what exists. A type left out here takes the name down:
        // resolvers reuse the proof to answer that type with nothing.
        $denial = [Record::TYPE_RRSIG, Record::TYPE_NSEC];
        foreach ([
            ['signed.test', Record::TYPE_TXT, [Record::TYPE_A, Record::TYPE_SOA, ...$denial, Record::TYPE_DNSKEY]],
            ['mail.signed.test', Record::TYPE_A, [Record::TYPE_MX, ...$denial]],
            ['name.empty.signed.test', Record::TYPE_A, $denial],
            ['missing.empty.signed.test', Record::TYPE_A, [...$denial, Record::TYPE_NXNAME]],
            ['child.signed.test', Record::TYPE_DS, [Record::TYPE_NS, ...$denial]],
            ['www.child.signed.test', Record::TYPE_A, [Record::TYPE_NS, ...$denial]],
        ] as [$name, $type, $expected]) {
            $response = $ask($name, $type);
            $this->assertSame(Message::RCODE_NOERROR, $response->header->responseCode, $name);
            $this->assertSame([], $response->answers, $name);
            $proof = array_values(array_filter($response->authority, fn (Record $record): bool => $record->type === Record::TYPE_NSEC));
            $this->assertCount(1, $proof, $name);
            $this->assertSame($expected, $this->types($proof[0]), $name);
            $this->assertSame(30, $proof[0]->ttl, $name);
            $this->assertSigned(\array_slice($response->authority, -2), $key);
        }

        // With a keyset, the main key signs only the keys, and the working key everything else
        $keys = $ask('keyset.test', Record::TYPE_DNSKEY)->answers;
        $this->assertSame([Record::TYPE_DNSKEY, Record::TYPE_DNSKEY, Record::TYPE_RRSIG], array_column($keys, 'type'));
        [$main, $working] = [(string) hex2bin($keys[0]->rdata), (string) hex2bin($keys[1]->rdata)];
        $this->assertSame([257, 256], [unpack('n', $main)[1] ?? null, unpack('n', $working)[1] ?? null]);
        $this->assertSigned($keys, $main);

        // Whoever stores a keyset can check it: one that was changed or belongs to another zone takes the domain offline
        $lines = ['keyset.test 3600', ...array_column($keys, 'rdata')];
        $keyset = Keyset::parse(implode("\n", $lines));
        $this->assertTrue($keyset->verify());
        $this->assertSame($main, $keyset->main()->public);
        $this->assertTrue($keyset->contains(PublicKey::fromRecord($keys[1])));
        foreach ([
            ['other.test 3600', $lines[1], $lines[2], $lines[3]],
            ['keyset.test 60', $lines[1], $lines[2], $lines[3]],
            [$lines[0], $lines[1], $lines[3]],
            [$lines[0], substr($lines[1], 0, -2), $lines[2], $lines[3]],
            [$lines[0], $lines[1], $lines[2], substr($lines[3], 0, -2) . ($lines[3][-1] === '0' ? '01' : '00')],
        ] as $changed) {
            $this->assertFalse(Keyset::parse(implode("\n", $changed))->verify(), $changed[0]);
        }
        $this->assertSigned($ask('keyset.test', Record::TYPE_A)->answers, $working);
        $this->assertSigned(\array_slice($ask('missing.keyset.test', Record::TYPE_A)->authority, -2), $working);
    }

    /**
     * Check the last record is a valid signature of the ones before it, with OpenSSL alone.
     *
     * @param array<Record> $records
     */
    private function assertSigned(array $records, string $key): void
    {
        $signature = array_pop($records);
        $this->assertInstanceOf(Record::class, $signature);
        $this->assertSame(Record::TYPE_RRSIG, $signature->type);
        $rdata = (string) hex2bin($signature->rdata);
        [$fields, $value] = [substr($rdata, 0, -64), substr($rdata, -64)];

        $set = array_map(fn (Record $record): string => $record->type === Record::TYPE_CNAME
            ? strtolower($record->encodeRdata())
            : $record->encodeRdata(), $records);
        sort($set, SORT_STRING);
        $data = $fields;
        foreach ($set as $item) {
            $data .= Domain::encode($signature->name) . pack('nnNn', $records[0]->type, Record::CLASS_IN, $signature->ttl, \strlen($item)) . $item;
        }

        $integers = '';
        foreach (str_split($value, 32) as $integer) {
            $integer = ltrim($integer, "\0");
            $integer = \ord($integer[0]) > 127 ? "\0" . $integer : $integer;
            $integers .= "\x02" . pack('C', \strlen($integer)) . $integer;
        }
        $header = (string) hex2bin('3059301306072a8648ce3d020106082a8648ce3d030107034200') . "\x04";
        $public = "-----BEGIN PUBLIC KEY-----\n" . base64_encode($header . substr($key, 4)) . "\n-----END PUBLIC KEY-----";

        $this->assertSame(1, openssl_verify($data, "\x30" . pack('C', \strlen($integers)) . $integers, $public, OPENSSL_ALGO_SHA256), $signature->name);
    }

    /**
     * Types listed by an NSEC record.
     *
     * @return list<int>
     */
    private function types(Record $proof): array
    {
        $rdata = (string) hex2bin($proof->rdata);
        for ($offset = 0; $rdata[$offset] !== "\0"; $offset += \ord($rdata[$offset]) + 1);

        $types = [];
        for ($offset++; $offset < \strlen($rdata); $offset += 2 + $length) {
            $length = \ord($rdata[$offset + 1]);
            for ($bit = 0; $bit < $length * 8; $bit++) {
                if ((\ord($rdata[$offset + 2 + ($bit >> 3)]) & (0x80 >> ($bit & 7))) !== 0) {
                    $types[] = \ord($rdata[$offset]) * 256 + $bit;
                }
            }
        }

        return $types;
    }
}
