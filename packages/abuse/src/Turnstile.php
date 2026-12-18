<?php

namespace Utopia\Abuse;

use Psr\Http\Client\ClientExceptionInterface;
use Psr\Http\Client\ClientInterface;
use Utopia\Client\Adapter\Curl\Client as CurlClient;
use Utopia\Client\Client;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory;

/**
 * @see https://developers.cloudflare.com/turnstile/get-started/server-side-validation/
 */
final readonly class Turnstile
{
    public const string URL = 'https://challenges.cloudflare.com/turnstile/v0/siteverify';

    public function __construct(
        private string $secret,
        private ClientInterface $client = new Client(new CurlClient()),
    ) {
    }

    /**
     * Returns true when Cloudflare verifies the token and reports no error. Each token verifies once.
     * When a hostname is given, the token must also have been solved on that hostname.
     *
     * @throws ClientExceptionInterface
     */
    public function verify(string $response, string $ip, string $hostname = ''): bool
    {
        $request = new Factory()->form(Method::POST, self::URL, [
            'secret' => $this->secret,
            'response' => $response,
            'remoteip' => $ip,
        ]);

        $body = \json_decode((string) $this->client->sendRequest($request)->getBody(), true);

        if (!\is_array($body) || ($body['success'] ?? false) !== true || !empty($body['error-codes'])) {
            return false;
        }

        return $hostname === '' || ($body['hostname'] ?? null) === $hostname;
    }
}
