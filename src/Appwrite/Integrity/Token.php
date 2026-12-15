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
 * so a token from one project does not pass in another.
 */
final class Token
{
    public const string TYPE = 'integrity';

    /** Lifetime in seconds. */
    public const int DURATION = 3600;

    public static function sign(string $projectId, string $platformId, int $ttl = self::DURATION): string
    {
        return (new JWT(EncryptionKey::current(), 'HS256', $ttl))->encode([
            'projectId' => $projectId,
            'platformId' => $platformId,
            'type' => self::TYPE,
        ]);
    }

    /**
     * Returns true only when the signature and expiry are valid and the token
     * was issued for this project.
     */
    public static function verify(string $token, string $projectId): bool
    {
        if ($token === '') {
            return false;
        }

        try {
            $payload = EncryptionKey::decode($token, maxAge: self::DURATION);
        } catch (\Throwable) {
            return false;
        }

        return ($payload['type'] ?? '') === self::TYPE
            && ($payload['projectId'] ?? '') === $projectId;
    }
}
