<?php

namespace Appwrite\Encryption\Wrapper\Adapter;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Wrapper\Adapter;

/**
 * Wraps project keys with AES-256-GCM under `_APP_OPENSSL_KEY_V{version}`,
 * set to 32 random bytes in base64 (`openssl rand -base64 32`).
 */
final class Env implements Adapter
{
    public const string NAME = 'env';

    private const string CIPHER = 'aes-256-gcm';

    private const int KEY_LENGTH = 32;

    private const int IV_LENGTH = 12;

    private const int TAG_LENGTH = 16;

    public function __construct(private readonly string $version = '3')
    {
    }

    /**
     * A configured master key, or a new one when none is set. The installer uses
     * it so a fresh install and an upgrade both end up with a key to wrap with.
     */
    public static function resolve(string $master): string
    {
        return $master !== '' ? $master : \base64_encode(\random_bytes(self::KEY_LENGTH));
    }

    public function getName(): string
    {
        return self::NAME;
    }

    public function getVersion(): string
    {
        return $this->version;
    }

    public function wrap(#[\SensitiveParameter] string $key, string $context): string
    {
        $iv = \random_bytes(self::IV_LENGTH);
        $tag = '';
        $sealed = \openssl_encrypt($key, self::CIPHER, $this->master($this->version), OPENSSL_RAW_DATA, $iv, $tag, $context, self::TAG_LENGTH);

        if ($sealed === false) {
            throw new \RuntimeException('Failed to wrap key.');
        }

        return \base64_encode($iv . $sealed . $tag);
    }

    public function unwrap(string $wrapped, string $version, string $context): string
    {
        $master = $this->master($version);
        $bytes = \base64_decode($wrapped, true);

        if ($bytes === false || \strlen($bytes) <= self::IV_LENGTH + self::TAG_LENGTH) {
            throw new \RuntimeException('Wrapped key is malformed.');
        }

        $iv = \substr($bytes, 0, self::IV_LENGTH);
        $sealed = \substr($bytes, self::IV_LENGTH, -self::TAG_LENGTH);
        $tag = \substr($bytes, -self::TAG_LENGTH);
        $key = \openssl_decrypt($sealed, self::CIPHER, $master, OPENSSL_RAW_DATA, $iv, $tag, $context);

        if ($key === false) {
            throw new \RuntimeException('Wrapped key does not open with master key version ' . $version . '.');
        }

        return $key;
    }

    public function verify(): void
    {
        $this->master($this->version);
    }

    private function master(string $version): string
    {
        $master = \base64_decode(EncryptionKey::get($version), true);

        if ($master === false || \strlen($master) !== self::KEY_LENGTH) {
            throw new \RuntimeException('_APP_OPENSSL_KEY_V' . $version . ' must be ' . self::KEY_LENGTH . ' random bytes in base64.');
        }

        return $master;
    }
}
