<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use Utopia\Video\DRM\FairPlay;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Key;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

final class FairPlayTest extends Providers
{
    private const string ENDPOINT = 'https://ksm.example.test/fairplay';

    private const string SECRET = 'a-secret-shared-with-the-key-server';

    private const string KID = '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e';

    private const string VALUE = '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c';

    private const string IV = '0123456789abcdef0123456789abcdef';

    protected function provider(): \Utopia\Video\DRM\FairPlay
    {
        return new FairPlay(self::certificate(), self::ENDPOINT, self::SECRET);
    }

    /**
     * @return array{FairPlay, FakeTransport}
     */
    private function connected(string $answer = "ckc\x00bytes"): array
    {
        $transport = new FakeTransport($answer);
        $provider = new FairPlay(self::certificate(), self::ENDPOINT, self::SECRET);
        $provider->setTransport($transport);

        return [$provider, $transport];
    }

    /**
     * The body of the first request, decoded.
     *
     * @return array<mixed>
     */
    private function sent(FakeTransport $transport): array
    {
        $body = \json_decode($transport->sent[0]['body'], true);
        $this->assertIsArray($body);

        return $body;
    }

    public function testServesItsCertificate(): void
    {
        $this->assertSame(self::certificate(), $this->provider()->certificate());
    }

    /**
     * Devices fetch the certificate, so a private key given in its place by
     * mistake would be published to every one of them.
     */
    public function testRefusesAPrivateKeyAsItsCertificate(): void
    {
        $key = \openssl_pkey_new(['private_key_type' => OPENSSL_KEYTYPE_RSA, 'private_key_bits' => 2048]);
        $this->assertNotFalse($key);
        $this->assertTrue(\openssl_pkey_export($key, $pem));
        $this->assertIsString($pem);
        $lines = \array_filter(\explode("\n", $pem), fn (string $line): bool => $line !== '' && ! \str_starts_with($line, '-----'));
        $der = (string) \base64_decode(\implode('', $lines), true);

        $this->expectException(Input::class);
        $this->expectExceptionMessage('Never the private key');

        new FairPlay($der, self::ENDPOINT, self::SECRET);
    }

    /**
     * The body and its signature are pinned. The signature was computed with
     * `openssl dgst -sha256 -hmac`, not with this code, so a key server written
     * in any language can check itself against the same pair.
     */
    public function testAsksTheKeyServerWithASignedRequest(): void
    {
        [$provider, $transport] = $this->connected();

        $license = $provider->license(
            Protection::FAIRPLAY,
            "spc\x00bytes",
            $this->protection(Protection::CBCS, new Key(self::KID, self::VALUE, self::IV)),
            new Policy(duration: 3600),
        );

        $this->assertSame("ckc\x00bytes", $license);
        $this->assertSame(self::ENDPOINT, $transport->sent[0]['url']);
        $this->assertSame('application/json', $transport->sent[0]['headers']['Content-Type']);
        $this->assertSame(
            '{"spc":"c3BjAGJ5dGVz","keyId":"9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e","key":"6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c","iv":"0123456789abcdef0123456789abcdef","duration":3600}',
            $transport->sent[0]['body'],
        );
        $this->assertSame(
            '7a12948b683662c377488708b1bfd0156c4697029b9aacf2f08e0cd740f8219b',
            $transport->sent[0]['headers'][FairPlay::SIGNATURE],
        );
    }

    public function testLeavesTheDurationToTheKeyServerWithoutAPolicy(): void
    {
        [$provider, $transport] = $this->connected();

        $provider->license(Protection::FAIRPLAY, 'spc', $this->protection(Protection::CBCS));

        $this->assertSame(0, $this->sent($transport)['duration']);
    }

    /**
     * A licence carries a 16-byte IV, and an 8-byte one is its first half.
     */
    public function testSendsAShortIvAtFullLength(): void
    {
        [$provider, $transport] = $this->connected();

        $provider->license(Protection::FAIRPLAY, 'spc', $this->protection(Protection::CBCS, new Key(self::KID, self::VALUE, '0123456789abcdef')));

        $this->assertSame('0123456789abcdef0000000000000000', $this->sent($transport)['iv']);
    }

    public function testAnEmptyAnswerIsAFailure(): void
    {
        [$provider] = $this->connected('');

        $this->expectException(Runtime::class);

        $provider->license(Protection::FAIRPLAY, 'spc', $this->protection(Protection::CBCS));
    }

    public function testAKeyServerThatRefusesIsAFailure(): void
    {
        $provider = $this->provider();
        $provider->setTransport(new FakeTransport(failure: new Runtime('The licence server answered with status 403')));

        $this->expectException(Runtime::class);

        $provider->license(Protection::FAIRPLAY, 'spc', $this->protection(Protection::CBCS));
    }

    public function testRefusesCenc(): void
    {
        [$provider, $transport] = $this->connected();

        try {
            $provider->license(Protection::FAIRPLAY, 'spc', $this->protection(Protection::CENC));
            $this->fail('FairPlay licensed a cenc key');
        } catch (Unsupported) {
            $this->assertSame([], $transport->sent, 'the key never left');
        }
    }

    /**
     * @return array<string, array{string, string, string}>
     */
    public static function unusable(): array
    {
        return [
            'no certificate' => ['', self::ENDPOINT, self::SECRET],
            'bytes that are not a certificate' => ["\x30\x82certificate", self::ENDPOINT, self::SECRET],
            'a certificate in PEM' => [self::pem(), self::ENDPOINT, self::SECRET],
            'an endpoint that is not a URL' => [self::certificate(), 'ksm.example.test', self::SECRET],
            'an endpoint of another scheme' => [self::certificate(), 'ftp://ksm.example.test/', self::SECRET],
            'a short secret' => [self::certificate(), self::ENDPOINT, 'short'],
        ];
    }

    /** The test certificate as PEM text, which the class takes only as DER. */
    private static function pem(): string
    {
        return "-----BEGIN CERTIFICATE-----\n".\chunk_split(\base64_encode(self::certificate()), 64, "\n")."-----END CERTIFICATE-----\n";
    }

    #[DataProvider('unusable')]
    public function testRefusesAnUnusableConfiguration(string $certificate, string $endpoint, string $secret): void
    {
        $this->expectException(Input::class);

        new FairPlay($certificate, $endpoint, $secret);
    }
}
