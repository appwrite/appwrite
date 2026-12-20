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
 * Google's Widevine licence service, reached the way a licence proxy reaches
 * it: the device's request goes up wrapped in a message signed with the
 * account's key, together with the content key, and a licence comes back.
 *
 * The endpoint is configurable, so the same class serves the production
 * service, Google's public test service and a mock.
 *
 * Google's public test account is `widevine_test` on
 * https://license.uat.widevine.com, with a signing key and IV Google publishes
 * for it. That service licenses a key the caller supplies in
 * `content_key_specs`: checked on 2026-12-08 by playing a cbcs CMAF and a cenc
 * DASH package, encrypted with a random key, in Chrome.
 */
final class Widevine extends DRM
{
    public const string ENDPOINT = 'https://license.widevine.com';

    /**
     * @param  string  $signer  The account name, which is also the provider the
     *                          licences are issued for.
     * @param  string  $secret  The AES-256 signing key, 64 hex characters.
     * @param  string  $iv  The signing IV, 32 hex characters.
     * @param  string  $endpoint  Where the service is, without a path.
     *
     * @throws Input
     */
    public function __construct(
        private readonly string $signer,
        #[SensitiveParameter] private readonly string $secret,
        #[SensitiveParameter] private readonly string $iv,
        private readonly string $endpoint = self::ENDPOINT,
    ) {
        if ($signer === '' || ! \ctype_print($signer) || \str_contains($signer, '/')) {
            throw new Input('A Widevine signer is a plain account name');
        }

        if (\strlen($secret) !== 64 || ! \ctype_xdigit($secret)) {
            throw new Input('A Widevine signing key is 64 hex characters');
        }

        if (\strlen($iv) !== 32 || ! \ctype_xdigit($iv)) {
            throw new Input('A Widevine signing IV is 32 hex characters');
        }
    }

    public function getName(): string
    {
        return Protection::WIDEVINE;
    }

    public function systems(): array
    {
        return [Protection::WIDEVINE];
    }

    public function license(string $system, string $challenge, Protection $protection, ?Policy $policy = null): string
    {
        $this->serves($system);

        $kid = \base64_encode(self::bytes($protection->key->id));

        $request = [
            'payload' => \base64_encode($challenge),
            'provider' => $this->signer,
            'content_id' => $kid,
            'content_key_specs' => [[
                'track_type' => 'SD',
                'key_id' => $kid,
                'key' => \base64_encode(self::bytes($protection->key->value())),
            ]],
        ];

        if ($policy instanceof \Utopia\Video\Policy) {
            $overrides = ['can_play' => true, 'can_persist' => $policy->persistent];

            if ($policy->duration > 0) {
                $overrides['license_duration_seconds'] = $policy->duration;
                $overrides['rental_duration_seconds'] = $policy->duration;
                $overrides['playback_duration_seconds'] = $policy->duration;
            }

            $request['policy_overrides'] = $overrides;
        }

        $message = (string) \json_encode($request, JSON_UNESCAPED_SLASHES);

        $answer = $this->transport()->post(
            \rtrim($this->endpoint, '/').'/cenc/getlicense/'.\rawurlencode($this->signer),
            (string) \json_encode([
                'request' => \base64_encode($message),
                'signature' => $this->sign($message),
                'signer' => $this->signer,
            ], JSON_UNESCAPED_SLASHES),
            ['Content-Type' => 'application/json'],
        );

        $decoded = \json_decode($answer, true);

        if (! \is_array($decoded)) {
            throw new Runtime('Widevine answered with something other than JSON');
        }

        $status = \is_string($decoded['status'] ?? null) ? $decoded['status'] : 'no status';

        if ($status !== 'OK' || ! \is_string($decoded['license'] ?? null)) {
            throw new Runtime('Widevine refused the licence: '.$status, [], $status);
        }

        $license = \base64_decode($decoded['license'], true);

        if ($license === false || $license === '') {
            throw new Runtime('Widevine answered with a licence that is not base64');
        }

        return $license;
    }

    /**
     * The account's signature over a message: the SHA-1 of the message,
     * encrypted with AES-256-CBC under the signing key and IV.
     */
    public function sign(string $message): string
    {
        if (! \function_exists('openssl_encrypt')) {
            throw new Unsupported('Signing Widevine requests needs the openssl extension');
        }

        $signature = \openssl_encrypt(
            \sha1($message, true),
            'aes-256-cbc',
            self::bytes($this->secret),
            OPENSSL_RAW_DATA,
            self::bytes($this->iv),
        );

        if ($signature === false) {
            throw new Runtime('Unable to sign the Widevine request');
        }

        return \base64_encode($signature);
    }
}
