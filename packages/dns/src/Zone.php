<?php

namespace Utopia\DNS;

use Utopia\DNS\Message\Record;

/**
 * An administrative unit containing DNS records for a domain and its subdomains.
 */
final readonly class Zone
{
    public string $name;

    /** @var list<Record> */
    public array $records;

    /**
     * @param string $name The zone domain name (usually apex)
     * @param list<Record> $records DNS records in this zone (excluding SOA). Identical records are kept once.
     * @param Record $soa The SOA record for this zone
     */
    public function __construct(
        string $name,
        array $records,
        public Record $soa,
    ) {
        if ($soa->type !== Record::TYPE_SOA) {
            throw new \InvalidArgumentException('SOA parameter must be a Record with TYPE_SOA');
        }

        $this->name = strtolower($name);
        if ($soa->name !== $this->name) {
            throw new \InvalidArgumentException("SOA record name must match zone name: expected '$this->name', got '$soa->name'");
        }

        $zoneSuffix = $this->name === '.' ? '.' : ".$this->name";

        // Validate that all records belong to the zone
        $unique = [];
        foreach ($records as $record) {
            if ($record->type === Record::TYPE_SOA) {
                throw new \InvalidArgumentException('SOA records should be passed as the $soa parameter, not in $records');
            }
            if ($this->name !== '.' && $record->name !== $this->name && !str_ends_with($record->name, $zoneSuffix)) {
                throw new \InvalidArgumentException(
                    "Record name '$record->name' does not belong to zone '$this->name'",
                );
            }

            // Keep one copy of identical records (RFC 2181 section 5): the one with the lowest
            // TTL (section 5.2). An unset priority, weight or port is encoded as 0, so it is 0 here.
            $key = implode("\0", [
                $record->name,
                $record->type,
                $record->class,
                $record->rdata,
                $record->priority ?? 0,
                $record->weight ?? 0,
                $record->port ?? 0,
            ]);
            if (!isset($unique[$key]) || $record->ttl < $unique[$key]->ttl) {
                $unique[$key] = $record;
            }
        }
        $this->records = array_values($unique);
    }

    /**
     * Check if the zone is authoritative for a given name: not at or below a delegation.
     */
    public function isAuthoritative(string $name): bool
    {
        return $this->delegation($name) === null;
    }

    /**
     * The name at or above $name whose NS records hand it to other nameservers, or null when this
     * zone answers for it. A delegation hides everything below it, so the one nearest the apex wins.
     */
    public function delegation(string $name): ?string
    {
        $delegation = null;
        foreach ($this->records as $record) {
            // NS records at the apex name this zone's own nameservers
            if ($record->type !== Record::TYPE_NS) {
                continue;
            }
            if ($record->name === $this->name) {
                continue;
            }
            if ($name !== $record->name && !str_ends_with($name, ".$record->name")) {
                continue;
            }
            if ($delegation === null || \strlen($record->name) < \strlen($delegation)) {
                $delegation = $record->name;
            }
        }

        return $delegation;
    }

    /**
     * Check if a name exists: it has records, or a name below it does (RFC 8020). The apex always exists.
     */
    public function exists(string $name): bool
    {
        return $name === $this->name
            || array_any($this->records, fn (Record $record): bool => $record->name === $name || str_ends_with($record->name, ".$name"));
    }
}
