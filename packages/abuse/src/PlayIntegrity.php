<?php

namespace Utopia\Abuse;

use Psr\Http\Client\ClientExceptionInterface;
use Psr\Http\Client\ClientInterface;
use Utopia\Client\Adapter\Curl\Client as CurlClient;
use Utopia\Client\Client;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory;

/**
 * Checks a Play Integrity token by having Google decode it with the app's
 * Google Cloud service account.
 *
 * @see https://developer.android.com/google/play/integrity/verdicts
 */
final readonly class PlayIntegrity
{
    public const string TOKEN_URL = 'https://oauth2.googleapis.com/token';

    public const string DECODE_URL = 'https://playintegrity.googleapis.com/v1/%s:decodeIntegrityToken';

    public const string SCOPE = 'https://www.googleapis.com/auth/playintegrity';

    /** Token age in seconds accepted by default. */
    public const int DEFAULT_MAX_AGE = 300;

    private string $email;

    private \OpenSSLAsymmetricKey $key;

    /**
     * @param  string  $credentials  Service account key as Google Cloud exports it (JSON)
     *
     * @throws \InvalidArgumentException
     */
    public function __construct(
        string $credentials,
        private ClientInterface $client = new Client(new CurlClient()),
    ) {
        $account = \json_decode($credentials, true);
        $email = \is_array($account) ? ($account['client_email'] ?? null) : null;
        $key = \is_array($account) ? ($account['private_key'] ?? null) : null;

        if (!\is_string($email) || !\is_string($key)) {
            throw new \InvalidArgumentException('Credentials must be a service account key with "client_email" and "private_key"');
        }

        $key = \openssl_pkey_get_private($key);
        if ($key === false) {
            throw new \InvalidArgumentException('Credentials "private_key" is not a valid private key');
        }

        $this->email = $email;
        $this->key = $key;
    }

    /**
     * Returns true when Google recognizes the app and the device, the token was
     * requested by this package within the last `$maxAge` seconds and, when
     * certificates are given, the app is signed with one of them.
     *
     * @param  array<string>  $certificates  SHA-256 certificate digests in hex, colons optional, as Play Console shows them
     *
     * @throws ClientExceptionInterface
     */
    public function verify(string $token, string $package, array $certificates = [], int $maxAge = self::DEFAULT_MAX_AGE): bool
    {
        $factory = new Factory();

        $grant = \json_decode((string) $this->client->sendRequest($factory->form(Method::POST, self::TOKEN_URL, [
            'grant_type' => 'urn:ietf:params:oauth:grant-type:jwt-bearer',
            'assertion' => $this->assertion(),
        ]))->getBody(), true);

        $accessToken = \is_array($grant) ? ($grant['access_token'] ?? null) : null;
        if (!\is_string($accessToken)) {
            return false;
        }

        $decoded = \json_decode((string) $this->client->sendRequest($factory->json(
            Method::POST,
            \sprintf(self::DECODE_URL, \rawurlencode($package)),
            ['integrityToken' => $token],
            ['Authorization' => 'Bearer ' . $accessToken],
        ))->getBody(), true);

        $payload = \is_array($decoded) ? ($decoded['tokenPayloadExternal'] ?? null) : null;
        $request = \is_array($payload) ? ($payload['requestDetails'] ?? null) : null;
        $app = \is_array($payload) ? ($payload['appIntegrity'] ?? null) : null;
        $device = \is_array($payload) ? ($payload['deviceIntegrity'] ?? null) : null;

        if (!\is_array($request) || !\is_array($app) || !\is_array($device)) {
            return false;
        }

        if (($request['requestPackageName'] ?? null) !== $package || ($app['packageName'] ?? null) !== $package) {
            return false;
        }

        // An int64 in JSON, so Google sends it as a string
        $timestamp = $request['timestampMillis'] ?? null;
        if (!\is_string($timestamp) || !\ctype_digit($timestamp)) {
            return false;
        }

        $age = \time() * 1000 - (int) $timestamp;
        if ($age < 0 || $age > $maxAge * 1000) {
            return false;
        }

        if (($app['appRecognitionVerdict'] ?? null) !== 'PLAY_RECOGNIZED') {
            return false;
        }

        $verdicts = $device['deviceRecognitionVerdict'] ?? null;
        if (!\is_array($verdicts) || !\in_array('MEETS_DEVICE_INTEGRITY', $verdicts, true)) {
            return false;
        }

        if ($certificates === []) {
            return true;
        }

        $digests = [];
        foreach ((array) ($app['certificateSha256Digest'] ?? []) as $digest) {
            if (\is_string($digest)) {
                $digests[] = \rtrim($digest, '=');
            }
        }

        foreach ($certificates as $certificate) {
            $hex = \str_replace(':', '', $certificate);
            if (!\ctype_xdigit($hex) || \strlen($hex) % 2 !== 0) {
                continue;
            }

            $binary = (string) \hex2bin($hex);
            if (\in_array(\rtrim(\strtr(\base64_encode($binary), '+/', '-_'), '='), $digests, true)) {
                return true;
            }
        }

        return false;
    }

    /**
     * The RS256-signed JWT Google exchanges for an access token.
     */
    private function assertion(): string
    {
        $now = \time();

        $encode = fn (string $value): string => \rtrim(\strtr(\base64_encode($value), '+/', '-_'), '=');

        $input = $encode((string) \json_encode(['alg' => 'RS256', 'typ' => 'JWT']))
            . '.' . $encode((string) \json_encode([
                'iss' => $this->email,
                'scope' => self::SCOPE,
                'aud' => self::TOKEN_URL,
                'iat' => $now,
                'exp' => $now + 3600,
            ]));

        $signature = '';
        if (!\openssl_sign($input, $signature, $this->key, OPENSSL_ALGO_SHA256) || !\is_string($signature)) {
            throw new \RuntimeException('Unable to sign the service account assertion');
        }

        return $input . '.' . $encode($signature);
    }
}
