<?php

declare(strict_types=1);

namespace Utopia\DNS\Message;

use Utopia\DNS\Message;

/**
 * The EDNS(0) options of a message (RFC 6891), carried by an OPT record in its additional section.
 */
final readonly class Edns
{
    public const int VERSION = 0;

    private const int FLAG_DNSSEC_OK = 0x8000;

    /**
     * @param int $size Largest UDP message the sender can receive
     * @param bool $dnssec Whether the sender wants DNSSEC records (the DO flag)
     * @param int $extendedResponseCode The high bits of a response code above 15
     */
    public function __construct(
        public int $size = Message::MAX_EDNS_SIZE,
        public bool $dnssec = false,
        public int $version = self::VERSION,
        public int $extendedResponseCode = 0,
    ) {
    }

    public static function fromMessage(Message $message): ?self
    {
        $record = array_find($message->additional, fn (Record $record): bool => $record->type === Record::TYPE_OPT);
        if ($record === null) {
            return null;
        }

        // An OPT record's class is the sender's size, and its TTL the version and flags
        return new self(
            size: $record->class,
            dnssec: ($record->ttl & self::FLAG_DNSSEC_OK) !== 0,
            version: ($record->ttl >> 16) & 0xFF,
            extendedResponseCode: ($record->ttl >> 24) & 0xFF,
        );
    }

    public function toRecord(): Record
    {
        return new Record(
            name: '',
            type: Record::TYPE_OPT,
            class: $this->size,
            ttl: ($this->extendedResponseCode << 24) | ($this->version << 16) | ($this->dnssec ? self::FLAG_DNSSEC_OK : 0),
        );
    }
}
