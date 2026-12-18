<?php

namespace Appwrite\Encryption\Project;

use Appwrite\Encryption\Slot;
use Utopia\Database\Document;

/**
 * Encrypts a stored value with its project's key, bound to the slot that holds it.
 *
 * The stored JSON is `{data, iv, tag, key}`, the key named as
 * `{projectInternalId}:{keyVersion}`. A `key` means AES-256-GCM with that project
 * key, so the value carries no `method` or `version`. The
 * authenticated data is built from the slot, where the row lives, not from the
 * value, so a value copied to another project, collection or attribute does not
 * decrypt. A value that does not decrypt is an error: it is never retried with
 * another key.
 */
final class Cipher
{
    /** The cipher Keys::get hands out keys for, so a key is only ever used with the cipher its row names */
    public const string METHOD = Keys::ALGORITHM;

    private const string AAD_PREFIX = 'appwrite/1';

    private const int KEY_LENGTH = 32;

    private const int IV_LENGTH = 12;

    private const int TAG_LENGTH = 16;

    /** The only fields a stored value naming a project key carries */
    private const array FIELDS = ['data', 'iv', 'tag', 'key'];

    public function __construct(private readonly Keys $projectKeys)
    {
    }

    /**
     * The JSON stored for a plaintext encrypted with the slot's project key of the given version.
     *
     * @throws \RuntimeException When the project key is missing or does not unwrap, or encryption fails
     */
    public function encrypt(#[\SensitiveParameter] string $plaintext, Slot $slot, int $keyVersion): string
    {
        if ($keyVersion < 1) {
            throw new \RuntimeException('Project key version must be 1 or more.');
        }

        $key = $this->key($slot, $keyVersion);
        $iv = \random_bytes(self::IV_LENGTH);
        $tag = '';
        $data = \openssl_encrypt($plaintext, self::METHOD, $key, 0, $iv, $tag, self::aad($slot), self::TAG_LENGTH);

        if ($data === false) {
            throw new \RuntimeException('Failed to encrypt value.');
        }

        return \json_encode([
            'data' => $data,
            'iv' => \bin2hex($iv),
            'tag' => \bin2hex($tag),
            'key' => $slot->projectInternalId . ':' . $keyVersion,
        ], JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR);
    }

    /**
     * The plaintext of a decoded stored value that names a project key.
     *
     * @param array<string, mixed> $value
     *
     * @throws \RuntimeException When the value is malformed or carries other fields, names another project's key, its key is missing, or it does not decrypt
     */
    public function decrypt(array $value, Slot $slot): string
    {
        $name = $slot->collection . '.' . $slot->attribute;
        $keyId = $value['key'] ?? null;
        $separator = \is_string($keyId) ? \strrpos($keyId, ':') : false;

        if ($separator === false) {
            throw new \RuntimeException("Encrypted value of {$name} does not name a project key.");
        }

        $projectInternalId = \substr($keyId, 0, $separator);
        $keyVersion = \substr($keyId, $separator + 1);

        if (!\ctype_digit($keyVersion) || \str_starts_with($keyVersion, '0')) {
            throw new \RuntimeException("Encrypted value of {$name} does not name a project key version.");
        }

        if ($projectInternalId !== $slot->projectInternalId) {
            throw new \RuntimeException("Encrypted value of {$name} names project key {$keyId}, but is stored in project {$slot->projectInternalId}.");
        }

        $unexpected = \array_diff(\array_keys($value), self::FIELDS);

        if ($unexpected !== []) {
            throw new \RuntimeException("Encrypted value of {$name} has unexpected fields: " . \implode(', ', $unexpected) . '.');
        }

        $data = $value['data'] ?? null;
        $iv = self::bytes($value['iv'] ?? null, self::IV_LENGTH);
        $tag = self::bytes($value['tag'] ?? null, self::TAG_LENGTH);

        if (!\is_string($data) || $iv === null || $tag === null) {
            throw new \RuntimeException("Encrypted value of {$name} is malformed.");
        }

        $key = $this->key($slot, (int) $keyVersion);
        $plaintext = \openssl_decrypt($data, self::METHOD, $key, 0, $iv, $tag, self::aad($slot));

        if ($plaintext === false) {
            throw new \RuntimeException("Encrypted value of {$name} does not decrypt with project key {$keyId}.");
        }

        return $plaintext;
    }

    /**
     * The slot's project key of a version, unwrapped for this call only.
     */
    private function key(Slot $slot, int $version): string
    {
        $key = $this->projectKeys->get(new Document(['$sequence' => $slot->projectInternalId]), $version);

        if (\strlen($key) !== self::KEY_LENGTH) {
            throw new \RuntimeException('Project key ' . $slot->projectInternalId . '-' . $version . ' is not ' . self::KEY_LENGTH . ' bytes.');
        }

        return $key;
    }

    /**
     * Authenticated data: the project, collection and attribute where the value is stored.
     */
    private static function aad(Slot $slot): string
    {
        return self::AAD_PREFIX . '|' . $slot->projectInternalId . '|' . $slot->collection . '|' . $slot->attribute;
    }

    /**
     * Decode hex of exactly `$length` bytes, so a short GCM tag is never accepted.
     */
    private static function bytes(mixed $hex, int $length): ?string
    {
        if (!\is_string($hex) || \strlen($hex) !== $length * 2 || !\ctype_xdigit($hex)) {
            return null;
        }

        return \hex2bin($hex);
    }
}
