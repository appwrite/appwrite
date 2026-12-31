<?php

declare(strict_types=1);

namespace Tests\E2E\DryRun;

use Appwrite\Auth\SigningKey;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\System\System;

/**
 * Only the shadow service gets these deliveries.
 */
final class GitHubEventsReplayTest extends TestCase
{
    /** @return iterable<string, array{string, array<string, mixed>, bool, ?string, int}> */
    public static function deliveries(): iterable
    {
        $push = [
            'ref' => 'refs/heads/main',
            'repository' => ['id' => \random_int(1_000_000_000, 9_999_999_999), 'html_url' => 'https://github.com/appwrite-test/unlinked'],
            'installation' => ['id' => 1],
        ];

        yield 'unlinked repository' => ['push', $push, true, null, 1];
        yield 'removed installation' => ['installation', ['action' => 'deleted', 'installation' => ['id' => 1]], true, 'vcsWork', 1];
        yield 'wrong signature' => ['push', $push, false, 'vcsSignature', 0];
    }

    /** @param array<string, mixed> $payload */
    #[DataProvider('deliveries')]
    public function testDelivery(string $event, array $payload, bool $signed, ?string $handedOver, int $events): void
    {
        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        $secret = $signed ? System::getEnv('_APP_VCS_GITHUB_WEBHOOK_SECRET', '') : 'wrong-secret';
        $shadow = \curl_init('http://vcs-shadow/v1/vcs/github/events');
        $this->assertNotFalse($shadow);
        \curl_setopt_array($shadow, [
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_TIMEOUT => 15,
            CURLOPT_HTTPHEADER => [
                'Content-Type: application/vnd.appwrite.shadow+json',
                'X-GitHub-Event: ' . $event,
                'X-Hub-Signature-256: sha256=' . \hash_hmac('sha256', $body, $secret),
                'X-Appwrite-Shadow: 1',
                'X-Appwrite-Shadow-Effects: 1',
                'X-Appwrite-Shadow-Key: ' . \hash_hmac('sha256', 'rust-shadow', SigningKey::current()),
            ],
            CURLOPT_POSTFIELDS => \json_encode(['state' => new \stdClass(), 'contentType' => 'application/json', 'body' => $body], JSON_THROW_ON_ERROR),
        ]);
        $reply = \json_decode((string) \curl_exec($shadow), true, flags: JSON_THROW_ON_ERROR);

        $this->assertSame(200, \curl_getinfo($shadow, CURLINFO_HTTP_CODE));
        $this->assertSame('replay', $reply['mode']);
        $this->assertSame(200, $reply['status']);
        $this->assertSame($handedOver, $reply['body']['handed_over']);
        $this->assertCount($events, $reply['body']['events']);
        $this->assertSame([], $reply['effects']['database']);
        $this->assertSame(['onboarding', 'edition-shutdown'], $reply['effects']['skipped']);
    }
}
