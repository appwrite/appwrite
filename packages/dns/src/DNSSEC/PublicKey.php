<?php

declare(strict_types=1);

namespace Utopia\DNS\DNSSEC;

use Utopia\DNS\Message\Domain;
use Utopia\DNS\Message\Record;

/**
 * The half of a zone's key that everyone may see. A main key kept in a KMS has only this half here.
 */
final readonly class PublicKey
{
    /** What comes before the point in a P-256 public key (SubjectPublicKeyInfo, RFC 5480). */
    private const string HEADER = "\x30\x59\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x03\x42\x00\x04";
    private const int POINT_LENGTH = 64;
    private const int PROTOCOL = 3;
    /** Bytes before the point in wire format. */
    private const int PREFIX_LENGTH = 4;

    /** The key as the zone publishes it, in wire format. */
    public string $public;

    /** Short number that signatures and DS records find the key by (RFC 4034 appendix B). */
    public int $tag;

    /**
     * @param string $point The key's two 32-byte coordinates
     * @param int $flags Key::MAIN or Key::WORKING
     */
    public function __construct(private string $point, int $flags = Key::MAIN)
    {
        if (\strlen($point) !== self::POINT_LENGTH) {
            throw new \InvalidArgumentException('DNSSEC key must be a P-256 public key');
        }

        $this->public = pack('nCC', $flags, self::PROTOCOL, Key::ALGORITHM) . $point;

        $sum = 0;
        foreach (str_split($this->public) as $i => $byte) {
            $sum += $i % 2 === 0 ? \ord($byte[0]) << 8 : \ord($byte[0]);
        }
        $this->tag = ($sum + ($sum >> 16)) & 0xFFFF;
    }

    /**
     * @param string $pem The public key, PEM encoded
     */
    public static function fromPem(string $pem, int $flags = Key::MAIN): self
    {
        $lines = array_filter(explode("\n", $pem), fn (string $line): bool => !str_starts_with($line, '-----'));
        $data = (string) base64_decode(implode('', $lines), true);
        if (!str_starts_with($data, self::HEADER)) {
            throw new \InvalidArgumentException('DNSSEC key must be a P-256 public key');
        }

        return new self(substr($data, \strlen(self::HEADER)), $flags);
    }

    /**
     * @param Record $record DNSKEY record, as toRecord() returns it
     */
    public static function fromRecord(Record $record): self
    {
        $data = (string) hex2bin($record->rdata);
        $flags = \strlen($data) === self::PREFIX_LENGTH + self::POINT_LENGTH ? unpack('n', $data)[1] ?? null : null;
        if (!\is_int($flags) || substr($data, 2, 2) !== pack('CC', self::PROTOCOL, Key::ALGORITHM)) {
            throw new \InvalidArgumentException('DNSSEC key must be a P-256 public key');
        }

        return new self(substr($data, self::PREFIX_LENGTH), $flags);
    }

    /**
     * SHA-256 digest of the key, which the parent zone publishes in the DS record (RFC 4509). Uppercase hex.
     */
    public function digest(string $zone): string
    {
        return strtoupper(hash('sha256', Domain::encode(strtolower($zone)) . $this->public));
    }

    public function toRecord(string $zone, int $ttl): Record
    {
        return new Record($zone, Record::TYPE_DNSKEY, ttl: $ttl, rdata: bin2hex($this->public));
    }

    /**
     * Whether this key signed the data.
     *
     * @param string $signature DER encoded, as OpenSSL and KMSs return it
     */
    public function verify(string $data, string $signature): bool
    {
        $pem = "-----BEGIN PUBLIC KEY-----\n" . chunk_split(base64_encode(self::HEADER . $this->point), 64, "\n") . '-----END PUBLIC KEY-----';

        return openssl_verify($data, $signature, $pem, OPENSSL_ALGO_SHA256) === 1;
    }
}
