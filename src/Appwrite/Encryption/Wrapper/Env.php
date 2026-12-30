<?php

namespace Appwrite\Encryption\Wrapper;

use Appwrite\Auth\EncryptionKey;

/**
 * Wraps project keys with AES-256-GCM under master key `_APP_OPENSSL_KEY_V3`,
 * set to 32 random bytes in base64 (`openssl rand -base64 32`). A key unwraps
 * with the version its row records.
 */
final class Env implements Adapter
{
    public const string NAME = 'env';

    private const string CIPHER = 'aes-256-gcm';

    private const int KEY_LENGTH = 32;

    private const int IV_LENGTH = 12;

    private const int TAG_LENGTH = 16;

    /** The master key version every key is wrapped with. Versions 1 and 2 encrypt data and never wrap */
    public const string VERSION = '3';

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
        return self::VERSION;
    }

    public function wrap(#[\SensitiveParameter] string $key, string $context): string
    {
        $iv = \random_bytes(self::IV_LENGTH);
        $tag = '';
        $sealed = \openssl_encrypt($key, self::CIPHER, $this->master(self::VERSION), OPENSSL_RAW_DATA, $iv, $tag, $context, self::TAG_LENGTH);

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
        $this->master(self::VERSION);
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
