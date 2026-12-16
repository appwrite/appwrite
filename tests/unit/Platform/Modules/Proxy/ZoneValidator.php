<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Proxy;

use Utopia\DNS\Message\Record;
use Utopia\Validator\Validator;

/**
 * DNS validator answering from an in-memory zone, so rule verification runs
 * without a resolver and without the coroutines the real validator fans out over.
 */
final class ZoneValidator extends Validator
{
    /**
     * @var array<string, array<int, array<string>>> Records of the zone, by name then by type
     */
    public static array $zone = [];

    /**
     * @var array<int> Record types the resolvers cannot answer at all
     */
    public static array $unresolvable = [];

    /**
     * @var array<string>
     */
    public array $records = [];

    public int $count = 0;

    public string $reason = '';

    /**
     * @param array<string> $dnsServers
     */
    public function __construct(private string $target, private int $type = Record::TYPE_CNAME, private array $dnsServers = [])
    {
    }

    public function getDescription(): string
    {
        if ($this->reason !== '') {
            return $this->reason;
        }

        return 'Resolvers ' . \implode(',', $this->dnsServers) . ' found no ' . $this->type . ' record of value ' . $this->target . '.';
    }

    public function isValid(mixed $value): bool
    {
        $this->records = [];
        $this->count = 0;
        $this->reason = '';

        // A query the resolvers cannot answer leaves no records behind, exactly
        // like a name that genuinely has none, and says so only through the reason
        if (\in_array($this->type, self::$unresolvable, true)) {
            $this->reason = 'DNS query failed.';

            return false;
        }

        $this->records = \is_string($value) ? (self::$zone[$value][$this->type] ?? []) : [];
        $this->count = \count($this->records);

        return \in_array($this->target, $this->records, true);
    }

    public function isArray(): bool
    {
        return false;
    }

    public function getType(): string
    {
        return self::TYPE_STRING;
    }
}
