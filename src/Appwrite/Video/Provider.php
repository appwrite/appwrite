<?php

namespace Appwrite\Video;

use Utopia\Database\Document;

/**
 * What a project's video DRM provider stands for: a row of `videosDrmProviders`.
 *
 * A row keeps its secrets apart from its settings. `credentials`, encrypted at
 * rest, holds what is never read back. `options` holds what is safe to show: a
 * licence service's address, a key's ID, the FairPlay certificate every device
 * is handed, a licence duration.
 *
 * Nothing here speaks to a licence service. The API that answers a device does,
 * and it reads the same rows (`crates/appwrite/videos/src/drm.rs`), so the
 * systems a row licenses have to be the same on both sides.
 *
 * An edition that licenses through services of its own extends this with its
 * type and replaces the `videoDrmProvider` resource.
 */
class Provider
{
    /**
     * Axinom DRM, in the project's own tenant.
     */
    public const string AXINOM = 'axinom';

    /**
     * W3C Clear Key: the browser takes the key in the open. Development mode
     * only, where it plays a protected video without any DRM account.
     */
    public const string CLEARKEY = 'clearkey';

    public const string WIDEVINE = 'widevine';

    public const string PLAYREADY = 'playready';

    public const string FAIRPLAY = 'fairplay';

    /**
     * What may sit between the characters of pasted base64.
     */
    private const array WHITESPACE = [' ', "\t", "\n", "\r", "\f", "\v"];

    public function __construct(private readonly bool $development)
    {
    }

    /**
     * Whether a type can be connected on this instance.
     *
     * Clear Key hands keys out to anyone allowed to ask, so it is offered in
     * development mode only. An allowlist, so a stage instance refuses it too.
     */
    public function allowed(string $type): bool
    {
        return match ($type) {
            self::AXINOM => true,
            self::CLEARKEY => $this->development,
            default => false,
        };
    }

    /**
     * The DRM systems a provider licenses once it is enabled.
     *
     * Axinom runs one licence service per system, so it licenses the systems it
     * was given a service for, and FairPlay only with the certificate a device
     * needs before it can ask.
     *
     * @return list<string>
     */
    public function systems(Document $provider): array
    {
        $options = self::values($provider, 'options');

        return match ($provider->getAttribute('provider')) {
            self::AXINOM => \array_keys(\array_filter([
                self::WIDEVINE => ($options['widevineEndpoint'] ?? '') !== '',
                self::PLAYREADY => ($options['playreadyEndpoint'] ?? '') !== '',
                self::FAIRPLAY => ($options['fairplayEndpoint'] ?? '') !== '' && ($options['fairplayCertificate'] ?? '') !== '',
            ])),
            self::CLEARKEY => [self::CLEARKEY],
            default => [],
        };
    }

    /**
     * What a provider still lacks before it can be enabled, as the caller
     * knows it: a param's name, or what any one of several params would give.
     *
     * @return list<string>
     */
    public function missing(Document $provider): array
    {
        if ($provider->getAttribute('provider') !== self::AXINOM) {
            return [];
        }

        $credentials = self::values($provider, 'credentials');
        $options = self::values($provider, 'options');
        $missing = [];

        if (($options['communicationKeyId'] ?? '') === '') {
            $missing[] = 'communicationKeyId';
        }

        if (($credentials['communicationKey'] ?? '') === '') {
            $missing[] = 'communicationKey';
        }

        $endpoints = \array_filter(['widevineEndpoint', 'playreadyEndpoint', 'fairplayEndpoint'], fn (string $endpoint) => ($options[$endpoint] ?? '') !== '');

        if ($endpoints === []) {
            $missing[] = 'a licence service endpoint';
        }

        if (($options['fairplayEndpoint'] ?? '') !== '' && ($options['fairplayCertificate'] ?? '') === '') {
            $missing[] = 'fairplayCertificate';
        }

        return $missing;
    }

    /**
     * Why a value the provider holds cannot be used, or null when every one can.
     *
     * A value that passes here is one the licensing side accepts: a row it could
     * not read would license nothing, and nobody would be told.
     */
    public function invalid(Document $provider): ?string
    {
        if ($provider->getAttribute('provider') !== self::AXINOM) {
            return null;
        }

        $id = self::values($provider, 'options')['communicationKeyId'] ?? '';

        if ($id !== '' && !self::guid($id)) {
            return 'Invalid `communicationKeyId` param: An Axinom communication key ID is a GUID.';
        }

        // What the key was is not repeated: it is the secret.
        $key = self::values($provider, 'credentials')['communicationKey'] ?? '';

        if ($key !== '' && \strlen(self::decode($key)) !== 32) {
            return 'Invalid `communicationKey` param: An Axinom communication key is 32 bytes in base64.';
        }

        $certificate = self::values($provider, 'options')['fairplayCertificate'] ?? '';

        if ($certificate !== '' && !self::certificate($certificate)) {
            return 'Invalid `fairplayCertificate` param: A FairPlay certificate is an X.509 certificate, DER in base64.';
        }

        return null;
    }

    /**
     * Why a provider cannot be enabled beside the ones already enabled, or null
     * when it can. One provider licenses each system, so a device's request
     * never has two answers.
     *
     * @param array<Document> $enabled
     */
    public function conflict(Document $provider, array $enabled): ?string
    {
        foreach ($enabled as $other) {
            if ($other->getId() === $provider->getId()) {
                continue;
            }

            $shared = \array_values(\array_intersect($this->systems($provider), $this->systems($other)));

            if ($shared !== []) {
                return 'Provider "' . $other->getId() . '" already licenses ' . \implode(', ', $shared) . '.';
            }
        }

        return null;
    }

    /**
     * @return array<string, mixed>
     */
    protected static function values(Document $provider, string $part): array
    {
        $values = $provider->getAttribute($part, []);

        return \is_array($values) ? $values : [];
    }

    /**
     * Whether a value is a GUID: hexadecimal digits in groups of 8, 4, 4, 4 and 12.
     */
    private static function guid(string $value): bool
    {
        $groups = \explode('-', $value);

        return \array_map(\strlen(...), $groups) === [8, 4, 4, 4, 12] && \ctype_xdigit(\implode('', $groups));
    }

    /**
     * The bytes of canonical base64, or none when it is anything else.
     */
    private static function decode(string $value): string
    {
        $bytes = \base64_decode($value, true);

        return $bytes !== false && \base64_encode($bytes) === $value ? $bytes : '';
    }

    /**
     * Whether a value is one certificate and nothing more. Devices are handed
     * these bytes as they are, so a private key pasted in its place, or left
     * behind the certificate, must never get this far.
     */
    private static function certificate(string $value): bool
    {
        $der = self::decode(\str_replace(self::WHITESPACE, '', $value));

        if ($der === '') {
            return false;
        }

        $parsed = @\openssl_x509_read("-----BEGIN CERTIFICATE-----\n" . \chunk_split(\base64_encode($der), 64, "\n") . "-----END CERTIFICATE-----\n");

        if ($parsed === false || !\openssl_x509_export($parsed, $pem)) {
            return false;
        }

        // What was parsed, written again, is all that was given.
        $body = \str_replace(['-----BEGIN CERTIFICATE-----', '-----END CERTIFICATE-----', ...self::WHITESPACE], '', $pem);

        return \base64_decode($body, true) === $der;
    }
}
