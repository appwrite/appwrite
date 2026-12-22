<?php

declare(strict_types=1);

namespace Utopia\DNS\DNSSEC;

use OpenSSLAsymmetricKey;
use Utopia\DNS\Message\Domain;
use Utopia\DNS\Message\Record;

/**
 * A zone's DNSSEC key: ECDSA P-256 with SHA-256 (RFC 6605). One key signs both the zone's keys and its records.
 */
final readonly class Key
{
    public const int ALGORITHM = 13;
    public const int DIGEST_TYPE = 2;

    /** Zone key, and secure entry point: the parent's DS record names it. */
    private const int FLAGS = 257;
    private const int PROTOCOL = 3;
    private const int COORDINATE_LENGTH = 32;

    private const string CIPHER = 'aes-256-gcm';
    private const int SECRET_LENGTH = 32;
    private const int NONCE_LENGTH = 12;
    private const int TAG_LENGTH = 16;

    /** The key as the zone publishes it, in wire format. */
    public string $public;

    /** Short number that signatures and DS records find the key by (RFC 4034 appendix B). */
    public int $tag;

    private OpenSSLAsymmetricKey $key;

    /**
     * @param string $private The private key, PEM encoded
     */
    public function __construct(#[\SensitiveParameter] string $private)
    {
        $key = openssl_pkey_get_private($private);
        $details = $key === false ? false : openssl_pkey_get_details($key);
        $curve = \is_array($details) ? $details['ec'] ?? null : null;
        if ($key === false || !\is_array($curve) || ($curve['curve_name'] ?? null) !== 'prime256v1' || !\is_string($curve['x'] ?? null) || !\is_string($curve['y'] ?? null)) {
            throw new \InvalidArgumentException('DNSSEC key must be a P-256 private key');
        }

        $this->key = $key;
        $this->public = pack('nCC', self::FLAGS, self::PROTOCOL, self::ALGORITHM) . self::pad($curve['x']) . self::pad($curve['y']);

        $sum = 0;
        foreach (str_split($this->public) as $i => $byte) {
            $sum += $i % 2 === 0 ? \ord($byte[0]) << 8 : \ord($byte[0]);
        }
        $this->tag = ($sum + ($sum >> 16)) & 0xFFFF;
    }

    /**
     * Create a private key, PEM encoded.
     */
    public static function generate(): string
    {
        $key = openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
        if ($key === false || !openssl_pkey_export($key, $private) || !\is_string($private)) {
            throw new \RuntimeException('Failed to generate DNSSEC key: ' . openssl_error_string());
        }

        return $private;
    }

    /**
     * Encrypt a private key for storage, with AES-256-GCM. It only decrypts for the same zone.
     *
     * @param string $secret 32 random bytes
     */
    public static function encrypt(#[\SensitiveParameter] string $private, #[\SensitiveParameter] string $secret, string $zone): string
    {
        self::assertSecret($secret);

        $nonce = random_bytes(self::NONCE_LENGTH);
        $encrypted = openssl_encrypt($private, self::CIPHER, $secret, OPENSSL_RAW_DATA, $nonce, $tag, strtolower($zone), self::TAG_LENGTH);
        if ($encrypted === false || !\is_string($tag)) {
            throw new \RuntimeException('Failed to encrypt DNSSEC key: ' . openssl_error_string());
        }

        return base64_encode($nonce . $tag . $encrypted);
    }

    /**
     * Load a key that encrypt() stored.
     *
     * @throws \InvalidArgumentException when the secret or the zone is not the one it was encrypted with
     */
    public static function decrypt(string $encrypted, #[\SensitiveParameter] string $secret, string $zone): self
    {
        self::assertSecret($secret);

        $data = (string) base64_decode($encrypted, true);
        $private = openssl_decrypt(
            substr($data, self::NONCE_LENGTH + self::TAG_LENGTH),
            self::CIPHER,
            $secret,
            OPENSSL_RAW_DATA,
            substr($data, 0, self::NONCE_LENGTH),
            substr($data, self::NONCE_LENGTH, self::TAG_LENGTH),
            strtolower($zone),
        );
        if ($private === false) {
            throw new \InvalidArgumentException('Failed to decrypt DNSSEC key');
        }

        return new self($private);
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
     * Sign data, as the two 32-byte integers DNSSEC uses instead of OpenSSL's DER encoding.
     */
    public function sign(string $data): string
    {
        if (!openssl_sign($data, $der, $this->key, OPENSSL_ALGO_SHA256) || !\is_string($der)) {
            throw new \RuntimeException('Failed to sign with DNSSEC key: ' . openssl_error_string());
        }

        // SEQUENCE { INTEGER r, INTEGER s }, each under 128 bytes, so every length is one byte
        $length = \ord($der[3]);

        return self::pad(substr($der, 4, $length)) . self::pad(substr($der, 6 + $length));
    }

    private static function assertSecret(#[\SensitiveParameter] string $secret): void
    {
        if (\strlen($secret) !== self::SECRET_LENGTH) {
            throw new \InvalidArgumentException('DNSSEC secret must be ' . self::SECRET_LENGTH . ' bytes');
        }
    }

    private static function pad(string $integer): string
    {
        return str_pad(ltrim($integer, "\0"), self::COORDINATE_LENGTH, "\0", STR_PAD_LEFT);
    }
}
