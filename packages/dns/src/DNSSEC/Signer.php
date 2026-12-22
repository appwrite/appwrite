<?php

declare(strict_types=1);

namespace Utopia\DNS\DNSSEC;

use Utopia\DNS\Message;
use Utopia\DNS\Message\Domain;
use Utopia\DNS\Message\Edns;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Zone;
use Utopia\DNS\Zone\Resolver;

/**
 * Answers queries for a zone, signing each answer as it is made.
 *
 * What a zone does not have is proven with compact denial (RFC 9824): an NSEC record for just the
 * name asked, listing the types it has. The types come from the records the zone answers that name
 * with, so a proof never denies a type the next query would find.
 */
final readonly class Signer
{
    /** Signatures start in the past and outlive the answer, so resolvers with a wrong clock accept them. */
    private const int INCEPTION_OFFSET = 3600;
    private const int VALIDITY = 172800;

    /** Types whose record data holds names, signed in lowercase (RFC 4034 section 6.2, RFC 6840 section 5.1). */
    private const array NAME_TYPES = [
        Record::TYPE_NS,
        Record::TYPE_CNAME,
        Record::TYPE_SOA,
        Record::TYPE_PTR,
        Record::TYPE_MX,
        Record::TYPE_SRV,
    ];

    /**
     * @param Key $key Signs the zone's records
     * @param non-empty-list<Key> $published Keys the zone publishes, $key among them. A key is published before it
     *                             signs, and after it stops, while resolvers may hold the other.
     * @param int $ttl How long resolvers may keep the published keys, in seconds
     */
    public function __construct(
        private Key $key,
        private array $published,
        private int $ttl = 3600,
    ) {
        if (!array_any($published, fn (Key $candidate): bool => $candidate->public === $key->public)) {
            throw new \InvalidArgumentException('The signing key must be published');
        }
    }

    public function lookup(Message $query, Zone $zone): Message
    {
        $question = $query->questions[0] ?? null;
        $signed = Edns::fromMessage($query)->dnssec ?? false;

        // NXNAME only marks a missing name in a proof, and can't be asked for (RFC 9824 section 3.5)
        if ($question?->type === Record::TYPE_NXNAME) {
            return Message::response($query->header, Message::RCODE_FORMERR, $query->questions);
        }

        if ($question?->type === Record::TYPE_DNSKEY && $question->name === $zone->name) {
            $keys = array_map(fn (Key $key): Record => $key->toRecord($zone->name, $this->ttl), $this->published);

            return $this->answer($query, $signed
                ? [...$keys, ...array_map(fn (Key $key): Record => $this->signature($keys, $key, $zone), $this->published)]
                : $keys);
        }

        $response = Resolver::lookup($query, $zone);
        if ($question === null || !$signed) {
            return $response;
        }

        if (!$response->header->authoritative) {
            // A referral carries the delegation's DS records, or proves there are none. Its NS records are not ours to sign.
            $delegation = $response->authority[0]->name;
            $keys = array_values(array_filter($zone->records, fn (Record $record): bool => $record->name === $delegation && $record->type === Record::TYPE_DS));
            $keys = $keys === [] ? [$this->proof($delegation, [Record::TYPE_NS], $zone)] : $keys;

            return Message::response(
                header: $query->header,
                responseCode: $response->header->responseCode,
                questions: $query->questions,
                authority: [...$response->authority, ...$this->sign($keys, $zone)],
                additional: $response->additional,
            );
        }

        if ($response->answers !== [] && $question->type !== Record::TYPE_NSEC) {
            return $this->answer($query, $this->sign($response->answers, $zone));
        }

        $records = Resolver::records($question->name, $zone);
        if ($zone->delegation($question->name) !== null) {
            // The rest of a delegated name belongs to its own nameservers
            $records = array_values(array_filter($records, fn (Record $record): bool => $record->type === Record::TYPE_NS || $record->type === Record::TYPE_DS));
        }

        $types = array_map(fn (Record $record): int => $record->type, $records);
        if ($question->name === $zone->name) {
            array_push($types, Record::TYPE_SOA, Record::TYPE_DNSKEY);
        }
        if ($response->header->responseCode === Message::RCODE_NXDOMAIN) {
            $types = [Record::TYPE_NXNAME];
        }
        $proof = $this->proof($question->name, $types, $zone);

        if ($response->header->responseCode === Message::RCODE_NOERROR) {
            if ($question->type === Record::TYPE_NSEC) {
                return $this->answer($query, $this->sign([$proof], $zone));
            }

            // The proof lists signatures, and "any" type exists, so neither can be answered with nothing.
            // One set of records is enough (RFC 8482).
            if ($question->type === Record::TYPE_RRSIG || $question->type === Record::TYPE_ANY) {
                $first = $records[0] ?? $proof;
                $set = [$first, ...array_filter($records, fn (Record $record): bool => $record !== $first && $record->type === $first->type)];
                $set = $this->sign(array_map(fn (Record $record): Record => $record->withName($question->name), $set), $zone);

                return $this->answer($query, $question->type === Record::TYPE_ANY ? $set : \array_slice($set, -1));
            }
        }

        // Always NOERROR: the proof says whether the name exists (RFC 9824 section 3.1)
        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            authority: [
                ...$this->sign([$zone->soa->withTTL($this->negativeTTL($zone))], $zone),
                ...$this->sign([$proof], $zone),
            ],
            authoritative: true,
        );
    }

    /**
     * @param list<Record> $answers
     */
    private function answer(Message $query, array $answers): Message
    {
        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            answers: $answers,
            authoritative: true,
        );
    }

    /**
     * The records, which share a name and type, followed by their signature.
     *
     * @param non-empty-list<Record> $records
     * @return non-empty-list<Record>
     */
    private function sign(array $records, Zone $zone): array
    {
        // One signature covers one TTL, so the records share the lowest (RFC 2181 section 5.2)
        $ttl = min(array_map(fn (Record $record): int => $record->ttl, $records));
        $records = array_map(fn (Record $record): Record => $record->withTTL($ttl), $records);

        return [...$records, $this->signature($records, $this->key, $zone)];
    }

    /**
     * RRSIG record over a set of records (RFC 4034 section 3).
     *
     * @param non-empty-list<Record> $records
     */
    private function signature(array $records, Key $key, Zone $zone): Record
    {
        [$first] = $records;
        $name = Domain::encode($first->name);
        // The root and a leading wildcard label are not counted
        $labels = explode('.', $first->name);
        if ($labels[0] === '*' || $labels[0] === '') {
            array_shift($labels);
        }
        $now = time();

        $fields = pack(
            'nCCNNNn',
            $first->type,
            Key::ALGORITHM,
            \count($labels),
            $first->ttl,
            $now + self::VALIDITY,
            $now - self::INCEPTION_OFFSET,
            $key->tag,
        ) . Domain::encode($zone->name);

        $set = array_map(fn (Record $record): string => \in_array($record->type, self::NAME_TYPES, true)
            ? $record->withRdata(strtolower($record->rdata))->encodeRdata()
            : $record->encodeRdata(), $records);
        sort($set, SORT_STRING);

        $data = $fields;
        foreach (array_unique($set) as $rdata) {
            $data .= $name . pack('nnNn', $first->type, $first->class, $first->ttl, \strlen($rdata)) . $rdata;
        }

        return new Record($first->name, Record::TYPE_RRSIG, $first->class, $first->ttl, bin2hex($fields . $key->sign($data)));
    }

    /**
     * NSEC record listing the types a name has.
     *
     * @param list<int> $types
     */
    private function proof(string $name, array $types, Zone $zone): Record
    {
        $encoded = Domain::encode($name);

        // The next name is the first possible one after this name. At a delegation, that would deny
        // names that exist below it, so it is the first one after those (RFC 9824 section 3.4).
        $delegated = $name !== $zone->name && \in_array(Record::TYPE_NS, $types, true);
        $length = \ord($encoded[0]);
        $next = $delegated
            ? pack('C', $length + 1) . substr($encoded, 1, $length) . "\x00" . substr($encoded, $length + 1)
            : "\x01\x00" . $encoded;

        // No room for another byte: the next label of the same length
        if (\strlen($next) > Domain::MAX_DOMAIN_NAME_LEN || ($delegated && $length === Domain::MAX_LABEL_LEN)) {
            $next = $encoded;
            $next = substr_replace($next, pack('C', \ord($next[$length]) + 1), $length, 1);
        }

        return new Record(
            $name,
            Record::TYPE_NSEC,
            ttl: $this->negativeTTL($zone),
            rdata: bin2hex($next . self::bitmap([...$types, Record::TYPE_RRSIG, Record::TYPE_NSEC])),
        );
    }

    /**
     * How long resolvers keep an answer that something is missing: the lower of the SOA's TTL and
     * minimum (RFC 9077).
     */
    private function negativeTTL(Zone $zone): int
    {
        $fields = preg_split('/\s+/', trim($zone->soa->rdata)) ?: [];

        return min($zone->soa->ttl, (int) ($fields[6] ?? $zone->soa->ttl));
    }

    /**
     * Encode types as an NSEC type bitmap (RFC 4034 section 4.1.2).
     *
     * @param non-empty-list<int> $types
     */
    private static function bitmap(array $types): string
    {
        $windows = [];
        foreach ($types as $type) {
            $window = $type >> 8;
            $byte = ($type & 0xFF) >> 3;
            $windows[$window] = str_pad($windows[$window] ?? '', $byte + 1, "\0");
            $windows[$window] = substr_replace($windows[$window], $windows[$window][$byte] | pack('C', 0x80 >> ($type & 7)), $byte, 1);
        }
        ksort($windows);

        $bitmap = '';
        foreach ($windows as $window => $bits) {
            $bitmap .= pack('CC', $window, \strlen($bits)) . $bits;
        }

        return $bitmap;
    }
}
