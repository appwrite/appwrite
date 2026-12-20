<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OAuth2;

use Appwrite\Auth\OAuth2\ChatGPT;
use Appwrite\Auth\OAuth2\Exception;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\RequestInterface;
use Tests\Unit\Network\CannedTransport;
use Utopia\Client\Client;

final class ChatGPTTest extends TestCase
{
    private const APP_ID = 'oaiapp_console';
    private const APP_SECRET = 'client-secret';
    private const CALLBACK = 'https://cloud.appwrite.io/v1/account/sessions/oauth2/callback/chatgpt/console';
    private const ISSUER = 'https://auth.openai.com';
    private const KID = 'openai-kid';

    private static \OpenSSLAsymmetricKey $key;
    private static array $jwk;

    private string|false $signingKey = false;
    private string $tokenBody = '';
    /** @var list<RequestInterface> */
    private array $requests = [];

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

    protected function setUp(): void
    {
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-openssl-key');
        $this->signingKey = \getenv('_APP_SIGNING_KEY_V1');
        \putenv('_APP_SIGNING_KEY_V1=unit-test-signing-key');
        $this->tokenBody = '';
        $this->requests = [];
    }

    protected function tearDown(): void
    {
        \putenv('_APP_OPENSSL_KEY_V1');
        \putenv($this->signingKey === false ? '_APP_SIGNING_KEY_V1' : '_APP_SIGNING_KEY_V1=' . $this->signingKey);
    }

    public function testLoginURLUsesPkceAndNonce(): void
    {
        $chatgpt = $this->provider();
        $url = \parse_url($chatgpt->getLoginURL());
        \parse_str((string) ($url['query'] ?? ''), $query);

        $this->assertSame('auth.openai.com', $url['host']);
        $this->assertSame('/api/accounts/authorize', $url['path']);
        $this->assertSame('code', $query['response_type']);
        $this->assertSame(self::APP_ID, $query['client_id']);
        $this->assertSame(self::CALLBACK, $query['redirect_uri']);
        $this->assertSame('openid profile email', $query['scope']);
        $this->assertSame('S256', $query['code_challenge_method']);
        $this->assertNotEmpty($query['code_challenge']);
        $this->assertNotEmpty($query['nonce']);
        $this->assertStringNotContainsString($query['nonce'], (string) $query['state']);

        $state = \json_decode((string) $query['state'], true);
        $this->assertIsArray($state);
        $this->assertArrayHasKey('_pkce', $state);
        $this->assertArrayHasKey('_nonce', $state);
        $this->assertIsArray($state['_pkce']);
        $this->assertIsArray($state['_nonce']);
    }

    public function testIdTokenOnlyFlowWithoutAccessToken(): void
    {
        $login = $this->startLogin();
        $idToken = $this->mint([
            'nonce' => $login['nonce'],
            'email' => 'ada@example.com',
            'email_verified' => true,
            'name' => 'Ada Lovelace',
            'picture' => 'https://cdn.example.com/ada.png',
        ]);
        $this->tokenBody = \json_encode([
            'id_token' => $idToken,
            'token_type' => 'Bearer',
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);

        $this->assertSame('', $chatgpt->getAccessToken('authorization-code'));
        $this->assertSame('user-1', $chatgpt->getUserID(''));
        $this->assertSame('ada@example.com', $chatgpt->getUserEmail(''));
        $this->assertTrue($chatgpt->isEmailVerified(''));
        $this->assertSame('Ada Lovelace', $chatgpt->getUserName(''));
        $this->assertSame('https://cdn.example.com/ada.png', $chatgpt->getUserPhoto(''));

        $tokenRequest = $this->requestTo('https://auth.openai.com/api/accounts/oauth/token');
        $this->assertInstanceOf(\Psr\Http\Message\RequestInterface::class, $tokenRequest);
        $this->assertSame('POST', $tokenRequest->getMethod());
        $this->assertSame(
            'Basic ' . \base64_encode(self::APP_ID . ':' . self::APP_SECRET),
            $tokenRequest->getHeaderLine('Authorization'),
        );

        \parse_str((string) $tokenRequest->getBody(), $body);
        $this->assertSame('authorization_code', $body['grant_type']);
        $this->assertSame('authorization-code', $body['code']);
        $this->assertSame(self::CALLBACK, $body['redirect_uri']);
        $this->assertArrayNotHasKey('client_secret', $body);
        $this->assertSame($login['challenge'], $this->s256($body['code_verifier']));
        $this->assertInstanceOf(\Psr\Http\Message\RequestInterface::class, $this->requestTo('https://auth.openai.com/.well-known/jwks.json'));
    }

    public function testEmailIsUnverifiedWhenMissingOrFalse(): void
    {
        $login = $this->startLogin();
        $this->tokenBody = \json_encode([
            'id_token' => $this->mint([
                'nonce' => $login['nonce'],
                'email' => 'ada@example.com',
                'email_verified' => false,
            ]),
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);
        $chatgpt->getAccessToken('authorization-code');
        $this->assertFalse($chatgpt->isEmailVerified(''));

        $login = $this->startLogin();
        $this->tokenBody = \json_encode([
            'id_token' => $this->mint([
                'nonce' => $login['nonce'],
                'email_verified' => true,
            ]),
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);
        $chatgpt->getAccessToken('authorization-code');
        $this->assertSame('', $chatgpt->getUserEmail(''));
        $this->assertFalse($chatgpt->isEmailVerified(''));
    }

    public function testKidLookupUsesMatchingJwk(): void
    {
        $login = $this->startLogin();
        $this->tokenBody = \json_encode([
            'id_token' => $this->mint(['nonce' => $login['nonce']], ['kid' => self::KID]),
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);
        $this->assertSame('', $chatgpt->getAccessToken('authorization-code'));
        $this->assertSame('user-1', $chatgpt->getUserID(''));
    }

    /**
     * @return \Iterator<string, array{array<string, mixed>, array<string, mixed>}>
     */
    public static function rejectedTokens(): \Iterator
    {
        yield 'invalid signature' => [['email' => 'ada@example.com'], ['signWithOtherKey' => true]];
        yield 'wrong issuer' => [['iss' => 'https://evil.example'], []];
        yield 'wrong audience' => [['aud' => 'someone-elses-app'], []];
        yield 'expired' => [['iat' => \time() - 7200, 'exp' => \time() - 3600], []];
        yield 'mismatched nonce' => [['nonce' => 'not-the-login-nonce'], []];
        yield 'unknown kid' => [[], ['kid' => 'rotated-away']];
        yield 'missing nonce' => [['nonce' => null], []];
    }

    /**
     * @param array<string, mixed> $claims
     * @param array<string, mixed> $header
     */
    #[DataProvider('rejectedTokens')]
    public function testRejectedIdTokens(array $claims, array $header): void
    {
        $login = $this->startLogin();
        if (!\array_key_exists('nonce', $claims)) {
            $claims['nonce'] = $login['nonce'];
        }

        $this->tokenBody = \json_encode([
            'id_token' => $this->mint($claims, $header),
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);

        $this->expectException(Exception::class);
        $chatgpt->getAccessToken('authorization-code');
    }

    /**
     * Session refresh rebuilds the adapter without the login nonce. OpenAI
     * refresh responses that include an ID token omit that nonce, so refresh
     * must still accept a signature-, issuer-, audience- and expiry-valid token.
     */
    public function testRefreshAcceptsIdTokenWithoutNonce(): void
    {
        $this->tokenBody = \json_encode([
            'id_token' => $this->mint([
                'email' => 'ada@example.com',
                'email_verified' => true,
                'name' => 'Ada Lovelace',
            ]),
            'refresh_token' => 'refresh-token',
            'token_type' => 'Bearer',
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->provider();
        $tokens = $chatgpt->refreshTokens('refresh-token');

        $this->assertSame('refresh-token', $tokens['refresh_token']);
        $this->assertSame('', $chatgpt->getAccessToken(''));
        $this->assertSame('user-1', $chatgpt->getUserID(''));
        $this->assertSame('ada@example.com', $chatgpt->getUserEmail(''));
        $this->assertTrue($chatgpt->isEmailVerified(''));
        $this->assertSame('Ada Lovelace', $chatgpt->getUserName(''));

        $tokenRequest = $this->requestTo('https://auth.openai.com/api/accounts/oauth/token');
        $this->assertInstanceOf(\Psr\Http\Message\RequestInterface::class, $tokenRequest);
        \parse_str((string) $tokenRequest->getBody(), $body);
        $this->assertSame('refresh_token', $body['grant_type']);
        $this->assertSame('refresh-token', $body['refresh_token']);
        $this->assertInstanceOf(\Psr\Http\Message\RequestInterface::class, $this->requestTo('https://auth.openai.com/.well-known/jwks.json'));
    }

    public function testRefreshRejectsIdTokenWithWrongIssuer(): void
    {
        $this->tokenBody = \json_encode([
            'id_token' => $this->mint([
                'iss' => 'https://evil.example',
            ]),
            'refresh_token' => 'refresh-token',
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->provider();

        $this->expectException(Exception::class);
        $chatgpt->refreshTokens('refresh-token');
    }

    public function testMissingIdTokenIsRejected(): void
    {
        $login = $this->startLogin();
        $this->tokenBody = \json_encode([
            'token_type' => 'Bearer',
        ], JSON_THROW_ON_ERROR);

        $chatgpt = $this->callbackProvider($login['state']);

        $this->expectException(Exception::class);
        $chatgpt->getAccessToken('authorization-code');
    }

    public function testParseStateStripsSecretsAndKeepsCallerState(): void
    {
        $chatgpt = $this->provider([
            'success' => 'https://cloud.appwrite.io/',
            'failure' => 'https://cloud.appwrite.io/sign-in',
        ]);
        \parse_str((string) \parse_url($chatgpt->getLoginURL(), PHP_URL_QUERY), $query);

        $parsed = $this->provider()->parseState((string) $query['state']);

        $this->assertIsArray($parsed);
        $this->assertSame('https://cloud.appwrite.io/', $parsed['success'] ?? null);
        $this->assertSame('https://cloud.appwrite.io/sign-in', $parsed['failure'] ?? null);
        $this->assertArrayNotHasKey('_pkce', $parsed);
        $this->assertArrayNotHasKey('_nonce', $parsed);
    }

    /**
     * @param array<string, mixed> $state
     */
    private function provider(array $state = []): ChatGPT
    {
        return new ChatGPT($this->client(), self::APP_ID, self::APP_SECRET, self::CALLBACK, $state);
    }

    private function callbackProvider(string $state): ChatGPT
    {
        $chatgpt = $this->provider();
        $chatgpt->parseState($state);

        return $chatgpt;
    }

    /**
     * @return array{nonce: string, state: string, challenge: string}
     */
    private function startLogin(): array
    {
        \parse_str((string) \parse_url($this->provider()->getLoginURL(), PHP_URL_QUERY), $query);

        return [
            'nonce' => (string) $query['nonce'],
            'state' => (string) $query['state'],
            'challenge' => (string) $query['code_challenge'],
        ];
    }

    private function client(): Client
    {
        return new Client(new CannedTransport(function (RequestInterface $request): string {
            $this->requests[] = $request;
            $url = (string) $request->getUri();

            if (\str_contains($url, '/.well-known/jwks.json')) {
                return \json_encode(['keys' => [self::$jwk]], JSON_THROW_ON_ERROR);
            }

            return $this->tokenBody;
        }));
    }

    private function requestTo(string $url): ?RequestInterface
    {
        foreach ($this->requests as $request) {
            if ((string) $request->getUri() === $url) {
                return $request;
            }
        }

        return null;
    }

    /**
     * @param array<string, mixed> $claimOverrides
     * @param array<string, mixed> $headerOverrides
     */
    private function mint(array $claimOverrides, array $headerOverrides = []): string
    {
        $signWithOtherKey = !empty($headerOverrides['signWithOtherKey']);
        unset($headerOverrides['signWithOtherKey']);

        $header = \array_filter(
            \array_merge(['alg' => 'RS256', 'kid' => self::KID, 'typ' => 'JWT'], $headerOverrides),
            fn ($value) => $value !== null,
        );

        $claims = \array_merge([
            'iss' => self::ISSUER,
            'aud' => self::APP_ID,
            'sub' => 'user-1',
            'iat' => \time(),
            'exp' => \time() + 3600,
        ], $claimOverrides);
        $claims = \array_filter($claims, fn ($value) => $value !== null);

        $headerEncoded = self::base64UrlEncode(\json_encode($header, JSON_THROW_ON_ERROR));
        $payloadEncoded = self::base64UrlEncode(\json_encode($claims, JSON_THROW_ON_ERROR));
        $key = $signWithOtherKey ? \openssl_pkey_new([
            'private_key_bits' => 2048,
            'private_key_type' => OPENSSL_KEYTYPE_RSA,
        ]) : self::$key;

        \openssl_sign($headerEncoded . '.' . $payloadEncoded, $signature, $key, OPENSSL_ALGO_SHA256);

        return $headerEncoded . '.' . $payloadEncoded . '.' . self::base64UrlEncode($signature);
    }

    private function s256(string $verifier): string
    {
        return \rtrim(\strtr(\base64_encode(\hash('sha256', $verifier, true)), '+/', '-_'), '=');
    }

    private static function base64UrlEncode(string $data): string
    {
        return \rtrim(\strtr(\base64_encode($data), '+/', '-_'), '=');
    }
}
