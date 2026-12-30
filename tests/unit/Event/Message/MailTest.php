<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Encryption\Envelope;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Queue\Queue;

final class MailTest extends TestCase
{
    private string|false $key;

    protected function setUp(): void
    {
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=mail-test-key');
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? '_APP_OPENSSL_KEY_V1' : '_APP_OPENSSL_KEY_V1=' . $this->key);
    }

    public function testCredentialsAreQueuedEncrypted(): void
    {
        $publisher = new MockPublisher();
        $fields = [
            'smtp' => ['host' => 'smtp.example.test', 'password' => 'p/ass'],
            'variables' => ['otp' => '123456', 'user' => 'Žofia'],
            'headers' => ['List-Unsubscribe' => '<https://example.test/u>'],
        ];

        (new MailPublisher($publisher, new Queue('v1-mails')))->enqueue(new MailMessage(
            recipient: 'owner@example.test',
            smtp: $fields['smtp'],
            variables: $fields['variables'],
            platform: ['name' => 'test-platform'],
            headers: $fields['headers'],
        ));

        // The mails worker reads this raw payload, not a rehydrated message.
        $payload = $publisher->getEvents('v1-mails')[0];
        $this->assertSame([[], [], []], [$payload['smtp'], $payload['variables'], $payload['headers']]);
        $this->assertSame($fields, \json_decode((string) Envelope::open($payload['sealed']), true));
        $this->assertSame('owner@example.test', $payload['recipient']);
    }

    public function testAMailWithoutCredentialsIsQueuedAsItIs(): void
    {
        $publisher = new MockPublisher();

        (new MailPublisher($publisher, new Queue('v1-mails')))->enqueue(new MailMessage(
            recipient: 'owner@example.test',
            platform: ['name' => 'test-platform'],
        ));

        $this->assertArrayNotHasKey('sealed', $publisher->getEvents('v1-mails')[0]);
    }

    public function testPayloadsQueuedBeforeHeadersExistedStillDecode(): void
    {
        $restored = MailMessage::fromArray(['recipient' => 'owner@example.test']);

        $this->assertSame([], $restored->headers);
    }
}
