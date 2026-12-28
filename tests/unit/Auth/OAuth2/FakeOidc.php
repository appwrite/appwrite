<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OAuth2;

use Appwrite\Auth\OAuth2\Oidc;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;

final class FakeOidc extends Oidc
{
    public const string USERINFO_ENDPOINT = 'https://idp.example.com/userinfo';

    /**
     * @param array<string, mixed> $userinfo Body the userinfo endpoint answers with
     */
    public function __construct(private readonly array $userinfo)
    {
        parent::__construct(new Client(new CurlAdapter()), 'client-id', \json_encode(['clientSecret' => 'client-secret', 'userInfoEndpoint' => self::USERINFO_ENDPOINT], JSON_THROW_ON_ERROR), 'https://example.com/callback');
    }

    protected function request(string $method, string $url = '', array $headers = [], string $payload = ''): string
    {
        return \json_encode($url === self::USERINFO_ENDPOINT ? $this->userinfo : [], JSON_THROW_ON_ERROR);
    }
}
