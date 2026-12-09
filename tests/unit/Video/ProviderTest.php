<?php

declare(strict_types=1);

namespace Tests\Unit\Video;

use Appwrite\Video\Provider;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Video\Fakes\Transport;
use Utopia\Database\Document;
use Utopia\Http\Http;
use Utopia\Video\DRM\ClearKey;
use Utopia\Video\DRM\FairPlay;
use Utopia\Video\DRM\PlayReady;
use Utopia\Video\DRM\Widevine;
use Utopia\Video\Exception\Input;
use Utopia\Video\Key;
use Utopia\Video\Protection;

final class ProviderTest extends TestCase
{
    /** Google's published test account. */
    private const SECRET = '1ae8ccd0e7985cc0b6203a55855a1034afc252980e970ca90e5202689f947ab9';

    private const IV = 'd58ce954203b7c9a9a9d467f59839249';

    /** Microsoft's published test key seed. */
    private const SEED = 'XVBovsmzhP9gRIZxWfFta3VVRPzVEWmJsazEJ46I';

    private const KEY_SERVER_SECRET = 'a-secret-shared-with-the-key-server';

    private string $mode = Http::MODE_TYPE_PRODUCTION;

    protected function setUp(): void
    {
        $this->mode = match (true) {
            Http::isDevelopment() => Http::MODE_TYPE_DEVELOPMENT,
            Http::isStage() => Http::MODE_TYPE_STAGE,
            default => Http::MODE_TYPE_PRODUCTION,
        };
    }

    protected function tearDown(): void
    {
        Http::setMode($this->mode);
    }

    /**
     * @param array<string, mixed> $credentials
     * @param array<string, mixed> $options
     */
    private function provider(string $type, array $credentials = [], array $options = [], bool $enabled = true, string $id = ''): Provider
    {
        return new Provider(new Document([
            '$id' => $id !== '' ? $id : $type,
            'provider' => $type,
            'enabled' => $enabled,
            'credentials' => $credentials,
            'options' => $options,
        ]));
    }

    private function widevine(): Provider
    {
        return $this->provider(Provider::WIDEVINE, ['secret' => self::SECRET, 'iv' => self::IV], ['signer' => 'widevine_test']);
    }

    private function fairplay(): Provider
    {
        return $this->provider(Provider::FAIRPLAY, [
            'certificate' => \base64_encode('certificate'),
            'secret' => self::KEY_SERVER_SECRET,
        ], ['endpoint' => 'https://ksm.example.test/fairplay']);
    }

    public function testOffersEveryRealSystemEverywhere(): void
    {
        Http::setMode(Http::MODE_TYPE_PRODUCTION);

        foreach ([Provider::WIDEVINE, Provider::PLAYREADY, Provider::FAIRPLAY] as $type) {
            $this->assertTrue(Provider::allowed($type), $type);
        }

        $this->assertFalse(Provider::allowed('marlin'));
    }

    /**
     * Clear Key hands keys out in the open, so only development offers it. An
     * allowlist: a stage instance refuses it like production.
     */
    #[DataProvider('modes')]
    public function testOffersClearKeyInDevelopmentOnly(string $mode, bool $allowed): void
    {
        Http::setMode($mode);

        $this->assertSame($allowed, Provider::allowed(Provider::CLEARKEY));
    }

    /**
     * @return \Iterator<string, array{string, bool}>
     */
    public static function modes(): \Iterator
    {
        yield 'development' => [Http::MODE_TYPE_DEVELOPMENT, true];
        yield 'stage' => [Http::MODE_TYPE_STAGE, false];
        yield 'production' => [Http::MODE_TYPE_PRODUCTION, false];
    }

    public function testLicensesTheSystemsOfItsType(): void
    {
        $this->assertSame([Protection::WIDEVINE], $this->widevine()->systems());
        $this->assertSame([Protection::FAIRPLAY], $this->fairplay()->systems());
        $this->assertSame([], $this->provider('marlin')->systems());
    }

    public function testNamesWhatItStillLacks(): void
    {
        $this->assertSame(['secret', 'iv', 'signer'], $this->provider(Provider::WIDEVINE)->missing());
        $this->assertSame(['endpoint'], $this->provider(Provider::PLAYREADY, ['seed' => self::SEED])->missing());
        $this->assertSame(['certificate', 'secret', 'endpoint'], $this->provider(Provider::FAIRPLAY)->missing());
        $this->assertSame([], $this->provider(Provider::CLEARKEY)->missing());
        $this->assertSame([], $this->widevine()->missing());
    }

    public function testOnlyAPlayReadySeedIssuesKeys(): void
    {
        $this->assertTrue($this->provider(Provider::PLAYREADY, ['seed' => self::SEED], ['endpoint' => 'https://playready.example.test/'])->issues());
        $this->assertFalse($this->provider(Provider::PLAYREADY, [], ['endpoint' => 'https://playready.example.test/'])->issues());
        $this->assertFalse($this->widevine()->issues());
    }

    public function testFitsBesideProvidersOfOtherSystems(): void
    {
        $this->assertNull($this->widevine()->conflict([$this->fairplay(), $this->provider(Provider::CLEARKEY)]));
    }

    public function testIgnoresItselfAmongTheEnabled(): void
    {
        $this->assertNull($this->widevine()->conflict([$this->widevine()]));
    }

    public function testRefusesASecondProviderForOneSystem(): void
    {
        $conflict = $this->widevine()->conflict([$this->provider(Provider::WIDEVINE, id: 'other')]);

        $this->assertNotNull($conflict);
        $this->assertStringContainsString('already licenses widevine', $conflict);
    }

    /**
     * Only a seeded PlayReady account issues keys today, so two issuers also
     * share a system; either rule keeps the second one off.
     */
    public function testRefusesASecondProviderThatIssuesKeys(): void
    {
        $seeded = fn (string $id) => $this->provider(Provider::PLAYREADY, ['seed' => self::SEED], ['endpoint' => 'https://playready.example.test/'], id: $id);

        $this->assertNotNull($seeded('one')->conflict([$seeded('two')]));
    }

    public function testTurnsItsDurationIntoAPolicy(): void
    {
        $this->assertNull($this->widevine()->policy());
        $this->assertSame(3600, $this->provider(Provider::WIDEVINE, options: ['duration' => 3600])->policy()?->duration);
    }

    public function testBuildsTheLibraryProviderOfItsType(): void
    {
        $transport = new Transport();

        $this->assertInstanceOf(Widevine::class, $this->widevine()->adapter($transport));
        $this->assertInstanceOf(PlayReady::class, $this->provider(Provider::PLAYREADY, [], ['endpoint' => 'https://playready.example.test/'])->adapter($transport));
        $this->assertInstanceOf(FairPlay::class, $this->fairplay()->adapter($transport));
        $this->assertInstanceOf(ClearKey::class, $this->provider(Provider::CLEARKEY)->adapter($transport));
    }

    public function testDecodesTheFairPlayCertificate(): void
    {
        $this->assertSame('certificate', $this->fairplay()->adapter(new Transport())->certificate());
    }

    public function testReachesItsServerThroughTheTransportItIsGiven(): void
    {
        $transport = new Transport('<licence/>');
        $playready = $this->provider(Provider::PLAYREADY, [], ['endpoint' => 'https://playready.example.test/?kid={kid}']);

        $playready->adapter($transport)->license(
            Protection::PLAYREADY,
            '<challenge/>',
            new Protection(Protection::CENC, new Key('9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e', '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c')),
        );

        $this->assertSame('https://playready.example.test/?kid=9f3c1a0e-5b7d-4c2a-8e6f-0d1b2a3c4d5e', $transport->sent[0]['url']);
    }

    /**
     * The address is a setting and the secret a credential: each has to reach
     * the library from its own part of the row.
     */
    public function testAsksTheFairPlayKeyServerItIsGiven(): void
    {
        $transport = new Transport('ckc');

        $this->fairplay()->adapter($transport)->license(
            Protection::FAIRPLAY,
            'spc',
            new Protection(Protection::CBCS, new Key('9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e', '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c', \str_repeat('0', 32))),
        );

        $this->assertSame('https://ksm.example.test/fairplay', $transport->sent[0]['url']);
        $this->assertSame(\hash_hmac('sha256', $transport->sent[0]['body'], self::KEY_SERVER_SECRET), $transport->sent[0]['headers'][FairPlay::SIGNATURE]);
    }

    public function testRefusesCredentialsTheLibraryCannotUse(): void
    {
        $this->expectException(Input::class);

        $this->provider(Provider::WIDEVINE, ['secret' => 'short', 'iv' => self::IV], ['signer' => 'widevine_test'])->adapter(new Transport());
    }

    public function testRefusesAnUnknownType(): void
    {
        $this->expectException(Input::class);

        $this->provider('marlin')->adapter(new Transport());
    }
}
