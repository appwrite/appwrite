<?php

declare(strict_types=1);

namespace Tests\Unit\Webhooks;

use Appwrite\Webhooks\Signatures;
use PHPUnit\Framework\TestCase;

final class SignaturesTest extends TestCase
{
    public function testHeadersCoverDeliveryIdTimestampUrlAndBody(): void
    {
        $headers = Signatures::headers(
            secret: '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
            deliveryId: '5d41402abc4b2a76b9719d911017c592',
            timestamp: 1764770000,
            url: 'https://example.test/webhook',
            body: '{"$id":"doc-1","name":"Ada"}',
        );

        // Computed with `openssl dgst -hmac`, independently of PHP
        $this->assertSame([
            'X-Appwrite-Webhook-Signature-SHA256' => '7mKqHhW4Iu//FQEsTOw3HeyJ26C7jt37ps6OVd91FbU=',
            'X-Appwrite-Webhook-Signature-SHA384' => '1wswEtckGxRm7ekaJPowU/0HEbPZvStrI4RXgzuX9X71PrQNnSBM9TeVWaTXvAps',
            'X-Appwrite-Webhook-Signature-SHA512' => 'eFaqZuHwWTWfiAe6x/f9PQYlZ4qeOw+unAyfLW1RSZ0jod3z/b3vWc7uXRKwhmjGPSCikUmAdd8e+g7N3pO4sA==',
            'X-Appwrite-Webhook-Signature-SHA3-512' => 'LM8fvoGQFFvNnpGu46VDMWKEBCCQPuZTV2rC3/JMuPGqpvwkZAf7f2uHmuD4S/bKO2jUxotiDXmZfGp+pEEbbw==',
        ], $headers);
    }

    public function testHeadersChangeWithEverySignedPart(): void
    {
        $sign = fn (string $deliveryId, int $timestamp, string $url, string $body): array => Signatures::headers('secret', $deliveryId, $timestamp, $url, $body);

        $original = $sign('delivery-1', 1764770000, 'https://example.test/a', '{}');
        $changes = [
            $sign('delivery-2', 1764770000, 'https://example.test/a', '{}'),
            $sign('delivery-1', 1764770001, 'https://example.test/a', '{}'),
            $sign('delivery-1', 1764770000, 'https://example.test/b', '{}'),
            $sign('delivery-1', 1764770000, 'https://example.test/a', '{"a":1}'),
        ];

        foreach ($changes as $changed) {
            foreach ($original as $header => $signature) {
                $this->assertNotSame($signature, $changed[$header], $header);
            }
        }
    }
}
