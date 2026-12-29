<?php

namespace Appwrite\Integrity;

/**
 * The value an app has its platform attest, such as Play Integrity's, so the
 * attestation answers this check and no other. Kept in the cache under a short
 * ID until it expires.
 */
final class Challenge
{
    /** Seconds a challenge stays open. */
    public const int TTL = 300;

    /** Cache key of an issued challenge, so the client answers with its ID. */
    public static function key(string $projectId, string $challengeId): string
    {
        return 'integrity-challenge:' . $projectId . ':' . $challengeId;
    }
}
