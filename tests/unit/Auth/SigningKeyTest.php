<?php

declare(strict_types=1);

namespace Tests\Unit\Auth;

use Ahc\Jwt\JWT;
use Ahc\Jwt\JWTException;
use Appwrite\Auth\EncryptionKey;
use Appwrite\Auth\SigningKey;
use Appwrite\Utopia\Response\Model\ResourceToken;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class SigningKeyTest extends TestCase
{
    private const array VARIABLES = [
        '_APP_OPENSSL_KEY_V1', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3', '_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_OLDEST',
        '_APP_SIGNING_KEY_V1', '_APP_SIGNING_KEY_V2', '_APP_SIGNING_KEY_V3', '_APP_SIGNING_KEY_CURRENT', '_APP_SIGNING_KEY_OLDEST',
    ];

    /**
     * Signed by `adhocore/jwt` with `parity-signing-key`, `{"userId":"php"}` until 2035;
     * `crates/appwrite/core/src/config.rs` verifies it.
     */
    private const string PHP_TOKEN = 'eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ1c2VySWQiOiJwaHAiLCJleHAiOjIwODA3OTIxMDB9.ExQbmz2gaNPz3p2BlRDPNHne_bkil_ZaOhIr63DqE44';

    /**
     * Signed by `appwrite_core::auth::jwt::encode` with `parity-signing-key`, `{"userId":"rust"}`
     * until 2035; `crates/appwrite/core/src/config.rs` checks Rust still makes it.
     */
    private const string RUST_TOKEN = 'eyJ0eXAiOiJKV1QiLCJhbGciOiJIUzI1NiJ9.eyJ1c2VySWQiOiJydXN0IiwiaWF0IjoxNzY1NDMyMTAwLCJleHAiOjIwODA3OTIxMDB9.lITjAi_6BlzGq2VoLDYA4SqCoD6lCe6Z8f2O07c1GHI';

    private const int TEN_YEARS = 315360000;

    /**
     * @var array<string, string|false>
     */
    private array $environment = [];

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
            \putenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_V1=first-key');
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testSigningWithoutSigningKeyFails(): void
    {
        \putenv('_APP_SIGNING_KEY_CURRENT=2');
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('_APP_SIGNING_KEY_V2 is not set. Set it to sign tokens.');
        SigningKey::current();
    }

    public function testEncryptionKeyNeverSigns(): void
    {
        $error = null;
        try {
            SigningKey::current();
        } catch (\RuntimeException $error) {
        }
        $this->assertSame('_APP_SIGNING_KEY_V1 is not set. Set it to sign tokens.', $error?->getMessage());

        // Tokens made with the encryption key before keep verifying
        $this->assertSame(['first-key'], SigningKey::accepted());
        $this->assertSame('user', SigningKey::decode(self::token('first-key'))['userId']);
    }

    public function testSignsWithCurrentSigningKey(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->assertSame('signing-one', SigningKey::current());
        $this->assertSame('first-key', EncryptionKey::current(), 'Data keeps encrypting with the encryption key');
        $this->assertSame('user', SigningKey::decode(self::token(SigningKey::current()))['userId']);
    }

    public function testSigningKeyFollowsConfiguredVersion(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');
        \putenv('_APP_SIGNING_KEY_V2=signing-two');
        \putenv('_APP_SIGNING_KEY_CURRENT=2');

        $this->assertSame('signing-two', SigningKey::current());
        $this->assertSame(['signing-two', 'signing-one', 'first-key'], SigningKey::accepted());
    }

    public function testNextSigningKeyIsAcceptedBeforeItIsCurrent(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');
        \putenv('_APP_SIGNING_KEY_V2=signing-two');

        // Servers still on version 1 accept tokens from servers already on version 2
        $this->assertSame('signing-one', SigningKey::current());
        $this->assertSame('user', SigningKey::decode(self::token('signing-two'))['userId']);
    }

    public function testRetiredSigningKeyIsRefused(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');
        \putenv('_APP_SIGNING_KEY_V2=signing-two');
        \putenv('_APP_SIGNING_KEY_CURRENT=2');
        \putenv('_APP_SIGNING_KEY_OLDEST=2');

        $this->assertNotContains('signing-one', SigningKey::accepted());

        $this->expectException(JWTException::class);
        $this->expectExceptionCode(JWT::ERROR_SIGNATURE_FAILED);
        SigningKey::decode(self::token('signing-one'));
    }

    public function testTokensSignedWithEncryptionKeyStillVerify(): void
    {
        \putenv('_APP_OPENSSL_KEY_V2=second-key');
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->assertSame('signing-one', SigningKey::accepted()[0], 'The signing key is tried first');
        $this->assertSame('user', SigningKey::decode(self::token('first-key'))['userId']);
        $this->assertSame('user', SigningKey::decode(self::token('second-key'))['userId']);
    }

    public function testEncryptionKeyAboveCurrentNeverVerifies(): void
    {
        \putenv('_APP_OPENSSL_KEY_V2=second-key');
        \putenv('_APP_OPENSSL_KEY_V3=third-key');
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        try {
            SigningKey::decode(self::token('third-key'));
            $this->fail('A token signed with an encryption key above the current version was accepted');
        } catch (JWTException $error) {
            $this->assertSame(JWT::ERROR_SIGNATURE_FAILED, $error->getCode());
        }

        $this->assertSame(['signing-one', 'second-key', 'first-key'], SigningKey::accepted());
    }

    public function testRetiredEncryptionKeyIsRefused(): void
    {
        \putenv('_APP_OPENSSL_KEY_V2=second-key');
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_OPENSSL_KEY_OLDEST=2');
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->assertSame(['signing-one', 'second-key'], SigningKey::accepted());

        $this->expectException(JWTException::class);
        SigningKey::decode(self::token('first-key'));
    }

    public function testDecodeReportsExpiryOfEncryptionKeyToken(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->expectException(JWTException::class);
        $this->expectExceptionCode(JWT::ERROR_TOKEN_EXPIRED);
        SigningKey::decode(self::token('first-key', issued: \time() - 7200));
    }

    public function testClaimsOfExpiredTokenWithoutSigningKey(): void
    {
        $this->assertSame('user', SigningKey::claims(self::token('first-key', issued: \time() - 7200))['userId']);
    }

    public function testClaimsOfExpiredTokenSignedWithEitherKey(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->assertSame('user', SigningKey::claims(self::token('signing-one', issued: \time() - 7200))['userId']);
        $this->assertSame('user', SigningKey::claims(self::token('first-key', issued: \time() - 7200))['userId']);
    }

    public function testClaimsRefuseExpiredTokenFromAnotherKey(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=signing-one');

        $this->expectException(JWTException::class);
        $this->expectExceptionCode(JWT::ERROR_SIGNATURE_FAILED);
        SigningKey::claims(self::token('other-key', issued: \time() - 7200));
    }

    /**
     * @return array<string, array{string}>
     */
    public static function malformedHeaders(): array
    {
        return [
            'array kid' => ['{"alg":"HS256","kid":[]}'],
            'object kid' => ['{"alg":"HS256","kid":{}}'],
            'array alg' => ['{"alg":["HS256"]}'],
            'object alg' => ['{"alg":{"a":1}}'],
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('malformedHeaders')]
    public function testMalformedHeaderIsInvalidToken(string $header): void
    {
        $encode = fn (string $data) => \rtrim(\strtr(\base64_encode($data), '+/', '-_'), '=');

        $this->expectException(JWTException::class);
        $this->expectExceptionCode(JWT::ERROR_TOKEN_INVALID);
        SigningKey::decode($encode($header) . '.' . $encode('{"userId":"user"}') . '.signature');
    }

    public function testPhpAndRustTokensVerifyEachOther(): void
    {
        \putenv('_APP_SIGNING_KEY_V1=parity-signing-key');

        $this->assertSame('rust', SigningKey::decode(self::RUST_TOKEN, maxAge: self::TEN_YEARS)['userId']);
        $this->assertSame(self::PHP_TOKEN, (new JWT(SigningKey::current(), 'HS256', self::TEN_YEARS, 0))->setTestTimestamp(1765432100)->encode(['userId' => 'php']));
    }

    /**
     * Walks the documented rotation from the encryption key to signing key V2:
     * V1 configured, V2 staged, `CURRENT=2`, then `OLDEST=2`. At every step, a user
     * JWT, its expired copy read by realtime, and a resource token made at each
     * earlier step are checked. `config::tests::rotation_keeps_earlier_tokens_valid`
     * walks the same steps in Rust.
     */
    public function testRotationKeepsEarlierTokensValid(): void
    {
        $made = [];
        $mint = function (string $step, string $key) use (&$made): void {
            $made[$step] = [
                'jwt' => self::token($key),
                'expired' => self::token($key, issued: \time() - 7200),
                'resource' => self::resourceToken($key),
            ];
        };
        $valid = function (string $step) use (&$made): void {
            ['jwt' => $jwt, 'expired' => $expired, 'resource' => $resource] = $made[$step];
            $this->assertSame('user', SigningKey::decode($jwt)['userId'], "User JWT from step '$step'");
            $this->assertSame('user', SigningKey::claims($expired)['userId'], "Expired user JWT from step '$step' in realtime");
            $this->assertSame('token', SigningKey::decode($resource, RESOURCE_TOKEN_ALGORITHM, RESOURCE_TOKEN_MAX_AGE, RESOURCE_TOKEN_LEEWAY)['tokenId'], "Resource token from step '$step'");
        };
        $refused = function (string $step) use (&$made): void {
            foreach ($made[$step] as $kind => $token) {
                try {
                    $kind === 'expired' ? SigningKey::claims($token) : SigningKey::decode($token, maxAge: RESOURCE_TOKEN_MAX_AGE);
                    $this->fail("The $kind token from step '$step' still verifies");
                } catch (JWTException $error) {
                    $this->assertSame(JWT::ERROR_SIGNATURE_FAILED, $error->getCode(), "The $kind token from step '$step'");
                }
            }
        };

        // Before: the encryption key signs, as releases without a signing key did
        $mint('encryption key', 'first-key');

        // 1. Signing key V1 is configured everywhere and signs
        \putenv('_APP_SIGNING_KEY_V1=signing-one');
        $this->assertSame(['signing-one', 'first-key'], SigningKey::accepted());
        $mint('V1', SigningKey::current());
        $valid('encryption key');
        $valid('V1');

        // 2. V2 is staged: V1 still signs, and servers already on V2 are accepted
        \putenv('_APP_SIGNING_KEY_V2=signing-two');
        $this->assertSame('signing-one', SigningKey::current());
        $this->assertSame(['signing-one', 'signing-two', 'first-key'], SigningKey::accepted());
        $mint('V2 staged', 'signing-two');
        $valid('encryption key');
        $valid('V1');
        $valid('V2 staged');

        // 3. CURRENT=2: V2 signs, V1 tokens keep verifying
        \putenv('_APP_SIGNING_KEY_CURRENT=2');
        $this->assertSame(['signing-two', 'signing-one', 'first-key'], SigningKey::accepted());
        $mint('CURRENT=2', SigningKey::current());
        $valid('encryption key');
        $valid('V1');
        $valid('V2 staged');
        $valid('CURRENT=2');

        // 4. OLDEST=2: V1 tokens end, resource tokens included; the encryption key is never dropped
        \putenv('_APP_SIGNING_KEY_OLDEST=2');
        $this->assertSame(['signing-two', 'first-key'], SigningKey::accepted());
        $refused('V1');
        $valid('encryption key');
        $valid('V2 staged');
        $valid('CURRENT=2');
    }

    /**
     * A resource token as the API returns it, signed with `$key` as the current signing key.
     */
    private static function resourceToken(string $key): string
    {
        $current = \getenv('_APP_SIGNING_KEY_CURRENT');
        $signing = \getenv('_APP_SIGNING_KEY_V99');
        \putenv('_APP_SIGNING_KEY_CURRENT=99');
        \putenv('_APP_SIGNING_KEY_V99=' . $key);

        try {
            return (new ResourceToken())->filter(new Document([
                '$id' => 'token',
                '$createdAt' => '2026-01-01T00:00:00.000+00:00',
                'resourceId' => 'bucket:file',
                'resourceType' => 'files',
                'resourceInternalId' => '1:1',
            ]))->getAttribute('secret');
        } finally {
            \putenv($current === false ? '_APP_SIGNING_KEY_CURRENT' : '_APP_SIGNING_KEY_CURRENT=' . $current);
            \putenv($signing === false ? '_APP_SIGNING_KEY_V99' : '_APP_SIGNING_KEY_V99=' . $signing);
        }
    }

    private static function token(string $key, ?int $issued = null): string
    {
        return (new JWT($key, 'HS256', 3600, 0))->setTestTimestamp($issued)->encode(['userId' => 'user']);
    }
}
