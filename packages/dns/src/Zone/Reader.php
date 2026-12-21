<?php

declare(strict_types=1);

namespace Utopia\DNS\Zone;

use Utopia\DNS\Client;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

/**
 * Reads a zone from the nameservers serving it, for a zone nobody can transfer or export.
 *
 * DNS cannot list a zone, so this asks for the names zones usually hold, and for the names their
 * records point at. A name outside those is not found: only a zone file has every record.
 */
final class Reader
{
    private const array NAMES = [
        '@', 'www', 'api', 'app', 'admin', 'assets', 'auth', 'beta', 'blog', 'cdn', 'chat', 'cloud', 'cpanel', 'dashboard',
        'demo', 'dev', 'docs', 'email', 'files', 'forum', 'ftp', 'git', 'go', 'help', 'images', 'img', 'imap', 'intranet',
        'links', 'm', 'mail', 'media', 'mx', 'news', 'ns1', 'ns2', 'pop', 'portal', 'preview', 'remote', 'send', 'shop',
        'smtp', 'staging', 'static', 'status', 'store', 'support', 'test', 'vpn', 'webmail', 'wiki',
        'autoconfig', 'autodiscover', 'enterpriseenrollment', 'enterpriseregistration', 'lyncdiscover', 'sip',
    ];

    private const array TEXTS = [
        '_dmarc', '_mta-sts', '_smtp._tls', '_acme-challenge', '_github-pages-challenge', '_atproto', 'default._bimi',
        'default._domainkey', 'dkim._domainkey', 'google._domainkey', 'k1._domainkey', 'k2._domainkey', 'k3._domainkey',
        'mail._domainkey', 'mxvault._domainkey', 'pm._domainkey', 'protonmail._domainkey', 'protonmail2._domainkey',
        'protonmail3._domainkey', 'resend._domainkey', 's1._domainkey', 's2._domainkey', 'selector1._domainkey',
        'selector2._domainkey', 'sig1._domainkey', 'smtp._domainkey', 'zoho._domainkey', 'zmail._domainkey',
        'fm1._domainkey', 'fm2._domainkey', 'fm3._domainkey',
    ];

    private const array SERVICES = [
        '_autodiscover._tcp', '_caldavs._tcp', '_carddavs._tcp', '_imaps._tcp', '_minecraft._tcp', '_sip._tls',
        '_sip._tcp', '_sip._udp', '_sipfederationtls._tcp', '_submission._tcp', '_submissions._tcp', '_xmpp-client._tcp',
        '_xmpp-server._tcp',
    ];

    /** Asked for besides A. */
    private const array TYPES = [Record::TYPE_AAAA, Record::TYPE_MX, Record::TYPE_TXT, Record::TYPE_NS, Record::TYPE_CAA];

    /** Names followed from targets, so a zone that keeps pointing deeper cannot keep the copy running. */
    private const int MAX_FOLLOWED = 50;

    /** @var array<int, Client> */
    private array $clients;

    /**
     * @param list<Client> $clients one per nameserver address. Use TCP: an answer over UDP is cut at 512 bytes.
     *     Nameservers are chosen by whoever holds the zone, so check that the addresses are public first.
     */
    public function __construct(array $clients)
    {
        $this->clients = $clients;
    }

    /**
     * The records found, named in full. A wildcard is returned once, as `*.example.com`, and a name
     * delegated to other nameservers as its NS records.
     *
     * @return list<Record>
     *
     * @throws \RuntimeException When no nameserver answers, rather than returning part of the zone
     */
    public function read(string $zone): array
    {
        $zone = strtolower(rtrim($zone, '.'));
        $this->clients = $this->fastest($zone);

        // A name nobody would create only answers when the zone has a wildcard
        $wildcard = $this->ask($zone, 'utopia-' . bin2hex(random_bytes(8)), [...self::TYPES, Record::TYPE_SRV]);

        $names = [
            ...array_fill_keys(self::NAMES, self::TYPES),
            ...array_fill_keys(self::TEXTS, [Record::TYPE_TXT]),
            ...array_fill_keys(self::SERVICES, [Record::TYPE_SRV]),
        ];
        $found = ['*' => array_map(fn (Record $record): Record => $record->withName("*.{$zone}"), $wildcard)];
        $followed = 0;

        while ($names !== []) {
            $name = (string) array_key_first($names);
            $types = $names[$name];
            unset($names[$name]);

            $records = $this->ask($zone, $name, $types);

            // The wildcard already answers for a name that holds nothing of its own
            if ($this->values($records) === $this->values($wildcard, [Record::TYPE_A, Record::TYPE_CNAME, ...$types])) {
                $records = [];
            }
            $found[$name] = $records;

            foreach ($records as $record) {
                $target = strtolower($record->rdata);
                if (!\in_array($record->type, [Record::TYPE_CNAME, Record::TYPE_MX, Record::TYPE_NS, Record::TYPE_SRV], true) || !str_ends_with($target, ".{$zone}")) {
                    continue;
                }
                $target = substr($target, 0, -\strlen(".{$zone}"));
                if (!isset($found[$target]) && !isset($names[$target]) && $followed++ < self::MAX_FOLLOWED) {
                    $names[$target] = self::TYPES;
                }
            }
        }

        return array_merge(...array_values($found));
    }

    /**
     * What a name holds: its CNAME alone, the NS records delegating it elsewhere, or its A records and
     * every record of the given types.
     *
     * @param list<int> $types
     * @return list<Record>
     */
    private function ask(string $zone, string $name, array $types): array
    {
        $host = $name === '@' ? $zone : "{$name}.{$zone}";
        $found = [];

        foreach ([Record::TYPE_A, ...$types] as $type) {
            $message = $this->query(new Question($host, $type));
            if (!$message instanceof Message) {
                continue;
            }

            $own = fn (Record $record, int $type): bool => $record->type === $type && strtolower(rtrim($record->name, '.')) === $host;

            $cname = array_filter($message->answers, fn (Record $record): bool => $own($record, Record::TYPE_CNAME));
            if ($cname !== []) {
                return array_values($cname);
            }

            $delegation = array_filter($message->authority, fn (Record $record): bool => $own($record, Record::TYPE_NS));
            if ($name !== '@' && !$message->header->authoritative && $message->answers === [] && $delegation !== []) {
                return array_values($delegation);
            }

            if ($message->header->responseCode === Message::RCODE_NXDOMAIN) {
                return [];
            }

            array_push($found, ...array_filter($message->answers, fn (Record $record): bool => $own($record, $type)));
        }

        return $found;
    }

    /**
     * The answer of the first server that has one, or null when the name holds nothing here. An
     * unreachable server is not asked again.
     *
     * @throws \RuntimeException When the servers left cannot tell
     */
    private function query(Question $question): ?Message
    {
        $refused = false;
        foreach ($this->clients as $index => $client) {
            try {
                $message = $client->query(Message::query($question, recursionDesired: false));
            } catch (\InvalidArgumentException) {
                // Message refuses an empty answer without the SOA it should carry; some servers leave it out
                return null;
            } catch (\Throwable) {
                unset($this->clients[$index]);
                continue;
            }

            if (\in_array($message->header->responseCode, [Message::RCODE_NOERROR, Message::RCODE_NXDOMAIN], true)) {
                return $message;
            }
            $refused = $refused || $message->header->responseCode === Message::RCODE_REFUSED;
        }

        // Every server here answers for the zone, so a name they refuse is in a zone of its own
        if ($refused) {
            return null;
        }

        throw new \RuntimeException("No nameserver of the zone answered for '{$question->name}'.");
    }

    /**
     * The clients whose server answers for the zone, fastest first: reading asks hundreds of questions
     * one after another, and a zone's nameservers can be a continent apart.
     *
     * @return list<Client>
     */
    private function fastest(string $zone): array
    {
        $times = [];
        foreach ($this->clients as $index => $client) {
            $start = microtime(true);
            try {
                $message = $client->query(Message::query(new Question($zone, Record::TYPE_SOA), recursionDesired: false));
            } catch (\Throwable) {
                continue;
            }
            if ($message->header->responseCode === Message::RCODE_NOERROR) {
                $times[$index] = microtime(true) - $start;
            }
        }
        asort($times);

        return array_map(fn (int $index): Client => $this->clients[$index], array_keys($times));
    }

    /**
     * @param list<Record> $records
     * @param list<int>|null $types
     * @return list<string>
     */
    private function values(array $records, ?array $types = null): array
    {
        $values = [];
        foreach ($records as $record) {
            if ($types === null || \in_array($record->type, $types, true)) {
                $values[] = "{$record->type} {$record->priority} {$record->rdata}";
            }
        }
        sort($values);

        return $values;
    }
}
