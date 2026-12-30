<?php

declare(strict_types=1);

namespace Tests\Unit\Video;

use Appwrite\Video\Provider;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class ProviderTest extends TestCase
{
    private const KEY_ID = 'aa0151d7-081c-4699-a049-fc584556c9d2';

    /** 32 bytes, made for these tests. */
    private const KEY = 'RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=';

    private const WIDEVINE = 'https://tenant.drm-widevine-licensing.axprod.net/AcquireLicense';

    private const PLAYREADY = 'https://tenant.drm-playready-licensing.axprod.net/AcquireLicense';

    private const FAIRPLAY = 'https://tenant.drm-fairplay-licensing.axprod.net/AcquireLicense';

    /** A certificate signed by itself for these tests, DER in base64. */
    private static function certificate(): string
    {
        return \trim((string) \file_get_contents(__DIR__ . '/../../resources/drm/certificate.txt'));
    }

    /** The private key of that certificate, DER in base64: what must never be stored in its place. */
    private static function privateKey(): string
    {
        return \trim((string) \file_get_contents(__DIR__ . '/../../resources/drm/private-key.txt'));
    }

    /**
     * An Axinom provider as it is stored.
     *
     * @param array<string, mixed> $options
     * @param array<string, mixed> $credentials
     */
    private static function axinom(array $options = [], array $credentials = ['communicationKey' => self::KEY], string $id = 'axinom'): Document
    {
        return new Document([
            '$id' => $id,
            'provider' => Provider::AXINOM,
            'enabled' => true,
            'credentials' => $credentials,
            'options' => \array_merge(['communicationKeyId' => self::KEY_ID], $options),
        ]);
    }

    public function testAxinomLicensesTheSystemsItHasAServiceFor(): void
    {
        $provider = new Provider(false);

        $this->assertSame([], $provider->systems(self::axinom()));
        $this->assertSame([Provider::WIDEVINE], $provider->systems(self::axinom(['widevineEndpoint' => self::WIDEVINE])));
        $this->assertSame([Provider::PLAYREADY], $provider->systems(self::axinom(['playreadyEndpoint' => self::PLAYREADY])));
        $this->assertSame(
            [Provider::WIDEVINE, Provider::PLAYREADY, Provider::FAIRPLAY],
            $provider->systems(self::axinom([
                'widevineEndpoint' => self::WIDEVINE,
                'playreadyEndpoint' => self::PLAYREADY,
                'fairplayEndpoint' => self::FAIRPLAY,
                'fairplayCertificate' => self::certificate(),
            ])),
        );
    }

    /**
     * A device asks for the certificate before it can ask for a licence, so a
     * FairPlay service without one licenses nothing.
     */
    public function testFairPlayIsLicensedOnlyWithItsCertificate(): void
    {
        $provider = new Provider(false);

        $this->assertSame([], $provider->systems(self::axinom(['fairplayEndpoint' => self::FAIRPLAY])));
        $this->assertSame([], $provider->systems(self::axinom(['fairplayCertificate' => self::certificate()])));
        $this->assertSame(
            [Provider::WIDEVINE],
            $provider->systems(self::axinom(['widevineEndpoint' => self::WIDEVINE, 'fairplayEndpoint' => self::FAIRPLAY])),
        );
    }

    public function testClearKeyLicensesItselfAndLacksNothing(): void
    {
        $provider = new Provider(true);
        $clearKey = new Document(['$id' => 'clearkey', 'provider' => Provider::CLEARKEY, 'enabled' => true]);

        $this->assertSame([Provider::CLEARKEY], $provider->systems($clearKey));
        $this->assertSame([], $provider->missing($clearKey));
        $this->assertNull($provider->invalid($clearKey));
    }

    public function testClearKeyIsOfferedInDevelopmentAlone(): void
    {
        $this->assertTrue((new Provider(true))->allowed(Provider::CLEARKEY));
        $this->assertFalse((new Provider(false))->allowed(Provider::CLEARKEY));

        foreach ([true, false] as $development) {
            $this->assertTrue((new Provider($development))->allowed(Provider::AXINOM));
            $this->assertFalse((new Provider($development))->allowed('widevine'));
            $this->assertFalse((new Provider($development))->allowed(''));
        }
    }

    public function testMissingNamesWhatAnEnabledProviderLacks(): void
    {
        $provider = new Provider(false);

        $this->assertSame([], $provider->missing(self::axinom(['widevineEndpoint' => self::WIDEVINE])));
        $this->assertSame(
            ['communicationKeyId', 'communicationKey', 'a licence service endpoint'],
            $provider->missing(new Document(['$id' => 'axinom', 'provider' => Provider::AXINOM])),
        );
        $this->assertSame(['communicationKey'], $provider->missing(self::axinom(['widevineEndpoint' => self::WIDEVINE], [])));
        $this->assertSame(['a licence service endpoint'], $provider->missing(self::axinom()));
        // A certificate alone reaches no licence service.
        $this->assertSame(['a licence service endpoint'], $provider->missing(self::axinom(['fairplayCertificate' => self::certificate()])));
        $this->assertSame(['fairplayCertificate'], $provider->missing(self::axinom(['fairplayEndpoint' => self::FAIRPLAY])));
        $this->assertSame(
            ['fairplayCertificate'],
            $provider->missing(self::axinom(['widevineEndpoint' => self::WIDEVINE, 'fairplayEndpoint' => self::FAIRPLAY])),
        );
    }

    public function testValuesAProviderCanBeUsedWithAreAccepted(): void
    {
        $provider = new Provider(false);

        $this->assertNull($provider->invalid(self::axinom()));
        $this->assertNull($provider->invalid(self::axinom(['communicationKeyId' => \strtoupper(self::KEY_ID)])));
        $this->assertNull($provider->invalid(self::axinom(['fairplayCertificate' => self::certificate()])));
        // As a certificate is often pasted: in lines.
        $this->assertNull($provider->invalid(self::axinom(['fairplayCertificate' => \chunk_split(self::certificate(), 64, "\n")])));
        // Nothing given yet is nothing to refuse: the provider cannot be enabled, and says what it lacks.
        $this->assertNull($provider->invalid(new Document(['$id' => 'axinom', 'provider' => Provider::AXINOM])));
    }

    /**
     * @return \Iterator<string, array{array<string, mixed>, array<string, mixed>, string}>
     */
    public static function unusable(): \Iterator
    {
        $certificate = (string) \base64_decode(self::certificate(), true);
        $privateKey = (string) \base64_decode(self::privateKey(), true);

        yield 'a key ID that is no GUID' => [['communicationKeyId' => 'communication-key'], ['communicationKey' => self::KEY], 'communicationKeyId'];
        yield 'a key ID without its dashes' => [['communicationKeyId' => \str_replace('-', '', self::KEY_ID)], ['communicationKey' => self::KEY], 'communicationKeyId'];
        yield 'a key ID with a digit that is not hexadecimal' => [['communicationKeyId' => 'g' . \substr(self::KEY_ID, 1)], ['communicationKey' => self::KEY], 'communicationKeyId'];
        yield 'a key ID with a line break behind it' => [['communicationKeyId' => self::KEY_ID . "\n"], ['communicationKey' => self::KEY], 'communicationKeyId'];
        yield 'a key that is not base64' => [[], ['communicationKey' => \str_repeat('*', 44)], 'communicationKey'];
        yield 'a key of 16 bytes' => [[], ['communicationKey' => \base64_encode(\random_bytes(16))], 'communicationKey'];
        yield 'a key in hex' => [[], ['communicationKey' => \bin2hex(\random_bytes(32))], 'communicationKey'];
        yield 'a key without its padding' => [[], ['communicationKey' => \rtrim(self::KEY, '=')], 'communicationKey'];
        yield 'a certificate that is not base64' => [['fairplayCertificate' => '***'], ['communicationKey' => self::KEY], 'fairplayCertificate'];
        yield 'a certificate that is none' => [['fairplayCertificate' => \base64_encode('certificate')], ['communicationKey' => self::KEY], 'fairplayCertificate'];
        // Devices are handed the certificate as it is stored: a private key in
        // its place, or left behind it, would be handed to every one of them.
        yield 'a private key' => [['fairplayCertificate' => self::privateKey()], ['communicationKey' => self::KEY], 'fairplayCertificate'];
        yield 'a private key behind the certificate' => [['fairplayCertificate' => \base64_encode($certificate . $privateKey)], ['communicationKey' => self::KEY], 'fairplayCertificate'];
        yield 'a certificate in PEM' => [['fairplayCertificate' => "-----BEGIN CERTIFICATE-----\n" . self::certificate() . "\n-----END CERTIFICATE-----"], ['communicationKey' => self::KEY], 'fairplayCertificate'];
    }

    /**
     * @param array<string, mixed> $options
     * @param array<string, mixed> $credentials
     */
    #[DataProvider('unusable')]
    public function testValuesAProviderCannotBeUsedWithAreRefused(array $options, array $credentials, string $param): void
    {
        $reason = (new Provider(false))->invalid(self::axinom($options, $credentials));

        $this->assertNotNull($reason);
        $this->assertStringStartsWith('Invalid `' . $param . '` param: ', $reason);
        // The reason never repeats the secret it refuses.
        $this->assertStringNotContainsString((string) ($credentials['communicationKey'] ?? self::KEY), $reason);
    }

    /**
     * One provider licenses each system. CE's own types share none, so the rule
     * is the edition's: its type licenses systems Axinom can license too.
     */
    public function testTwoEnabledProvidersNeverLicenseTheSameSystem(): void
    {
        $edition = new class (false) extends Provider {
            public function systems(Document $provider): array
            {
                return $provider->getAttribute('provider') === 'house'
                    ? [Provider::WIDEVINE, Provider::PLAYREADY]
                    : parent::systems($provider);
            }
        };
        $house = new Document(['$id' => 'ours', 'provider' => 'house', 'enabled' => true]);
        $clearKey = new Document(['$id' => 'clearkey', 'provider' => Provider::CLEARKEY, 'enabled' => true]);
        $everySystem = self::axinom([
            'widevineEndpoint' => self::WIDEVINE,
            'playreadyEndpoint' => self::PLAYREADY,
            'fairplayEndpoint' => self::FAIRPLAY,
            'fairplayCertificate' => self::certificate(),
        ]);
        $fairPlayAlone = self::axinom(['fairplayEndpoint' => self::FAIRPLAY, 'fairplayCertificate' => self::certificate()]);

        $this->assertSame('Provider "ours" already licenses widevine, playready.', $edition->conflict($everySystem, [$clearKey, $house]));
        $this->assertSame('Provider "axinom" already licenses playready.', $edition->conflict($house, [self::axinom(['playreadyEndpoint' => self::PLAYREADY])]));
        // Each licenses what the other does not.
        $this->assertNull($edition->conflict($fairPlayAlone, [$clearKey, $house]));
        $this->assertNull($edition->conflict($house, [$fairPlayAlone, $clearKey]));
        // A provider is in the list of the enabled ones when it is updated: it never conflicts with itself.
        $this->assertNull($edition->conflict($everySystem, [$everySystem, $clearKey]));
        $this->assertNull($edition->conflict($everySystem, []));

        // Without the edition there is nothing to share.
        $this->assertNull((new Provider(true))->conflict($everySystem, [$clearKey, $house]));
    }
}
