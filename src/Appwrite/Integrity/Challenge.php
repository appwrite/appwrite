<?php

namespace Appwrite\Integrity;

use Appwrite\Auth\EncryptionKey;
use Utopia\Abuse\Challenge\Identity;
use Utopia\Abuse\Challenge\Nonce;
use Utopia\Abuse\Challenge\ProofOfWork;

/**
 * The proof-of-work puzzle a web app solves when its platform uses Appwrite's
 * own check instead of a captcha. Bound to the project, the platform and the
 * client's network and User-Agent, so an answer found by one client does not
 * pass for another, and each puzzle is answered once. The signed puzzle stays
 * on the server, cached under a short ID until it expires.
 */
final class Challenge
{
    /** Leading zero bits an answer needs: about 262,000 hashes on average. */
    public const int DIFFICULTY = 18;

    /** Seconds a platform attestation challenge, such as Play Integrity's, stays open. */
    public const int ATTESTATION_TTL = 300;

    /**
     * Cache key of an issued challenge, proof-of-work or attestation, so the
     * client answers with its ID.
     */
    public static function key(string $projectId, string $challengeId): string
    {
        return 'integrity-challenge:' . $projectId . ':' . $challengeId;
    }

    public static function create(Nonce $nonces, string $projectId, string $platformId, string $ip, string $userAgent): ProofOfWork
    {
        $identity = new Identity();

        return new ProofOfWork(EncryptionKey::current(), $nonces, self::DIFFICULTY, label: 'integrity', purpose: 'integrity-challenge')
            ->withParams([
                'project' => $projectId,
                'platform' => $platformId,
                'ip' => $identity->ipPrefix($ip),
                'userAgent' => $identity->userAgentHash($userAgent),
            ]);
    }
}
