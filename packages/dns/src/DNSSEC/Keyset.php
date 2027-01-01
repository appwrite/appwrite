<?php

declare(strict_types=1);

namespace Utopia\DNS\DNSSEC;

use Closure;
use Utopia\DNS\Message\Record;

/**
 * The keys a zone publishes, signed by its main key ahead of time.
 *
 * The parent's DS record names the main key, which can stay in a KMS. Its signature here tells resolvers
 * to trust the working keys, which sign the zone's records, until it expires. After that they reject the
 * whole zone, so a new keyset has to replace it well before.
 */
final readonly class Keyset
{
    private const int EXPIRATION_OFFSET = 8;

    /** When resolvers stop accepting the keyset, as a Unix timestamp. */
    public int $expiresAt;

    /**
     * @param non-empty-list<Record> $keys
     */
    private function __construct(
        public string $zone,
        public array $keys,
        public Record $signature,
    ) {
        $fields = unpack('Nexpiration', (string) hex2bin($signature->rdata), self::EXPIRATION_OFFSET);
        $this->expiresAt = \is_array($fields) && \is_int($fields['expiration']) ? $fields['expiration'] : 0;
    }

    /**
     * @param list<PublicKey> $working Keys that sign records. A key is published before it signs, and after it
     *                                 stops, while resolvers may hold the other.
     * @param Closure(string): string $sign Signs data with the main key: ECDSA with SHA-256, DER encoded, as KMSs do
     * @param int $ttl How long resolvers may keep the keys, in seconds
     * @param int $validity How long resolvers accept the signature, in seconds
     * @throws \RuntimeException when the signature is not the main key's
     */
    public static function sign(string $zone, PublicKey $main, array $working, Closure $sign, int $ttl = 3600, int $validity = 604800): self
    {
        $zone = strtolower($zone);
        $keys = array_map(fn (PublicKey $key): Record => $key->toRecord($zone, $ttl), [$main, ...$working]);

        return new self($zone, $keys, Signature::record($keys, $main->tag, $zone, $validity, function (string $data) use ($main, $sign): string {
            $der = $sign($data);
            // Resolvers would reject the zone
            if (!$main->verify($data, $der)) {
                throw new \RuntimeException('The keyset was not signed by the main key');
            }

            return Signature::fromDer($der);
        }));
    }

    /**
     * Load a keyset that toString() stored.
     */
    public static function parse(string $stored): self
    {
        $lines = explode("\n", $stored);
        [$zone, $ttl] = [...explode(' ', array_shift($lines)), ''];
        $signature = array_pop($lines) ?? '';
        if (!ctype_digit($ttl) || $lines === [] || !array_all([...$lines, $signature], fn (string $line): bool => \strlen($line) > 2 * self::EXPIRATION_OFFSET + 8 && \strlen($line) % 2 === 0 && ctype_xdigit($line))) {
            throw new \InvalidArgumentException('Invalid DNSSEC keyset');
        }

        return new self(
            $zone,
            array_map(fn (string $rdata): Record => new Record($zone, Record::TYPE_DNSKEY, ttl: (int) $ttl, rdata: $rdata), $lines),
            new Record($zone, Record::TYPE_RRSIG, ttl: (int) $ttl, rdata: $signature),
        );
    }

    /**
     * The keyset for storage. It holds nothing secret.
     */
    public function toString(): string
    {
        return implode("\n", [
            "{$this->zone} {$this->signature->ttl}",
            ...array_map(fn (Record $key): string => $key->rdata, $this->keys),
            $this->signature->rdata,
        ]);
    }

    /**
     * The main key, which the parent's DS record has to name.
     */
    public function main(): PublicKey
    {
        return PublicKey::fromRecord($this->keys[0]);
    }

    /**
     * Whether resolvers accept the keyset now, once they trust its main key. parse() doesn't check this.
     */
    public function verify(): bool
    {
        try {
            return Signature::verify($this->signature, $this->keys, $this->main(), $this->zone);
        } catch (\InvalidArgumentException) {
            return false;
        }
    }

    public function contains(Key|PublicKey $key): bool
    {
        return array_any($this->keys, fn (Record $record): bool => $record->rdata === bin2hex($key->public));
    }
}
