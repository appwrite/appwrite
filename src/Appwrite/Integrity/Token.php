<?php

namespace Appwrite\Integrity;

use Ahc\Jwt\JWT;
use Appwrite\Auth\EncryptionKey;

/**
 * Proof that a client passed its platform's integrity check.
 *
 * The provider is asked once, when the client exchanges its provider token, and
 * the client then sends this token in the X-Appwrite-Integrity header until it
 * expires. Signed with the current server key (HS256) and bound to one project,
 * so a token from one project does not pass in another. Each token has its own
 * ID (jti) and names the platform and provider that vouched for it.
 */
final class Token
{
    public const string TYPE = 'integrity';

    /** Lifetime in seconds when the project sets none. */
    public const int DURATION = 3600;

    /** Shortest and longest lifetime a project can set, in seconds. */
    public const int MIN_DURATION = 1800;

    public const int MAX_DURATION = 604800;

    public static function sign(string $projectId, string $platformId, Provider $provider, int $ttl = self::DURATION): string
    {
        return (new JWT(EncryptionKey::current(), 'HS256', $ttl))->encode([
            'projectId' => $projectId,
            'platformId' => $platformId,
            'provider' => $provider->value,
            'jti' => \bin2hex(\random_bytes(16)),
            'type' => self::TYPE,
        ]);
    }

    /**
     * The provider that vouched for the client, when the signature and expiry
     * are valid and the token was issued for this project; otherwise null.
     */
    public static function verify(string $token, string $projectId): ?Provider
    {
        if ($token === '') {
            return null;
        }

        try {
            // Tokens carry no iat, so expiry comes from exp alone
            $claims = EncryptionKey::decode($token, maxAge: self::MAX_DURATION);
        } catch (\Throwable) {
            return null;
        }

        if (($claims['type'] ?? '') !== self::TYPE || ($claims['projectId'] ?? '') !== $projectId) {
            return null;
        }

        return Provider::tryFrom($claims['provider'] ?? '');
    }
}
