<?php

namespace Appwrite\Auth;

use Appwrite\Auth\OAuth2\Exception;
use Psr\Http\Client\ClientExceptionInterface;
use Utopia\Client\Client;
use Utopia\Client\Exception\DestinationException;
use Utopia\Psr7\ContentType;
use Utopia\Psr7\Header;
use Utopia\Psr7\Request\Factory as RequestFactory;

abstract class OAuth2
{
    /**
     * @var string
     */
    protected string $appID;

    /**
     * @var string
     */
    protected string $appSecret;

    /**
     * @var string
     */
    protected string $callback;

    /**
     * @var array
     */
    protected array $state;

    /**
     * @var array
     */
    protected array $scopes;

    protected string $deviceId = '';

    /**
     * Whether a request to the provider failed to arrive, which request() answers with an empty body.
     */
    private bool $unreachable = false;

    /**
     * OAuth2 constructor.
     *
     * @param Client $client Carries every request to the provider; its destination decides which addresses it may reach
     * @param string $appId
     * @param string $appSecret
     * @param string $callback
     * @param array  $state
     * @param array $scopes
     */
    public function __construct(protected readonly Client $client, string $appId, string $appSecret, string $callback, array $state = [], array $scopes = [])
    {
        $this->appID = $appId;
        $this->appSecret = $appSecret;
        $this->callback = $callback;
        $this->state = $state;
        foreach ($scopes as $scope) {
            $this->addScope($scope);
        }
    }

    /**
     * Device the provider reported on the callback, for providers that bind tokens to it.
     */
    public function setDeviceId(string $deviceId): void
    {
        $this->deviceId = $deviceId;
    }

    /**
     * @return string
     */
    abstract public function getName(): string;

    /**
     * @return string
     */
    abstract public function getLoginURL(): string;

    public function isUnreachable(): bool
    {
        return $this->unreachable;
    }

    /**
     * @param string $code
     *
     * @return array
     */
    abstract protected function getTokens(string $code): array;

    /**
     * @param string $refreshToken
     *
     * @return array
     */
    abstract public function refreshTokens(string $refreshToken): array;

    /**
     * @param string $accessToken
     *
     * @return string
     */
    abstract public function getUserID(string $accessToken): string;

    /**
     * @param string $accessToken
     *
     * @return string
     */
    abstract public function getUserEmail(string $accessToken): string;

    /**
     * Check if the OAuth email is verified
     *
     * @param string $accessToken
     *
     * @return bool
     */
    abstract public function isEmailVerified(string $accessToken): bool;

    /**
     * Whether a provider's boolean claim is true, sent as a boolean or, as some providers do, the string "true"
     */
    protected function isTrue(mixed $claim): bool
    {
        return $claim === true || (\is_string($claim) && \strtolower($claim) === 'true');
    }

    /**
     * @param string $accessToken
     *
     * @return string
     */
    abstract public function getUserName(string $accessToken): string;

    /**
     * Return the URL of the user's profile photo from the provider.
     *
     * Returns an empty string when the provider does not expose a photo or
     * the user has not set one. Concrete adapters override this only when
     * their API reliably provides a photo URL; the base implementation is a
     * safe no-op so all existing adapters remain valid without changes.
     *
     * @param string $accessToken
     *
     * @return string
     */
    public function getUserPhoto(string $accessToken): string
    {
        return '';
    }

    /**
     * Whether the provider's identity may only be linked to an account that
     * is already signed in, never used to sign in.
     *
     * Sign-in trusts getUserID() to name one person. A provider whose grant
     * names something people share, such as a workspace, would let anyone
     * who can authorize it sign in as whoever linked it first, so such a
     * provider returns true here.
     *
     * @return bool
     */
    public function isLinkOnly(): bool
    {
        return false;
    }

    /**
     * @param $scope
     *
     * @return $this
     */
    protected function addScope(string $scope): OAuth2
    {
        // Add a scope to the scopes array if it isn't already present
        if (!\in_array($scope, $this->scopes)) {
            $this->scopes[] = $scope;
        }

        return $this;
    }

    /**
     * @return array
     */
    protected function getScopes(): array
    {
        return $this->scopes;
    }

    /**
     * @param string $code
     *
     * @return string
     */
    public function getAccessToken(string $code): string
    {
        $tokens = $this->getTokens($code);

        return $tokens['access_token'] ?? '';
    }

    /**
     * @param string $code
     *
     * @return string
     */
    public function getRefreshToken(string $code): string
    {
        $tokens = $this->getTokens($code);

        return $tokens['refresh_token'] ?? '';
    }

    /**
     * @param string $code
     *
     * @return int
     */
    public function getAccessTokenExpiry(string $code): int
    {
        $tokens = $this->getTokens($code);

        return $tokens['expires_in'] ?? 0;
    }

    // The parseState function was designed specifically for Amazon OAuth2 Adapter to override.
    // The response from Amazon is html encoded and hence it needs to be html_decoded before
    // json_decoding
    /**
     * @param $state
     *
     * @return array
     */
    public function parseState(string $state)
    {
        return \json_decode($state, true);
    }

    /**
     * @param string $method
     * @param string $url
     * @param array  $headers
     * @param string $payload
     *
     * @return string
     */
    protected function request(string $method, string $url = '', array $headers = [], string $payload = ''): string
    {
        $fields = [Header::USER_AGENT => 'Appwrite OAuth2'];
        foreach ($headers as $header) {
            [$name, $value] = \array_map(trim(...), \explode(':', $header, 2)) + [1 => ''];
            $fields[$name] = $value;
        }

        $factory = new RequestFactory();
        $request = empty($payload)
            ? $factory->createRequest($method, $url)
            : $factory->body($method, $url, $payload, ContentType::FORM_URLENCODED);
        foreach ($fields as $name => $value) {
            $request = $request->withHeader($name, $value);
        }

        try {
            $response = $this->client->sendRequest($request);
        } catch (DestinationException $exception) {
            throw new Exception($exception->getMessage(), 400);
        } catch (ClientExceptionInterface) {
            $this->unreachable = true;
            return '';
        }

        $body = (string) $response->getBody();

        if ($response->getStatusCode() >= 400) {
            throw new Exception($body, $response->getStatusCode());
        }

        return $body;
    }
}
