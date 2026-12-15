<?php

namespace Appwrite\Auth;

use Ahc\Jwt\JWT;
use Ahc\Jwt\JWTException;
use Utopia\System\System;

/**
 * The secret tokens and signatures are made with, `_APP_SIGNING_KEY_V{version}`.
 * The current version (`_APP_SIGNING_KEY_CURRENT`) signs, and signing fails when
 * it is not set: the encryption key never signs. Every configured version from
 * `_APP_SIGNING_KEY_OLDEST` up still verifies, so the next key can be deployed
 * before it becomes current. Tokens made before a signing key was configured
 * keep verifying with `_APP_OPENSSL_KEY_V{version}` up to its current version.
 */
final class SigningKey
{
    /**
     * The version new tokens are signed with.
     */
    public static function version(): string
    {
        return System::getEnv('_APP_SIGNING_KEY_CURRENT', '1');
    }

    public static function get(string $version): string
    {
        return System::getEnv('_APP_SIGNING_KEY_V' . $version, '');
    }

    /**
     * The key new tokens are signed with.
     *
     * @throws \RuntimeException when `_APP_SIGNING_KEY_V{version}` is not set
     */
    public static function current(): string
    {
        $key = self::get(self::version());

        if ($key === '') {
            throw new \RuntimeException('_APP_SIGNING_KEY_V' . self::version() . ' is not set. Set it to sign tokens.');
        }

        return $key;
    }

    /**
     * Keys a token or signature is verified against, current first. Without a
     * signing key, only tokens made with the encryption key verify.
     *
     * @return list<string>
     */
    public static function accepted(): array
    {
        $keys = [self::get(self::version())];

        for ($version = (int) System::getEnv('_APP_SIGNING_KEY_OLDEST', '1'); ($key = self::get((string) $version)) !== ''; $version++) {
            $keys[] = $key;
        }

        // Tokens signed before the signing key, never with a version above current
        $keys[] = EncryptionKey::current();

        for ($version = (int) System::getEnv('_APP_OPENSSL_KEY_OLDEST', '1'); $version <= (int) EncryptionKey::version(); $version++) {
            $keys[] = EncryptionKey::get((string) $version);
        }

        return \array_values(\array_unique(\array_filter($keys, fn (string $key) => $key !== '')));
    }

    /**
     * Decode a JWT signed with any accepted key.
     *
     * @return array<string, mixed>
     * @throws JWTException
     */
    public static function decode(string $token, string $algo = 'HS256', int $maxAge = 3600, int $leeway = 0): array
    {
        $error = new JWTException('Signing key cannot be empty', JWT::ERROR_KEY_EMPTY);

        foreach (self::accepted() as $key) {
            try {
                return (new JWT($key, $algo, $maxAge, $leeway))->decode($token);
            } catch (JWTException $error) {
                // Past the signature the key is right, so another one will not help
                if ($error->getCode() !== JWT::ERROR_SIGNATURE_FAILED) {
                    throw $error;
                }
            }
        }

        throw $error;
    }
}
