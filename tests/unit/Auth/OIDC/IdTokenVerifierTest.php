<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OIDC;

use Appwrite\Auth\OIDC\IdTokenVerifier;
use Appwrite\Auth\OIDC\Jwks;
use Appwrite\Extend\Exception;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Network\CannedTransport;
use Utopia\Cache\Adapter\Memory;
use Utopia\Cache\Cache;
use Utopia\Client\Client;
use Utopia\Database\Document;

final class IdTokenVerifierTest extends TestCase
{
    private const ISSUER = 'https://issuer.test';
    private const AUDIENCE = 'client-id.test';
    private const KID = 'test-kid';

    private static \OpenSSLAsymmetricKey $key;
    private static array $jwk;

    public static function setUpBeforeClass(): void
    {
        self::$key = \openssl_pkey_new([
            'private_key_bits' => 2048,
            'private_key_type' => OPENSSL_KEYTYPE_RSA,
        ]);

        $details = \openssl_pkey_get_details(self::$key);
        self::$jwk = [
            'kty' => 'RSA',
            'use' => 'sig',
            'kid' => self::KID,
            'n' => self::base64UrlEncode($details['rsa']['n']),
            'e' => self::base64UrlEncode($details['rsa']['e']),
        ];
    }

    public function testValidTokenReturnsClaims(): void
    {
        $claims = $this->verifier()->verify(
            $this->profile(),
            $this->mint(['email' => 'user@example.com']),
            [self::AUDIENCE],
            null,
        );

        $this->assertSame('subject-1', $claims['sub']);
        $this->assertSame('user@example.com', $claims['email']);
    }

    public function testAudienceMayBeAnArray(): void
    {
        $claims = $this->verifier()->verify(
            $this->profile(),
            $this->mint(['aud' => ['other-client', self::AUDIENCE]]),
            [self::AUDIENCE],
            null,
        );

        $this->assertSame('subject-1', $claims['sub']);
    }

    public function testAudienceMayMatchAnySecondaryClientId(): void
    {
        $claims = $this->verifier()->verify(
            $this->profile(),
            $this->mint(['aud' => 'com.example.bundle']),
            [self::AUDIENCE, 'com.example.bundle'],
            null,
        );

        $this->assertSame('subject-1', $claims['sub']);
    }

    public function testIatWithinClockSkewIsAccepted(): void
    {
        $claims = $this->verifier()->verify(
            $this->profile(),
            $this->mint(['iat' => \time() + IdTokenVerifier::CLOCK_SKEW - 5]),
            [self::AUDIENCE],
            null,
        );

        $this->assertSame('subject-1', $claims['sub']);
    }

    /**
     * Google echoes the raw nonce; Apple clients send SHA256(raw) to the
     * provider, so the claim is the hex hash. Both conventions must verify
     * against the same raw request nonce.
     */
    public function testNonceMatchesRawOrItsSha256(): void
    {
        $raw = 'raw-nonce-value';

        $rawClaims = $this->verifier()->verify($this->profile(), $this->mint(['nonce' => $raw]), [self::AUDIENCE], $raw);
        $hashedClaims = $this->verifier()->verify($this->profile(), $this->mint(['nonce' => \hash('sha256', $raw)]), [self::AUDIENCE], $raw);

        $this->assertSame('subject-1', $rawClaims['sub']);
        $this->assertSame('subject-1', $hashedClaims['sub']);
    }

    /**
     * Some Google SDKs (Sign-In on iOS) cannot attach a nonce, so a token the
     * provider issued without one is accepted even when the client sent a
     * nonce. Refusing would gain nothing: a nonce-less token can always be
     * presented without a request nonce.
     */
    public function testRequestNonceIsIgnoredWhenTokenCarriesNone(): void
    {
        $claims = $this->verifier()->verify($this->profile(), $this->mint([]), [self::AUDIENCE], 'unexpected');

        $this->assertSame('subject-1', $claims['sub']);
    }

    /**
     * @return \Iterator<string, array{array<string, mixed>, ?string, string}>
     */
    public static function rejections(): \Iterator
    {
        yield 'expired' => [['exp' => \time() - 3600], null, 'Expired'];
        yield 'missing exp' => [['exp' => null], null, 'Token expired'];
        yield 'stale iat' => [['iat' => \time() - 172800, 'exp' => \time() + 3600], null, 'Expired'];
        yield 'future iat' => [['iat' => \time() + 3600, 'exp' => \time() + 7200], null, 'issued in the future'];
        yield 'future nbf' => [['nbf' => \time() + 3600], null, 'Not now'];
        yield 'wrong issuer' => [['iss' => 'https://evil.test'], null, 'Invalid issuer'];
        yield 'missing issuer' => [['iss' => null], null, 'Invalid issuer'];
        yield 'wrong audience' => [['aud' => 'someone-elses-app'], null, 'Audience mismatch'];
        yield 'missing audience' => [['aud' => null], null, 'Audience mismatch'];
        yield 'missing subject' => [['sub' => null], null, 'Missing subject'];
        yield 'empty subject' => [['sub' => ''], null, 'Missing subject'];
        yield 'nonce mismatch' => [['nonce' => 'expected'], 'other', 'Nonce mismatch'];
        yield 'nonce claim without request nonce' => [['nonce' => 'expected'], null, 'Nonce required'];
    }

    /**
     * @param array<string, mixed> $claims
     */
    #[DataProvider('rejections')]
    public function testClaimRejections(array $claims, ?string $rawNonce, string $message): void
    {
        $this->assertRejected($message, fn () => $this->verifier()->verify($this->profile(), $this->mint($claims), [self::AUDIENCE], $rawNonce));
    }

    /**
     * When the profile requires a nonce (Apple), a token without a nonce
     * claim was never bound to a sign-in ceremony and is replayable for its
     * full lifetime - it must be rejected regardless of the request nonce.
     */
    public function testNonceRequiredProfileRejectsTokenWithoutNonceClaim(): void
    {
        $this->assertRejected('Nonce required', fn () => $this->verifier()->verify($this->profile(nonceRequired: true), $this->mint([]), [self::AUDIENCE], null));
    }

    public function testNonceRequiredProfileRejectsTokenWithoutNonceClaimEvenWithRequestNonce(): void
    {
        $this->assertRejected('Nonce required', fn () => $this->verifier()->verify($this->profile(nonceRequired: true), $this->mint([]), [self::AUDIENCE], 'raw-nonce'));
    }

    public function testNonceRequiredProfileAcceptsMatchingNonce(): void
    {
        $raw = 'raw-nonce-value';

        $claims = $this->verifier()->verify(
            $this->profile(nonceRequired: true),
            $this->mint(['nonce' => \hash('sha256', $raw)]),
            [self::AUDIENCE],
            $raw,
        );

        $this->assertSame('subject-1', $claims['sub']);
    }

    public function testTamperedPayloadIsRejected(): void
    {
        $parts = \explode('.', $this->mint([]));
        $parts[1] = self::base64UrlEncode(\json_encode(
            \array_merge(self::claims([]), ['sub' => 'attacker'])
        ));

        $this->assertRejected('Signature failed', fn () => $this->verifier()->verify($this->profile(), \implode('.', $parts), [self::AUDIENCE], null));
    }

    public function testIntegerLikeKidIsAccepted(): void
    {
        $kid = '1234567890123456';

        $claims = $this->verifier($kid)->verify(
            $this->profile(),
            $this->mint([], ['kid' => $kid]),
            [self::AUDIENCE],
            null,
        );

        $this->assertSame('subject-1', $claims['sub']);
    }

    public function testUnknownKidIsRejected(): void
    {
        $this->assertRejected('Unknown signing key', fn () => $this->verifier()->verify($this->profile(), $this->mint([], ['kid' => 'rotated-away']), [self::AUDIENCE], null));
    }

    /**
     * Classic algorithm-confusion attack: an HS256 token HMAC-signed with the
     * public key must never verify. The header algorithm is ignored and the
     * signature is checked as RS256, so the HMAC simply fails to verify.
     */
    public function testHs256ConfusionIsRejected(): void
    {
        $header = self::base64UrlEncode(\json_encode(['alg' => 'HS256', 'kid' => self::KID, 'typ' => 'JWT']));
        $payload = self::base64UrlEncode(\json_encode(self::claims([])));
        $publicPem = \openssl_pkey_get_details(self::$key)['key'];
        $signature = self::base64UrlEncode(\hash_hmac('sha256', $header . '.' . $payload, $publicPem, true));

        $this->assertRejected('Signature failed', fn () => $this->verifier()->verify($this->profile(), $header . '.' . $payload . '.' . $signature, [self::AUDIENCE], null));
    }

    public function testAlgNoneIsRejected(): void
    {
        $header = self::base64UrlEncode(\json_encode(['alg' => 'none', 'kid' => self::KID, 'typ' => 'JWT']));
        $payload = self::base64UrlEncode(\json_encode(self::claims([])));

        $this->assertRejected('Unsupported header algo', fn () => $this->verifier()->verify($this->profile(), $header . '.' . $payload . '.', [self::AUDIENCE], null));
    }

    public function testMalformedAlgorithmIsRejected(): void
    {
        $this->assertRejected('Malformed', fn () => $this->verifier()->verify($this->profile(), $this->mint([], ['alg' => ['RS256']]), [self::AUDIENCE], null));
    }

    public function testMalformedTokenIsRejected(): void
    {
        $this->assertRejected('Malformed token', fn () => $this->verifier()->verify($this->profile(), 'only.twoparts', [self::AUDIENCE], null));
    }

    public function testMissingKidIsRejected(): void
    {
        $this->assertRejected('Missing key ID', fn () => $this->verifier()->verify($this->profile(), $this->mint([], ['kid' => null]), [self::AUDIENCE], null));
    }

    /**
     * Every rejection surfaces as the same API error type; the message is what
     * tells the rules apart, so both are checked.
     */
    private function assertRejected(string $message, callable $verify): void
    {
        try {
            $verify();
        } catch (Exception $exception) {
            $this->assertSame(Exception::USER_OAUTH2_TOKEN_INVALID, $exception->getType());
            $this->assertStringContainsString($message, $exception->getMessage());

            return;
        }

        $this->fail('The token must be rejected');
    }

    private function verifier(string $kid = self::KID): IdTokenVerifier
    {
        $jwk = [...self::$jwk, 'kid' => $kid];
        $jwks = new Jwks(new Cache(new Memory()), new Client(new CannedTransport(fn (): string => \json_encode(['keys' => [$jwk]]))));

        return new IdTokenVerifier($jwks);
    }

    private function profile(bool $nonceRequired = false): Document
    {
        return new Document(['$id' => 'test', 'issuers' => [self::ISSUER], 'jwksUrl' => 'https://issuer.test/jwks', 'nonceRequired' => $nonceRequired]);
    }

    /**
     * @param array<string, mixed> $overrides claim overrides; null removes the claim
     */
    private static function claims(array $overrides): array
    {
        $claims = \array_merge([
            'iss' => self::ISSUER,
            'aud' => self::AUDIENCE,
            'sub' => 'subject-1',
            'iat' => \time(),
            'exp' => \time() + 3600,
        ], $overrides);

        return \array_filter($claims, fn ($value) => $value !== null);
    }

    /**
     * @param array<string, mixed> $claimOverrides
     * @param array<string, mixed> $headerOverrides header overrides; null removes the field
     */
    private function mint(array $claimOverrides, array $headerOverrides = []): string
    {
        $header = \array_filter(
            \array_merge(['alg' => 'RS256', 'kid' => self::KID, 'typ' => 'JWT'], $headerOverrides),
            fn ($value) => $value !== null,
        );

        $headerEncoded = self::base64UrlEncode(\json_encode($header));
        $payloadEncoded = self::base64UrlEncode(\json_encode(self::claims($claimOverrides)));

        \openssl_sign($headerEncoded . '.' . $payloadEncoded, $signature, self::$key, OPENSSL_ALGO_SHA256);

        return $headerEncoded . '.' . $payloadEncoded . '.' . self::base64UrlEncode($signature);
    }

    private static function base64UrlEncode(string $data): string
    {
        return \rtrim(\strtr(\base64_encode($data), '+/', '-_'), '=');
    }
}
