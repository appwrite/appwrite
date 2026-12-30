<?php

namespace Appwrite\Encryption;

use Appwrite\Auth\EncryptionKey;
use Appwrite\OpenSSL\OpenSSL;

/**
 * A value encrypted with the server key, in the form the `encrypt` filter stores: the version of the key travels with
 * it. For values kept outside an encrypted attribute. Rust's `crypto::encrypt_env()` and `decrypt_env()` are the same.
 */
final class Envelope
{
    /**
     * @throws \RuntimeException when no server key is configured
     */
    public static function seal(string $value): string
    {
        $version = EncryptionKey::version();
        $key = EncryptionKey::get($version);
        if ($key === '') {
            throw new \RuntimeException('_APP_OPENSSL_KEY_V' . $version . ' is not configured, refusing to encrypt.');
        }

        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;
        $data = OpenSSL::encrypt($value, OpenSSL::CIPHER_AES_128_GCM, $key, 0, $iv, $tag);

        return \json_encode([
            'data' => $data,
            'method' => OpenSSL::CIPHER_AES_128_GCM,
            'iv' => \bin2hex($iv),
            'tag' => \bin2hex($tag ?? ''),
            'version' => $version,
        ], JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES);
    }

    /**
     * The value `$sealed` was made from, or null when it is not an envelope or does not decrypt.
     */
    public static function open(string $sealed): ?string
    {
        $fields = \json_decode($sealed, true);
        if (!\is_array($fields)) {
            return null;
        }
        foreach (['data', 'method', 'iv', 'tag', 'version'] as $field) {
            if (!\is_string($fields[$field] ?? null)) {
                return null;
            }
        }

        $key = EncryptionKey::get($fields['version']);
        $iv = (string) @\hex2bin($fields['iv']);
        $tag = (string) @\hex2bin($fields['tag']);
        if ($key === '' || $fields['method'] !== OpenSSL::CIPHER_AES_128_GCM || \strlen($iv) !== 12 || \strlen($tag) !== 16) {
            return null;
        }

        $value = OpenSSL::decrypt($fields['data'], OpenSSL::CIPHER_AES_128_GCM, $key, 0, $iv, $tag);

        return $value === false ? null : $value;
    }
}
