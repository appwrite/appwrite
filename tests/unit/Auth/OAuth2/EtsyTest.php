<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OAuth2;

use Appwrite\Auth\OAuth2\Etsy;
use PHPUnit\Framework\TestCase;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client;

final class EtsyTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();
        \putenv('_APP_OPENSSL_KEY_V1=unit-test-openssl-key');
    }

    protected function tearDown(): void
    {
        \putenv('_APP_OPENSSL_KEY_V1');
        parent::tearDown();
    }

    public function testLoginURL(): void
    {
        $oauth2 = new Etsy(new Client(new CurlAdapter()), 'client-id', 'client-secret', 'https://example.com/callback', [], ['transactions_r']);

        $url = \parse_url($oauth2->getLoginURL());
        \parse_str((string) ($url['query'] ?? ''), $query);

        $this->assertSame('www.etsy.com', $url['host']);
        $this->assertSame('/oauth/connect', $url['path']);
        $this->assertSame('code', $query['response_type']);
        $this->assertSame('client-id', $query['client_id']);
        $this->assertSame('https://example.com/callback', $query['redirect_uri']);
        $this->assertSame('email_r profile_r transactions_r', $query['scope']);
        $this->assertSame('S256', $query['code_challenge_method']);
    }
}
