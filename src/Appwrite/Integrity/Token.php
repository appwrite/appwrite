<?php

namespace Appwrite\Integrity;

use Utopia\Auth\Enums\Claim;
use Utopia\Auth\Issuers\Asymmetric;
use Utopia\Auth\Verifiers\Asymmetric as Verifier;
use Utopia\Auth\Verifiers\VerificationException;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Proof that a client passed its platform's integrity check.
 *
 * The provider is asked once, when the client exchanges its provider token, and
 * the client then sends this token in the X-Appwrite-Integrity header until it
 * expires. Signed with the project's own key (RS256), so a token from one project
 * does not pass in another and anyone can verify it with the public key at the
 * project's JWKS endpoint. The project's key also signs its OAuth2 tokens where
 * it has an OAuth2 server; the type in the header keeps one from passing as the other.
 */
final class Token extends Asymmetric
{
    public const string TYPE = 'integrity+jwt';

    /** Lifetime in seconds when the project sets none. */
    public const int DURATION = 3600;

    /** Shortest and longest lifetime a project can set, in seconds. */
    public const int MIN_DURATION = 1800;

    public const int MAX_DURATION = 604800;

    #[\Override]
    protected function getType(): string
    {
        return self::TYPE;
    }

    /**
     * @param string $subject What was vouched for: the platform's ID, or the debug token's
     * @param int $expire Unix timestamp
     */
    public function issue(string $projectId, string $subject, Provider $provider, int $expire): string
    {
        return $this->sign([
            Claim::Issuer->value => $this->issuer,
            Claim::Audience->value => $projectId,
            Claim::Subject->value => $subject,
            Claim::Expiration->value => $expire,
            Claim::JwtId->value => $this->generateJti(),
            'provider' => $provider->value,
        ]);
    }

    /**
     * The provider that vouched for the client, when the signature and expiry
     * are valid, the token was issued for this project, and the platform it
     * names still uses that provider; otherwise null. So a token only stands
     * for a check the project still asks for: removing a platform or its
     * provider stops the tokens it issued, and deleting a debug token stops it.
     */
    public static function verify(string $token, Document $project, Database $dbForPlatform): ?Provider
    {
        $publicKey = $project->getAttribute('publicKey') ?? '';
        if ($token === '' || $publicKey === '') {
            return null;
        }

        try {
            $claims = new Verifier($publicKey, audience: $project->getId(), type: self::TYPE)->verify($token);
        } catch (VerificationException) {
            return null;
        }

        $provider = Provider::tryFrom($claims['provider'] ?? '');
        $subject = $claims[Claim::Subject->value] ?? '';

        if ($provider === Provider::Debug) {
            $debugToken = $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->getDocument('integrityDebugTokens', $subject));

            // The hash ties the row to this token, not to an earlier one that had the same ID
            return $debugToken->getAttribute('projectInternalId') === $project->getSequence()
                && \hash_equals($debugToken->getAttribute('hash', ''), \hash('sha256', $token)) ? $provider : null;
        }

        foreach ($project->getAttribute('platforms', []) as $platform) {
            if ($platform->getId() === $subject) {
                return $provider !== null && (($platform->getAttribute('integrity') ?? [])['provider'] ?? null) === $provider->value ? $provider : null;
            }
        }

        return null;
    }
}
