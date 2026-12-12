<?php

declare(strict_types=1);

namespace Tests\Unit\Webhooks;

use Appwrite\Webhooks\Signatures;
use PHPUnit\Framework\TestCase;

final class SignaturesTest extends TestCase
{
    public function testHeadersCoverDeliveryIdTimestampAndBody(): void
    {
        $headers = Signatures::headers(
            secret: '9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08',
            deliveryId: '5d41402abc4b2a76b9719d911017c592',
            timestamp: '1764770000',
            body: '{"$id":"doc-1","name":"Ada"}',
        );

        // Computed with `openssl dgst -hmac`, independently of PHP
        $this->assertSame([
            'X-Appwrite-Webhook-Signature-256' => 'sha256=a5d8d1f9e0f4ea583eaed2d6f7e37f5574d7f2ad977818379bba03f70c26b771',
            'X-Appwrite-Webhook-Signature-384' => 'sha384=449cc193f7318eb6907af00dc37a5c93d91f28803e51e3678ff95c75acfc89f63e72fe3370d81d0276697d9958877ff9',
            'X-Appwrite-Webhook-Signature-512' => 'sha512=951064965daf4385e31247409aeb53108857a4d3702f1303e58945fb86640412319122d5402e848c644f699e888fe0df5a313bd3ee84ad763fa5faf3cb8d416d',
            'X-Appwrite-Webhook-Signature-SHA3-512' => 'sha3-512=a6bc7ee6a4981b75cf90f73070f18efa753d3cbeafbb1c3e5504dd3817f3d942fe92b9b550680f57dee1df91abdb05ef44db60fdcbcb3624104a82863a72f6f7',
        ], $headers);
    }

    public function testSignature256MatchesTheFormatReleasedIn28(): void
    {
        $headers = Signatures::headers('secret', 'delivery-1', '1764770000', '{}');

        $this->assertSame(
            'sha256=' . \hash_hmac('sha256', 'delivery-1.1764770000.{}', 'secret'),
            $headers['X-Appwrite-Webhook-Signature-256'],
        );
    }

    public function testHeadersChangeWithEverySignedPart(): void
    {
        $sign = fn (string $deliveryId, string $timestamp, string $body): array => Signatures::headers('secret', $deliveryId, $timestamp, $body);

        $original = $sign('delivery-1', '1764770000', '{}');
        $changes = [
            $sign('delivery-2', '1764770000', '{}'),
            $sign('delivery-1', '1764770001', '{}'),
            $sign('delivery-1', '1764770000', '{"a":1}'),
        ];

        foreach ($changes as $changed) {
            foreach ($original as $header => $signature) {
                $this->assertNotSame($signature, $changed[$header], $header);
            }
        }
    }
}
