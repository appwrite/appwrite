<?php

namespace Appwrite\Auth\OAuth2;

use Appwrite\Auth\OAuth2;
use Appwrite\Auth\OIDC\IdTokenVerifier;
use Appwrite\Auth\OIDC\Jwks;
use Appwrite\Auth\SigningKey;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\OpenSSL\OpenSSL;
use Utopia\Cache\Adapter\Memory;
use Utopia\Cache\Cache;
use Utopia\Database\Document;

// Reference Material
// https://developers.openai.com/siwc/website
// https://auth.openai.com/.well-known/openid-configuration

class ChatGPT extends OAuth2
{
    use PKCE;

    private const string ISSUER = 'https://auth.openai.com';

    private const string AUTHORIZE_URL = 'https://auth.openai.com/api/accounts/authorize';

    private const string TOKEN_URL = 'https://auth.openai.com/api/accounts/oauth/token';

    private const string JWKS_URL = 'https://auth.openai.com/.well-known/jwks.json';

    private const string NONCE_STATE_KEY = '_nonce';

    /**
     * @var array<int, string>
     */
    protected array $scopes = [
        'openid',
        'profile',
        'email',
    ];

    /**
     * @var array<string, mixed>
     */
    protected array $tokens = [];

    /**
     * @var array<string, mixed>
     */
    protected array $claims = [];

    private string $nonce = '';

    private ?Jwks $jwks = null;

    public function getName(): string
    {
        return 'chatgpt';
    }

    public function getLoginURL(): string
    {
        $state = $this->withNonceState($this->withPKCEState($this->state));

        return self::AUTHORIZE_URL . '?' . \http_build_query([
            'response_type' => 'code',
            'client_id' => $this->appID,
            'redirect_uri' => $this->callback,
            'scope' => \implode(' ', $this->getScopes()),
            'state' => \json_encode($state),
            'nonce' => $this->getNonce(),
            'code_challenge' => $this->getPKCEChallenge(),
            'code_challenge_method' => 'S256',
        ]);
    }

    /**
     * @param string $code
     *
     * @return array<string, mixed>
     */
    protected function getTokens(string $code): array
    {
        if (empty($this->tokens)) {
            $decoded = \json_decode($this->request(
                'POST',
                self::TOKEN_URL,
                $this->getTokenHeaders(),
                \http_build_query([
                    'grant_type' => 'authorization_code',
                    'code' => $code,
                    'redirect_uri' => $this->callback,
                    'code_verifier' => $this->getPKCEVerifier(),
                ])
            ), true);

            $this->tokens = \is_array($decoded) ? $decoded : [];
            $this->claims = $this->verifyIdToken($this->tokens['id_token'] ?? '');
        }

        return $this->tokens;
    }

    /**
     * Identity-only sign-in does not request a refresh token. When OpenAI
     * returns one, exchange it; otherwise keep the stored value.
     *
     * @param string $refreshToken
     *
     * @return array<string, mixed>
     */
    public function refreshTokens(string $refreshToken): array
    {
        if ($refreshToken === '') {
            return $this->tokens;
        }

        $decoded = \json_decode($this->request(
            'POST',
            self::TOKEN_URL,
            $this->getTokenHeaders(),
            \http_build_query([
                'grant_type' => 'refresh_token',
                'refresh_token' => $refreshToken,
            ])
        ), true);

        $this->tokens = \is_array($decoded) ? $decoded : [];

        if (empty($this->tokens['refresh_token'])) {
            $this->tokens['refresh_token'] = $refreshToken;
        }

        if (!empty($this->tokens['id_token'])) {
            // OIDC Core §12.2: a refresh response may omit `nonce`, and the
            // original login nonce is gone by the time the session is extended.
            $this->claims = $this->verifyIdToken($this->tokens['id_token'], nonceRequired: false);
        }

        return $this->tokens;
    }

    /**
     * Identity lives on the verified ID token. The access token is unused
     * and may be absent on identity-only grants.
     *
     * @param string $accessToken
     *
     * @return string
     */
    public function getUserID(string $accessToken): string
    {
        return \is_string($this->claims['sub'] ?? null) ? $this->claims['sub'] : '';
    }

    /**
     * @param string $accessToken
     *
     * @return string
     */
    public function getUserEmail(string $accessToken): string
    {
        return \is_string($this->claims['email'] ?? null) ? $this->claims['email'] : '';
    }

    /**
     * Treat the address as verified only when OpenAI returned a non-empty
     * email and a true `email_verified` claim.
     *
     * @param string $accessToken
     *
     * @return bool
     */
    public function isEmailVerified(string $accessToken): bool
    {
        return $this->getUserEmail($accessToken) !== '' && $this->isTrue($this->claims['email_verified'] ?? null);
    }

    /**
     * @param string $accessToken
     *
     * @return string
     */
    public function getUserName(string $accessToken): string
    {
        return \is_string($this->claims['name'] ?? null) ? $this->claims['name'] : '';
    }

    /**
     * @param string $accessToken
     *
     * @return string
     */
    public function getUserPhoto(string $accessToken): string
    {
        return \is_string($this->claims['picture'] ?? null) ? $this->claims['picture'] : '';
    }

    /**
     * Restore the PKCE verifier and OIDC nonce from the callback state so
     * the token exchange and ID token check can use the values generated
     * when the login URL was built.
     *
     * @param string $state
     *
     * @return array<string, mixed>|null
     */
    public function parseState(string $state): ?array
    {
        $parsed = \json_decode($state, true);

        if (!\is_array($parsed)) {
            return null;
        }

        $parsed = $this->restorePKCEState($parsed);

        return $this->restoreNonceState($parsed);
    }

    /**
     * @return array<int, string>
     */
    private function getTokenHeaders(): array
    {
        return [
            'Authorization: Basic ' . \base64_encode($this->appID . ':' . $this->appSecret),
            'Content-Type: application/x-www-form-urlencoded',
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private function verifyIdToken(mixed $idToken, bool $nonceRequired = true): array
    {
        if (!\is_string($idToken) || $idToken === '') {
            throw new Exception('OpenAI did not return an ID token.', 400);
        }

        try {
            return $this->getIdTokenVerifier()->verify(
                new Document([
                    'issuers' => [self::ISSUER],
                    'jwksUrl' => self::JWKS_URL,
                    'nonceRequired' => $nonceRequired,
                ]),
                $idToken,
                [$this->appID],
                $nonceRequired && $this->nonce !== '' ? $this->nonce : null,
            );
        } catch (AppwriteException $exception) {
            throw new Exception($exception->getMessage(), 401, $exception);
        }
    }

    private function getIdTokenVerifier(): IdTokenVerifier
    {
        if ($this->jwks === null) {
            $this->jwks = new Jwks(new Cache(new Memory()), $this->client);
        }

        return new IdTokenVerifier($this->jwks);
    }

    private function getNonce(): string
    {
        if ($this->nonce === '') {
            $this->nonce = $this->base64UrlEncode(\random_bytes(32));
        }

        return $this->nonce;
    }

    /**
     * @param array<string, mixed> $state
     * @return array<string, mixed>
     */
    private function withNonceState(array $state): array
    {
        $state[self::NONCE_STATE_KEY] = $this->encryptNonce($this->getNonce());

        return $state;
    }

    /**
     * @param array<string, mixed> $parsed
     * @return array<string, mixed>
     */
    private function restoreNonceState(array $parsed): array
    {
        $nonce = $parsed[self::NONCE_STATE_KEY] ?? null;

        if (\is_array($nonce)) {
            $this->nonce = $this->decryptNonce($nonce);
        }

        unset($parsed[self::NONCE_STATE_KEY]);

        return $parsed;
    }

    /**
     * @return array<string, string>
     */
    private function encryptNonce(string $nonce): array
    {
        $iv = OpenSSL::randomPseudoBytes(OpenSSL::cipherIVLength(OpenSSL::CIPHER_AES_128_GCM));
        $tag = null;

        $data = OpenSSL::encrypt($nonce, OpenSSL::CIPHER_AES_128_GCM, SigningKey::current(), OPENSSL_RAW_DATA, $iv, $tag);

        if ($data === false || $tag === null) {
            throw new \Exception('Failed to encrypt OIDC nonce.');
        }

        return [
            'data' => $this->base64UrlEncode($data),
            'iv' => \bin2hex($iv),
            'tag' => \bin2hex($tag),
        ];
    }

    /**
     * @param array<string, mixed> $payload
     */
    private function decryptNonce(array $payload): string
    {
        $data = $payload['data'] ?? '';
        $iv = $payload['iv'] ?? '';
        $tag = $payload['tag'] ?? '';

        if (!\is_string($data) || !\is_string($iv) || !\is_string($tag)) {
            return '';
        }

        if ($data === '' || $iv === '' || $tag === '') {
            return '';
        }

        if (!$this->isHex($iv) || !$this->isHex($tag)) {
            return '';
        }

        $decodedData = $this->base64UrlDecode($data);
        $decodedIv = \hex2bin($iv);
        $decodedTag = \hex2bin($tag);

        if ($decodedData === false || $decodedIv === false || $decodedTag === false) {
            return '';
        }

        foreach (SigningKey::accepted() as $key) {
            $nonce = OpenSSL::decrypt($decodedData, OpenSSL::CIPHER_AES_128_GCM, $key, OPENSSL_RAW_DATA, $decodedIv, $decodedTag);
            if (\is_string($nonce) && $nonce !== '') {
                return $nonce;
            }
        }

        return '';
    }

    private function isHex(string $value): bool
    {
        return \strlen($value) % 2 === 0 && \ctype_xdigit($value);
    }
}
