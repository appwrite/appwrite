<?php

declare(strict_types=1);

namespace Utopia\DNS\Zone;

use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

/**
 * Reads a zone from the nameservers serving it, for a zone nobody can transfer or export.
 *
 * DNS cannot list a zone, so this asks for the names zones usually hold, and for the names their
 * records point at. A name outside those is not found: only a zone file has every record.
 */
final readonly class Reader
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

    /** Seconds a server has to show it is up. Enough for one lost packet to be sent again. */
    private const float PROBE_TIMEOUT = 2.5;

    /** Names followed from targets, so a zone that keeps pointing deeper cannot keep the copy running. */
    private const int MAX_FOLLOWED = 50;

    /**
     * @param list<string> $servers addresses of the zone's nameservers. Nameservers are chosen by whoever
     *     holds the zone, so check that the addresses are public first.
     */
    public function __construct(
        private array $servers,
        private Batch $batch = new Batch(),
    ) {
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
        $servers = $this->up($zone);

        // A name nobody would create only answers when the zone has a wildcard
        $probe = 'utopia-' . bin2hex(random_bytes(8));
        $names = [
            $probe => [...self::TYPES, Record::TYPE_SRV],
            ...array_fill_keys(self::NAMES, self::TYPES),
            ...array_fill_keys(self::TEXTS, [Record::TYPE_TXT]),
            ...array_fill_keys(self::SERVICES, [Record::TYPE_SRV]),
        ];
        $wildcard = [];
        $found = [];
        $followed = 0;

        while ($names !== []) {
            $answers = $this->lookup($servers, $zone, $names);
            if (isset($answers[$probe])) {
                $wildcard = $answers[$probe];
                $found['*'] = array_map(fn (Record $record): Record => $record->withName("*.{$zone}"), $wildcard);
                unset($answers[$probe]);
            }

            $next = [];
            foreach ($answers as $name => $records) {
                // The wildcard already answers for a name that holds nothing of its own
                if ($this->values($records) === $this->values($wildcard, [Record::TYPE_A, Record::TYPE_CNAME, ...$names[$name]])) {
                    $records = [];
                }
                $found[$name] = $records;

                foreach ($records as $record) {
                    $target = strtolower($record->rdata);
                    if (!\in_array($record->type, [Record::TYPE_CNAME, Record::TYPE_MX, Record::TYPE_NS, Record::TYPE_SRV], true) || !str_ends_with($target, ".{$zone}")) {
                        continue;
                    }
                    $target = substr($target, 0, -\strlen(".{$zone}"));
                    if (!isset($found[$target]) && !isset($names[$target]) && !isset($next[$target]) && $followed++ < self::MAX_FOLLOWED) {
                        $next[$target] = self::TYPES;
                    }
                }
            }
            $names = $next;
        }

        return array_merge(...array_values($found));
    }

    /**
     * What each name holds: its CNAME alone, the NS records delegating it elsewhere, or its A records
     * and every record of the given types. A is asked first, as it tells which names need no more.
     *
     * @param list<string> $servers
     * @param array<array-key, list<int>> $names types to ask for by name
     * @return array<array-key, list<Record>>
     */
    private function lookup(array $servers, string $zone, array $names): array
    {
        $found = [];
        $rest = [];

        foreach ([true, false] as $first) {
            $questions = [];
            foreach ($names as $name => $types) {
                foreach ($first ? [Record::TYPE_A] : $rest[$name] ?? [] as $type) {
                    $questions[] = [$name, new Question($name === '@' ? $zone : "{$name}.{$zone}", $type)];
                }
            }

            foreach ($this->ask($servers, array_column($questions, 1)) as $index => $message) {
                [$name, $question] = $questions[$index];
                $found[$name] ??= [];
                [$records, $complete] = $this->records($message, $question, $name === '@');
                if ($complete) {
                    $found[$name] = $records;
                    continue;
                }
                array_push($found[$name], ...$records);
                if ($first) {
                    $rest[$name] = $names[$name];
                }
            }
        }

        return $found;
    }

    /**
     * The records a message holds for its question, and whether they are all the name has.
     *
     * @return array{list<Record>, bool}
     */
    private function records(?Message $message, Question $question, bool $apex): array
    {
        if (!$message instanceof Message) {
            return [[], false];
        }

        $own = fn (Record $record, int $type): bool => $record->type === $type && strtolower(rtrim($record->name, '.')) === $question->name;

        $cname = array_values(array_filter($message->answers, fn (Record $record): bool => $own($record, Record::TYPE_CNAME)));
        if ($cname !== []) {
            return [$cname, true];
        }

        $delegation = array_values(array_filter($message->authority, fn (Record $record): bool => $own($record, Record::TYPE_NS)));
        if (!$apex && !$message->header->authoritative && $message->answers === [] && $delegation !== []) {
            return [$delegation, true];
        }

        return [
            array_values(array_filter($message->answers, fn (Record $record): bool => $own($record, $question->type))),
            $message->header->responseCode === Message::RCODE_NXDOMAIN,
        ];
    }

    /**
     * The answer to each question, or null when the name holds nothing here. The first server is asked
     * everything, and the others only what it could not answer.
     *
     * @param list<string> $servers
     * @param list<Question> $questions
     * @return array<int, ?Message> in the order of the questions
     *
     * @throws \RuntimeException When no server can tell
     */
    private function ask(array $servers, array $questions): array
    {
        $answers = [];
        $refused = [];

        // Twice, as a busy server can drop a connection it would accept a moment later
        foreach ([...$servers, ...$servers] as $index => $server) {
            $left = array_diff_key($questions, $answers, $index < \count($servers) ? [] : $refused);
            if ($left === []) {
                break;
            }

            foreach ($this->batch->query(array_map(fn (Question $question): array => [$server, $question], $left)) as $key => $message) {
                if ($message instanceof \InvalidArgumentException) {
                    // Message refuses an empty answer without the SOA it should carry; some servers leave it out
                    $answers[$key] = null;
                } elseif ($message instanceof Message && \in_array($message->header->responseCode, [Message::RCODE_NOERROR, Message::RCODE_NXDOMAIN], true)) {
                    $answers[$key] = $message;
                } elseif ($message instanceof Message && $message->header->responseCode === Message::RCODE_REFUSED) {
                    $refused[$key] = null;
                }
            }
        }

        // Every server here answers for the zone, so a name they refuse is in a zone of its own
        $answers += $refused;
        foreach (array_diff_key($questions, $answers) as $question) {
            throw new \RuntimeException("No nameserver of the zone answered for '{$question->name}'.");
        }
        ksort($answers);

        return $answers;
    }

    /**
     * The servers that answer for the zone, fastest first, as they can be a continent apart.
     *
     * @return list<string>
     *
     * @throws \RuntimeException When there is none
     */
    private function up(string $zone): array
    {
        $question = new Question($zone, Record::TYPE_SOA);
        $answers = array_filter(
            $this->batch->query(array_map(fn (string $server): array => [$server, $question], $this->servers), self::PROBE_TIMEOUT),
            fn (Message|\Throwable $message): bool => $message instanceof Message && $message->header->responseCode === Message::RCODE_NOERROR,
        );
        if ($answers === []) {
            throw new \RuntimeException("No nameserver answered for '{$zone}'.");
        }

        return array_map(fn (int $index): string => $this->servers[$index], array_keys($answers));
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
