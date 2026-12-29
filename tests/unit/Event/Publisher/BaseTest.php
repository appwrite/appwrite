<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Publisher;

use Appwrite\Event\Event;
use Appwrite\Event\Message\Mail as MailMessage;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Queue\Queue;
use Utopia\Span\Span;
use Utopia\Span\Storage\Memory;

final class BaseTest extends TestCase
{
    private const string REQUEST_ID = '0b6f3c2e-8a1d-4f6b-9c3e-2d7a5b8e1f40';

    private MockPublisher $publisher;

    protected function setUp(): void
    {
        Span::setStorage(new Memory());
        $this->publisher = new MockPublisher();
    }

    protected function tearDown(): void
    {
        Span::setStorage(null);
    }

    public function testQueuedPayloadCarriesTheTraceOfTheCurrentSpan(): void
    {
        $span = Span::init('http.request');
        $span->set('request.id', self::REQUEST_ID);

        $this->enqueue();

        $payload = $this->publisher->getEvents('v1-mails')[0];
        $this->assertSame($span->getTraceparent(), $payload['traceparent']);
        $this->assertSame(self::REQUEST_ID, $payload['requestId']);
        $this->assertSame('owner@example.test', $payload['recipient']);
    }

    public function testQueuedPayloadIsUnchangedWithoutASpan(): void
    {
        $this->enqueue();

        $payload = $this->publisher->getEvents('v1-mails')[0];
        $this->assertArrayNotHasKey('traceparent', $payload);
        $this->assertArrayNotHasKey('requestId', $payload);
        $this->assertSame($this->message()->toArray(), $payload);
    }

    public function testEventPayloadCarriesTheTraceOfTheCurrentSpan(): void
    {
        $span = Span::init('http.request');
        $span->set('request.id', self::REQUEST_ID);

        (new Event($this->publisher))->setQueue('v1-events')->trigger();

        $payload = $this->publisher->getEvents('v1-events')[0];
        $this->assertSame($span->getTraceparent(), $payload['traceparent']);
        $this->assertSame(self::REQUEST_ID, $payload['requestId']);
    }

    private function enqueue(): void
    {
        (new MailPublisher($this->publisher, new Queue('v1-mails')))->enqueue($this->message());
    }

    private function message(): MailMessage
    {
        return new MailMessage(
            recipient: 'owner@example.test',
            subject: 'Subject',
            platform: ['name' => 'test-platform'],
        );
    }
}
