<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Event\Message\TraceContext;
use PHPUnit\Framework\TestCase;
use Utopia\Span\Span;
use Utopia\Span\Storage\Memory;

final class TraceContextTest extends TestCase
{
    private const string TRACE_ID = '0af7651916cd43dd8448eb211c80319c';

    private const string PARENT_ID = 'b7ad6b7169203331';

    private const string TRACEPARENT = '00-' . self::TRACE_ID . '-' . self::PARENT_ID . '-01';

    private const string REQUEST_ID = '0b6f3c2e-8a1d-4f6b-9c3e-2d7a5b8e1f40';

    protected function setUp(): void
    {
        Span::setStorage(new Memory());
    }

    protected function tearDown(): void
    {
        Span::setStorage(null);
    }

    public function testCarriesTheTraceOfTheSpanThatQueuesTheJob(): void
    {
        $span = Span::init('http.request');
        $span->set('request.id', self::REQUEST_ID);

        $trace = TraceContext::fromSpan(Span::current());

        $this->assertSame($span->getTraceparent(), $trace->traceparent);
        $this->assertSame(['traceparent' => $span->getTraceparent(), 'requestId' => self::REQUEST_ID], $trace->toArray());
    }

    public function testAddsNothingWithoutASpan(): void
    {
        $this->assertSame([], TraceContext::fromSpan(null)->toArray());
    }

    public function testLeavesOutARequestIdThatIsNotValid(): void
    {
        $span = Span::init('http.request');
        $span->set('request.id', "bad\nid value");

        $this->assertArrayNotHasKey('requestId', TraceContext::fromSpan($span)->toArray());
    }

    public function testWorkerSpanContinuesTheQueuedTrace(): void
    {
        $span = TraceContext::fromArray([
            'project' => ['$id' => 'p1'],
            'traceparent' => self::TRACEPARENT,
            'requestId' => self::REQUEST_ID,
        ])->init('worker.v1-mails');

        $this->assertSame($span, Span::current());
        $this->assertSame(self::TRACE_ID, $span->get('span.trace_id'));
        $this->assertSame(self::PARENT_ID, $span->get('span.parent_id'));
        $this->assertNotSame(self::PARENT_ID, $span->get('span.id'));
        $this->assertSame(self::REQUEST_ID, $span->get('request.id'));
    }

    public function testMessageQueuedWithoutATraceStartsItsOwn(): void
    {
        $span = TraceContext::fromArray(['project' => ['$id' => 'p1']])->init('worker.v1-mails');

        $this->assertNull($span->get('span.parent_id'));
        $this->assertNull($span->get('request.id'));
        $this->assertSame(32, \strlen((string) $span->get('span.trace_id')));
    }

    public function testMalformedValuesAreIgnored(): void
    {
        $span = TraceContext::fromArray([
            'traceparent' => 'not-a-traceparent',
            'requestId' => ['not', 'a', 'string'],
        ])->init('worker.v1-mails');

        $this->assertNull($span->get('span.parent_id'));
        $this->assertNull($span->get('request.id'));
    }
}
