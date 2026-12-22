<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OAuth2;

use Appwrite\Auth\OAuth2;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\RequestInterface;
use Psr\Http\Message\ResponseInterface;
use Utopia\Client\Adapter;
use Utopia\Client\Client;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream\Factory as StreamFactory;

/**
 * What the providers Rust serves too are sent during a sign-in. Rust runs the same
 * cases, so a request changed on one side fails on the other.
 */
final class ProviderRequestsTest extends TestCase
{
    private const string FIXTURE = __DIR__ . '/../../../resources/oauth2/provider-requests.json';

    private const array HEADERS = ['accept', 'authorization', 'content-type', 'user-agent'];

    /**
     * @var array<array<string, mixed>>
     */
    private array $requests = [];

    /**
     * @return iterable<string, array{array<string, mixed>}>
     */
    public static function cases(): iterable
    {
        foreach (self::fixture()['cases'] as $case) {
            yield $case['name'] => [$case];
        }
    }

    /**
     * @param array<string, mixed> $case
     */
    #[DataProvider('cases')]
    public function testSignInSendsTheSharedRequests(array $case): void
    {
        $fixture = self::fixture();
        $provider = $this->provider($case, $case['answers']);

        $this->assertSame($case['loginUrl'], $provider->getLoginURL());

        $accessToken = $provider->getAccessToken($fixture['code']);
        $this->assertSame($case['answers'][0]['access_token'], $accessToken);
        $this->assertSame($case['answers'][0]['refresh_token'], $provider->getRefreshToken($fixture['code']));
        $this->assertSame($case['answers'][0]['expires_in'], $provider->getAccessTokenExpiry($fixture['code']));
        $this->assertSame($case['user'], [
            'id' => $provider->getUserID($accessToken),
            'email' => $provider->getUserEmail($accessToken),
            'verified' => $provider->isEmailVerified($accessToken),
            'name' => $provider->getUserName($accessToken),
            'photo' => $provider->getUserPhoto($accessToken),
        ]);
        $this->assertSame($case['requests'], $this->requests);
    }

    /**
     * @param array<string, mixed> $case
     */
    #[DataProvider('cases')]
    public function testRefreshSendsTheSharedRequest(array $case): void
    {
        $this->provider($case, [$case['answers'][0]])->refreshTokens(self::fixture()['refreshToken']);

        $this->assertSame([$case['refresh']], $this->requests);
    }

    /**
     * @return array<string, mixed>
     */
    private static function fixture(): array
    {
        return \json_decode((string) \file_get_contents(self::FIXTURE), true, flags: JSON_THROW_ON_ERROR);
    }

    /**
     * @param array<string, mixed> $case
     * @param array<mixed> $answers
     */
    private function provider(array $case, array $answers): OAuth2
    {
        $adapter = $this->createStub(Adapter::class);
        $adapter->method('sendRequest')->willReturnCallback(function (RequestInterface $request) use (&$answers): ResponseInterface {
            $headers = [];
            foreach (self::HEADERS as $name) {
                if ($request->hasHeader($name)) {
                    $headers[$name] = $request->getHeaderLine($name);
                }
            }
            $this->requests[] = [
                'method' => $request->getMethod(),
                'url' => (string) $request->getUri(),
                'headers' => $headers,
                'body' => $this->unsigned((string) $request->getBody()),
            ];

            return new Response(body: (new StreamFactory())->createStream(\json_encode(\array_shift($answers), JSON_THROW_ON_ERROR)));
        });

        $secret = $case['secret'];
        if ($case['provider'] === 'apple') {
            $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_EC, 'curve_name' => 'prime256v1']);
            $this->assertNotFalse($key);
            \openssl_pkey_export($key, $secret['p8']);
        }

        $class = '\\Appwrite\\Auth\\OAuth2\\' . \ucfirst($case['provider']);
        $fixture = self::fixture();

        return new $class(
            new Client($adapter),
            $fixture['clientId'],
            \is_array($secret) ? \json_encode($secret, JSON_THROW_ON_ERROR) : $secret,
            $fixture['callback'],
            $fixture['state'],
            $fixture['scopes'],
        );
    }

    /**
     * The body without Apple's client secret, which is signed anew for each request.
     */
    private function unsigned(string $body): string
    {
        $fields = \explode('&', $body);
        foreach ($fields as $index => $field) {
            if (!\str_starts_with($field, 'client_secret=eyJ')) {
                continue;
            }
            $parts = \explode('.', $field);
            $this->assertCount(3, $parts);
            $this->assertSame(86, \strlen($parts[2]));
            $fields[$index] = 'client_secret=<jwt>';
        }

        return \implode('&', $fields);
    }
}
