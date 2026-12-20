<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use Utopia\Video\DRM\Widevine;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Key;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

final class WidevineTest extends Providers
{
    /** Google's published test account. */
    private const string SIGNER = 'widevine_test';

    private const string SECRET = '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9';

    private const string IV = 'd58ce954203b7c9a9a9d467f59839249';

    protected function provider(): \Utopia\Video\DRM\Widevine
    {
        return new Widevine(self::SIGNER, self::SECRET, self::IV);
    }

    private function licensed(FakeTransport $transport, ?Policy $policy = null): string
    {
        $provider = new Widevine(self::SIGNER, self::SECRET, self::IV, 'https://license.example.test/');
        $provider->setTransport($transport);

        return $provider->license(
            Protection::WIDEVINE,
            "\x08\x01challenge",
            $this->protection(key: new Key('9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e', '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c')),
            $policy,
        );
    }

    /**
     * The vector was made with the openssl command line, not with this code:
     * printf '%s' '{"payload":"AA=="}' | openssl dgst -sha1 -binary
     *   | openssl enc -aes-256-cbc -K <secret> -iv <iv> | base64
     */
    public function testSignsAsTheServiceExpects(): void
    {
        $this->assertSame(
            'OxRagDyut7tj26X3oTC/js730HzT7juySed6j/ABkTw=',
            (new Widevine(self::SIGNER, self::SECRET, self::IV))->sign('{"payload":"AA=="}'),
        );
    }

    public function testWrapsTheRequestWithTheKeyAndASignature(): void
    {
        $transport = new FakeTransport((string) \json_encode(['status' => 'OK', 'license' => \base64_encode('licence bytes')]));

        $license = $this->licensed($transport);

        $this->assertSame('licence bytes', $license);
        $this->assertCount(1, $transport->sent);

        $sent = $transport->sent[0];
        $this->assertSame('https://license.example.test/cenc/getlicense/widevine_test', $sent['url']);
        $this->assertSame('application/json', $sent['headers']['Content-Type']);

        $body = \json_decode($sent['body'], true);
        $this->assertIsArray($body);
        $this->assertSame(self::SIGNER, $body['signer']);
        $this->assertIsString($body['request']);

        $message = (string) \base64_decode($body['request'], true);
        $this->assertSame((new Widevine(self::SIGNER, self::SECRET, self::IV))->sign($message), $body['signature']);

        $request = \json_decode($message, true);
        $this->assertIsArray($request);
        $this->assertSame(\base64_encode("\x08\x01challenge"), $request['payload']);
        $this->assertSame(self::SIGNER, $request['provider']);
        $this->assertSame('nzwaDlt9TCqObw0bKjxNXg==', $request['content_id']);
        $this->assertSame([[
            'track_type' => 'SD',
            'key_id' => 'nzwaDlt9TCqObw0bKjxNXg==',
            'key' => 'ay+OTBqdfj9bDC1Ob4obPA==',
        ]], $request['content_key_specs']);
        $this->assertArrayNotHasKey('policy_overrides', $request);
    }

    public function testCarriesThePolicyWhenOneIsGiven(): void
    {
        $transport = new FakeTransport((string) \json_encode(['status' => 'OK', 'license' => \base64_encode('licence')]));

        $this->licensed($transport, new Policy(duration: 3600));

        $body = \json_decode($transport->sent[0]['body'], true);
        $this->assertIsArray($body);
        $this->assertIsString($body['request']);
        $request = \json_decode((string) \base64_decode($body['request'], true), true);
        $this->assertIsArray($request);

        $this->assertSame([
            'can_play' => true,
            'can_persist' => false,
            'license_duration_seconds' => 3600,
            'rental_duration_seconds' => 3600,
            'playback_duration_seconds' => 3600,
        ], $request['policy_overrides']);
    }

    public function testARefusalCarriesTheServiceStatus(): void
    {
        $transport = new FakeTransport((string) \json_encode(['status' => 'INVALID_LICENSE_CHALLENGE']));

        try {
            $this->licensed($transport);
            $this->fail('a refusal has to throw');
        } catch (Runtime $e) {
            $this->assertStringContainsString('INVALID_LICENSE_CHALLENGE', $e->getMessage());
        }
    }

    public function testAnAnswerThatIsNotJsonIsAFailure(): void
    {
        $this->expectException(Runtime::class);

        $this->licensed(new FakeTransport('<html>bad gateway</html>'));
    }

    public function testAnUnreachableServiceIsAFailure(): void
    {
        $this->expectException(Runtime::class);

        $this->licensed(new FakeTransport(failure: new Runtime('could not connect')));
    }

    /**
     * @return array<string, array{string, string, string}>
     */
    public static function unusable(): array
    {
        return [
            'empty signer' => ['', self::SECRET, self::IV],
            'signer with a path' => ['a/b', self::SECRET, self::IV],
            'short secret' => [self::SIGNER, 'abcd', self::IV],
            'secret not hex' => [self::SIGNER, \str_repeat('z', 64), self::IV],
            'short iv' => [self::SIGNER, self::SECRET, 'abcd'],
        ];
    }

    #[DataProvider('unusable')]
    public function testRefusesUnusableCredentials(string $signer, string $secret, string $iv): void
    {
        $this->expectException(Input::class);

        new Widevine($signer, $secret, $iv);
    }

    public function testKeepsItsSecretsOutOfAStackTrace(): void
    {
        try {
            new Widevine(self::SIGNER, self::SECRET, 'short');
            $this->fail('an unusable IV has to throw');
        } catch (Input $e) {
            $this->assertStringNotContainsString(self::SECRET, $e->getTraceAsString());
        }
    }
}
