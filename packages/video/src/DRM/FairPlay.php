<?php

declare(strict_types=1);

namespace Utopia\Video\DRM;

use SensitiveParameter;
use Utopia\Video\DRM;
use Utopia\Video\Exception\Input;
use Utopia\Video\Exception\Runtime;
use Utopia\Video\Exception\Unsupported;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

/**
 * Apple FairPlay Streaming, licensed by the account holder's own key server.
 *
 * Apple runs no licence service. It issues an account an application
 * certificate and the credentials that open the requests Apple devices encrypt
 * to it, and the account holder runs the key server that uses them (Apple's
 * key security module, KSM). Those credentials never reach this class: it
 * serves the certificate, which is public, and hands the key server what one
 * licence needs:
 *
 *     POST {endpoint}
 *     Content-Type: application/json
 *     X-Signature: hex HMAC-SHA256 of the body, keyed with the shared secret
 *
 *     {"spc": "<the device's request, base64>", "keyId": "<hex>", "key": "<hex>",
 *      "iv": "<hex>", "duration": <seconds, 0 for no limit>}
 *
 * The key server checks the signature, builds the licence (CKC) for that key
 * and IV, and answers 200 with it as it is.
 */
final class FairPlay extends DRM
{
    /** The header that carries a request's signature. */
    public const string SIGNATURE = 'X-Signature';

    /** Characters a shared secret has at least. */
    private const int SECRET = 32;

    /**
     * @param  string  $certificate  The application certificate, DER. Public: every
     *                               device fetches it.
     * @param  string  $endpoint  The key server's URL.
     * @param  string  $secret  The secret shared with the key server, which signs
     *                          every request; at least 32 characters.
     *
     * @throws Input
     */
    public function __construct(
        private readonly string $certificate,
        private readonly string $endpoint,
        #[SensitiveParameter] private readonly string $secret,
    ) {
        if ($certificate === '') {
            throw new Input('A FairPlay certificate is required');
        }

        if (! self::isCertificate($certificate)) {
            throw new Input('A FairPlay certificate is an X.509 certificate in DER, such as the fairplay.cer Apple issues. Never the private key: every device that plays a protected video fetches the certificate');
        }

        $scheme = \strtolower((string) \parse_url($endpoint, PHP_URL_SCHEME));

        if ($scheme !== 'https' && $scheme !== 'http') {
            throw new Input('A FairPlay key server is an http(s) URL');
        }

        if (\strlen($secret) < self::SECRET) {
            throw new Input('A FairPlay key server secret has at least '.self::SECRET.' characters');
        }
    }

    /**
     * Whether `$der` is an X.509 certificate. The certificate is served to
     * every device that asks for it, so a private key or provisioning data
     * given in its place by mistake would be published: anything else is
     * refused before it is used.
     *
     * @throws Unsupported Without the openssl extension, which reads it.
     */
    private static function isCertificate(string $der): bool
    {
        if (! \function_exists('openssl_x509_read')) {
            throw new Unsupported('Checking a FairPlay certificate needs the openssl extension');
        }

        $pem = "-----BEGIN CERTIFICATE-----\n"
            .\chunk_split(\base64_encode($der), 64, "\n")
            ."-----END CERTIFICATE-----\n";

        // openssl warns about what it cannot read; the answer is all that matters.
        $certificate = @\openssl_x509_read($pem);

        while (\openssl_error_string() !== false) {
            // Leave no error behind for the next openssl call to report.
        }

        return $certificate !== false;
    }

    public function getName(): string
    {
        return Protection::FAIRPLAY;
    }

    public function systems(): array
    {
        return [Protection::FAIRPLAY];
    }

    public function certificate(): string
    {
        return $this->certificate;
    }

    public function license(string $system, string $challenge, Protection $protection, ?Policy $policy = null): string
    {
        $this->serves($system);

        if ($protection->scheme !== Protection::CBCS) {
            throw new Unsupported('FairPlay plays cbcs only');
        }

        $key = $protection->key;

        $body = (string) \json_encode([
            'spc' => \base64_encode($challenge),
            'keyId' => $key->id,
            'key' => $key->value(),
            // Protection refuses a cbcs key without an IV. An 8-byte IV is the
            // first half of the 16 bytes a licence carries; the rest are zeros.
            'iv' => \str_pad((string) $key->iv, 32, '0'),
            'duration' => $policy->duration ?? 0,
        ], JSON_UNESCAPED_SLASHES);

        $license = $this->transport()->post($this->endpoint, $body, [
            'Content-Type' => 'application/json',
            self::SIGNATURE => $this->sign($body),
        ]);

        if ($license === '') {
            throw new Runtime('The FairPlay key server answered without a licence');
        }

        return $license;
    }

    /**
     * The signature a key server checks a request by: the HMAC-SHA256 of the
     * body, keyed with the shared secret, as hex.
     */
    public function sign(string $body): string
    {
        return \hash_hmac('sha256', $body, $this->secret);
    }
}
