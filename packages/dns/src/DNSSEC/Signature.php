<?php

declare(strict_types=1);

namespace Utopia\DNS\DNSSEC;

use Closure;
use Utopia\DNS\Message\Domain;
use Utopia\DNS\Message\Record;

/**
 * Makes and checks RRSIG records (RFC 4034 section 3).
 */
final readonly class Signature
{
    /** Signatures start in the past, so resolvers with a slow clock accept them. */
    private const int INCEPTION_OFFSET = 3600;

    private const int INTEGER_LENGTH = 32;

    /** Where the expiration and inception are in the record data. */
    private const int TIMES_OFFSET = 8;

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
     * RRSIG record over a set of records.
     *
     * @param non-empty-list<Record> $records Share a name, type and TTL
     * @param int $tag The signing key's
     * @param int $validity How long resolvers accept the signature, in seconds
     * @param Closure(string): string $sign Returns the two 32-byte integers DNSSEC uses
     */
    public static function record(array $records, int $tag, string $zone, int $validity, Closure $sign): Record
    {
        [$first] = $records;
        $now = time();
        $fields = self::fields($first, $tag, $zone, $now + $validity, $now - self::INCEPTION_OFFSET);

        return new Record($first->name, Record::TYPE_RRSIG, $first->class, $first->ttl, bin2hex($fields . $sign(self::data($fields, $records))));
    }

    /**
     * Whether resolvers accept the RRSIG record now, as this key's signature over the records.
     *
     * @param non-empty-list<Record> $records Share a name, type and TTL
     */
    public static function verify(Record $signature, array $records, PublicKey $key, string $zone): bool
    {
        $rdata = (string) hex2bin($signature->rdata);
        $times = \strlen($rdata) < self::TIMES_OFFSET + 8 ? false : unpack('Nexpiration/Ninception', $rdata, self::TIMES_OFFSET);
        if (!\is_array($times) || !\is_int($times['expiration']) || !\is_int($times['inception'])) {
            return false;
        }

        $now = time();
        $fields = self::fields($records[0], $key->tag, $zone, $times['expiration'], $times['inception']);

        return $times['inception'] <= $now
            && $now < $times['expiration']
            && \strlen($rdata) === \strlen($fields) + 2 * self::INTEGER_LENGTH
            && str_starts_with($rdata, $fields)
            && $key->verify(self::data($fields, $records), self::toDer(substr($rdata, \strlen($fields))));
    }

    /**
     * What the record says about the signature, which is signed too.
     */
    private static function fields(Record $first, int $tag, string $zone, int $expiration, int $inception): string
    {
        // The root and a leading wildcard label are not counted
        $labels = explode('.', $first->name);
        if ($labels[0] === '*' || $labels[0] === '') {
            array_shift($labels);
        }

        return pack(
            'nCCNNNn',
            $first->type,
            Key::ALGORITHM,
            \count($labels),
            $first->ttl,
            $expiration,
            $inception,
            $tag,
        ) . Domain::encode($zone);
    }

    /**
     * What the key signs.
     *
     * @param non-empty-list<Record> $records
     */
    private static function data(string $fields, array $records): string
    {
        [$first] = $records;
        $name = Domain::encode($first->name);
        $set = array_map(fn (Record $record): string => \in_array($record->type, self::NAME_TYPES, true)
            ? $record->withRdata(strtolower($record->rdata))->encodeRdata()
            : $record->encodeRdata(), $records);
        sort($set, SORT_STRING);

        $data = $fields;
        foreach (array_unique($set) as $rdata) {
            $data .= $name . pack('nnNn', $first->type, $first->class, $first->ttl, \strlen($rdata)) . $rdata;
        }

        return $data;
    }

    /**
     * The two 32-byte integers DNSSEC uses, from the DER encoding of OpenSSL and KMSs.
     */
    public static function fromDer(string $der): string
    {
        // SEQUENCE { INTEGER r, INTEGER s }, each under 128 bytes, so every length is one byte
        $length = \ord($der[3]);

        return self::pad(substr($der, 4, $length)) . self::pad(substr($der, 6 + $length));
    }

    private static function toDer(string $integers): string
    {
        $der = '';
        foreach (str_split($integers, self::INTEGER_LENGTH) as $integer) {
            $integer = ltrim($integer, "\0");
            // A leading bit of 1 would make the integer negative
            $integer = $integer === '' || \ord($integer[0]) > 127 ? "\0" . $integer : $integer;
            $der .= "\x02" . pack('C', \strlen($integer)) . $integer;
        }

        return "\x30" . pack('C', \strlen($der)) . $der;
    }

    private static function pad(string $integer): string
    {
        return str_pad(ltrim($integer, "\0"), self::INTEGER_LENGTH, "\0", STR_PAD_LEFT);
    }
}
