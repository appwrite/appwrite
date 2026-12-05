<?php

namespace Appwrite\Webhooks;

/**
 * The signatures every webhook Appwrite sends carries, one header per algorithm: project
 * webhooks and notification webhooks sign the same way, so a receiver verifies both alike.
 *
 * Each is a base64 HMAC of "{deliveryId}.{timestamp}.{url}.{body}": the delivery id lets a
 * receiver drop repeats, and the timestamp lets it reject requests replayed later.
 */
final class Signatures
{
    public const DELIVERY_ID_HEADER = 'X-Appwrite-Webhook-Delivery-Id';
    public const TIMESTAMP_HEADER = 'X-Appwrite-Webhook-Timestamp';
    public const SIGNATURE_HEADER_PREFIX = 'X-Appwrite-Webhook-Signature-';

    /**
     * Header suffix => hash_hmac algorithm. Every delivery carries all of them; a receiver
     * verifies the ones it requires.
     */
    public const ALGORITHMS = [
        'SHA256' => 'sha256',
        'SHA384' => 'sha384',
        'SHA512' => 'sha512',
        'SHA3-512' => 'sha3-512',
    ];

    /**
     * @return array<string, string> header name => base64 signature
     */
    public static function headers(string $secret, string $deliveryId, int $timestamp, string $url, string $body): array
    {
        $signed = $deliveryId . '.' . $timestamp . '.' . $url . '.' . $body;

        $headers = [];
        foreach (self::ALGORITHMS as $suffix => $algorithm) {
            $headers[self::SIGNATURE_HEADER_PREFIX . $suffix] = \base64_encode(\hash_hmac($algorithm, $signed, $secret, true));
        }

        return $headers;
    }
}
