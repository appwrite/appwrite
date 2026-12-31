<?php

namespace Utopia\DNS\Zone;

use Utopia\DNS\Message;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Zone;

final readonly class Resolver
{
    /**
     * Resolve DNS Record
     * Performs a DNS lookup within the zone for the given query.
     *
     * Implements the DNS resolution algorithm following these steps:
     * 1. Validates the query has a question section
     * 2. Refers delegated names to their own nameservers
     * 3. Answers from the name's own records, or from the wildcard that covers it
     *
     * Algorithm reference:
     * - Flowchart: https://www.usenix.org/sites/default/files/styles/article_embedded/public/tree.png
     * - Pseudocode: https://www.usenix.org/sites/default/files/styles/article_embedded/public/code.png
     *
     * @param Message $query The DNS query message containing the question to resolve.
     * @param Zone $zone The DNS zone containing the records to resolve.
     * @return Message The DNS response message with appropriate records and response code.
     *                 Returns FORMERR if query lacks a question section.
     *                 Returns NXDOMAIN if no matching records are found.
     */
    public static function lookup(Message $query, Zone $zone): Message
    {
        $question = $query->questions[0] ?? null;
        if ($question === null) {
            return Message::response(
                header: $query->header,
                responseCode: Message::RCODE_FORMERR,
                authoritative: true,
            );
        }

        // Names at or below a delegation belong to other nameservers. Only its DS record is ours (RFC 4035 section 3.1.4.1).
        $delegation = $zone->delegation($question->name);
        if ($delegation !== null && ($question->type !== Record::TYPE_DS || $question->name !== $delegation)) {
            return self::referral($query, $zone, $delegation);
        }

        // Step 1: Select best matching records for the query
        $records = self::records($question->name, $zone);

        if ($records === []) {
            // SOA is stored separately; if querying SOA at the zone apex, return it
            if ($question->type === Record::TYPE_SOA && $question->name === $zone->name) {
                return self::soaApexResponse($query, $zone);
            }

            // A name with no records of its own still exists when a name below it does
            return Message::response(
                header: $query->header,
                responseCode: $zone->exists($question->name) ? Message::RCODE_NOERROR : Message::RCODE_NXDOMAIN,
                questions: $query->questions,
                authority: [$zone->soa],
                authoritative: true,
            );
        }

        // Step 2: Exact match, or records synthesized from a wildcard
        return $records[0]->name === $question->name
            ? self::handleExactMatch($records, $query, $zone)
            : self::handleWildcardMatch($records, $query, $zone);
    }

    /**
     * The records, of every type, that answer a name: its own, or those of the wildcard that covers it
     *
     * @return list<Record>
     */
    public static function records(string $name, Zone $zone): array
    {
        // First, try exact match

        $exactMatches = array_filter(
            $zone->records,
            fn (\Utopia\DNS\Message\Record $r): bool => $r->name === $name,
        );

        if ($exactMatches !== []) {
            return array_values($exactMatches);
        }

        // No exact match - try wildcard matching
        // Find the closest enclosing wildcard
        $wildcardRecord = self::findClosestWildcard($name, $zone);

        if ($wildcardRecord instanceof \Utopia\DNS\Message\Record) {
            // Return all records at the wildcard name
            return array_values(array_filter(
                $zone->records,
                fn (\Utopia\DNS\Message\Record $r): bool => $r->name === $wildcardRecord->name,
            ));
        }

        return [];
    }

    /**
     * Find the wildcard that covers a query name with no records, at any depth below it (RFC 4592).
     *
     * A name that exists between the two hides the wildcard. The query name itself does not: when
     * only names below it have records, the wildcard directly above still answers for it. That
     * departs from RFC 4592, but zones rely on it.
     */
    private static function findClosestWildcard(string $questionName, Zone $zone): ?Record
    {
        $parts = explode('.', $questionName);
        $counter = \count($parts);

        for ($i = 1; $i < $counter; $i++) {
            $encloser = implode('.', \array_slice($parts, $i));

            foreach ($zone->records as $record) {
                if ($record->name === "*.$encloser") {
                    return $record;
                }
            }

            if ($zone->exists($encloser)) {
                return null;
            }
        }

        return null;
    }

    /**
     * Handle exact match case (E1, E2, E3 paths)
     *
     * @param list<Record> $records
     */
    private static function handleExactMatch(array $records, Message $query, Zone $zone): Message
    {
        $question = $query->questions[0] ?? throw new \RuntimeException('Not reachable');

        // SOA is stored separately in Zone; handle SOA queries at the zone apex
        if ($question->type === Record::TYPE_SOA && $question->name === $zone->name) {
            return self::soaApexResponse($query, $zone);
        }

        // Path E1: Exact match of type
        $exactTypeRecords = array_filter(
            $records,
            fn (\Utopia\DNS\Message\Record $r): bool => $r->type === $question->type,
        );

        if ($exactTypeRecords !== []) {
            // E1: Return exact type match (randomized for load balancing)
            return Message::response(
                header: $query->header,
                responseCode: Message::RCODE_NOERROR,
                questions: $query->questions,
                answers: self::randomizeRRSet(array_values($exactTypeRecords)),
                authoritative: true,
                recursionAvailable: false,
            );
        }

        // Check for CNAME
        $cnameRecords = array_filter($records, fn (\Utopia\DNS\Message\Record $r): bool => $r->type === Record::TYPE_CNAME);

        if ($cnameRecords !== []) {
            // E2: CNAME exists
            return Message::response(
                header: $query->header,
                responseCode: Message::RCODE_NOERROR,
                questions: $query->questions,
                answers: array_values($cnameRecords),
                authoritative: true,
                recursionAvailable: false,
            );
        }

        // E3: No matching type, no CNAME (NODATA)
        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            authority: [$zone->soa],
            authoritative: true,
            recursionAvailable: false,
        );
    }

    /**
     * Refer the query to the nameservers a name is delegated to, with the addresses this zone holds for them.
     */
    private static function referral(Message $query, Zone $zone, string $delegation): Message
    {
        $nameservers = array_values(array_filter(
            $zone->records,
            fn (Record $record): bool => $record->name === $delegation && $record->type === Record::TYPE_NS,
        ));
        $targets = array_map(fn (Record $record): string => strtolower(rtrim($record->rdata, '.')), $nameservers);

        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            authority: $nameservers,
            additional: array_values(array_filter(
                $zone->records,
                fn (Record $record): bool => \in_array($record->type, [Record::TYPE_A, Record::TYPE_AAAA], true)
                    && \in_array($record->name, $targets, true),
            )),
            authoritative: false,
            recursionAvailable: false,
        );
    }

    /**
     * Build an authoritative SOA answer for the zone apex.
     */
    private static function soaApexResponse(Message $query, Zone $zone): Message
    {
        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            answers: [$zone->soa],
            authoritative: true,
            recursionAvailable: false,
        );
    }

    /**
     * Randomize RRSet order for load balancing.
     *
     * Per RFC 2181 Section 5, the order of resource records within an RRSet
     * is not significant. By randomizing the order, we help distribute load
     * across multiple servers (e.g., multiple A records for the same name).
     *
     * @param list<Record> $records
     * @return list<Record>
     */
    private static function randomizeRRSet(array $records): array
    {
        if (\count($records) <= 1) {
            return $records;
        }

        // RFC 2181 Section 5: Order within RRSet is not significant
        // Randomization helps load balance across multiple A/AAAA records
        shuffle($records);
        return $records;
    }

    /**
     * Handle wildcard match case (W1, W2, W3 paths)
     *
     * @param list<Record> $records
     */
    private static function handleWildcardMatch(array $records, Message $query, Zone $zone): Message
    {
        $question = $query->questions[0] ?? throw new \RuntimeException('Not reachable');

        // W1: Exact type match in wildcard records
        $exactTypeRecords = array_filter(
            $records,
            fn (\Utopia\DNS\Message\Record $r): bool => $r->type === $question->type,
        );

        if ($exactTypeRecords !== []) {
            // Synthesize records with the query name (randomized for load balancing)
            $synthesizedRecords = array_map(
                fn ($r) => $r->withName($question->name),
                $exactTypeRecords,
            );

            return Message::response(
                header: $query->header,
                responseCode: Message::RCODE_NOERROR,
                questions: $query->questions,
                answers: self::randomizeRRSet(array_values($synthesizedRecords)),
                authoritative: true,
                recursionAvailable: false,
            );
        }

        // Check for CNAME
        $cnameRecords = array_filter($records, fn (\Utopia\DNS\Message\Record $r): bool => $r->type === Record::TYPE_CNAME);

        if ($cnameRecords !== []) {
            // W2: CNAME in wildcard
            $synthesizedRecords = array_map(
                fn ($r) => $r->withName($question->name),
                $cnameRecords,
            );

            return Message::response(
                header: $query->header,
                responseCode: Message::RCODE_NOERROR,
                questions: $query->questions,
                answers: array_values($synthesizedRecords),
                authoritative: true,
                recursionAvailable: false,
            );
        }

        // W3: No matching type in wildcard (NODATA)
        return Message::response(
            header: $query->header,
            responseCode: Message::RCODE_NOERROR,
            questions: $query->questions,
            authority: [$zone->soa],
            authoritative: true,
            recursionAvailable: false,
        );
    }
}
