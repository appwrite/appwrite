<?php

namespace Appwrite\Event\Message;

use Appwrite\Network\Validator\RequestId;
use Utopia\Span\Span;

/**
 * The trace a queued job continues: the W3C `traceparent` of the span that queued it and the ID of
 * the request it came from.
 *
 * Both travel as optional `traceparent` and `requestId` keys next to the message's own payload,
 * so a message queued without them, such as one queued before they existed, starts a trace of
 * its own.
 */
final readonly class TraceContext
{
    public function __construct(
        public string $traceparent = '',
        public string $requestId = '',
    ) {
    }

    /**
     * The trace of `$span`, the one a job queued while it runs continues. Empty without a span.
     */
    public static function fromSpan(?Span $span): self
    {
        if (!$span instanceof Span) {
            return new self();
        }

        return new self(
            traceparent: $span->getTraceparent(),
            requestId: self::requestId($span->get('request.id')),
        );
    }

    public static function fromArray(array $payload): self
    {
        $traceparent = $payload['traceparent'] ?? '';

        return new self(
            traceparent: \is_string($traceparent) ? $traceparent : '',
            requestId: self::requestId($payload['requestId'] ?? ''),
        );
    }

    /**
     * Start a span of `$action` that continues this trace, and make it current.
     *
     * A malformed `traceparent` is ignored by {@see Span::init()}, which then starts a new trace.
     */
    public function init(string $action): Span
    {
        $span = Span::init($action, $this->traceparent !== '' ? $this->traceparent : null);

        if ($this->requestId !== '') {
            $span->set('request.id', $this->requestId);
        }

        return $span;
    }

    /**
     * The keys to add to a queued payload: only those that are set.
     *
     * @return array{traceparent?: string, requestId?: string}
     */
    public function toArray(): array
    {
        $trace = [];

        if ($this->traceparent !== '') {
            $trace['traceparent'] = $this->traceparent;
        }

        if ($this->requestId !== '') {
            $trace['requestId'] = $this->requestId;
        }

        return $trace;
    }

    private static function requestId(mixed $value): string
    {
        return \is_string($value) && (new RequestId())->isValid($value) ? $value : '';
    }
}
