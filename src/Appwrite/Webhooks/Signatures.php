<?php

namespace Appwrite\Webhooks;

/**
 * The signatures every webhook Appwrite sends carries, one header per algorithm: project
 * webhooks and notification webhooks sign the same way, so a receiver verifies both alike.
 *
 * Each is "{algorithm}=" followed by the hex HMAC of "{deliveryId}.{timestamp}.{body}": the
 * delivery id lets a receiver drop repeats, and the timestamp lets it reject requests replayed
 * later. X-Appwrite-Webhook-Signature-256 shipped first (2.8); the others use the same format.
 */
final class Signatures
{
    public const DELIVERY_ID_HEADER = 'X-Appwrite-Webhook-Delivery-Id';
    public const TIMESTAMP_HEADER = 'X-Appwrite-Webhook-Timestamp';
    public const SIGNATURE_HEADER_PREFIX = 'X-Appwrite-Webhook-Signature-';

    /**
     * Header suffix => hash_hmac algorithm, which also prefixes the value. Every delivery
     * carries all of them; a receiver verifies the ones it requires.
     */
    public const ALGORITHMS = [
        '256' => 'sha256',
        '384' => 'sha384',
        '512' => 'sha512',
        'SHA3-512' => 'sha3-512',
    ];

    /**
     * @return array<string, string> header name => "{algorithm}={hex}"
     */
    public static function headers(string $secret, string $deliveryId, string $timestamp, string $body): array
    {
        $signed = $deliveryId . '.' . $timestamp . '.' . $body;

        $headers = [];
        foreach (self::ALGORITHMS as $suffix => $algorithm) {
            $headers[self::SIGNATURE_HEADER_PREFIX . $suffix] = $algorithm . '=' . \hash_hmac($algorithm, $signed, $secret);
        }

        return $headers;
    }
}
