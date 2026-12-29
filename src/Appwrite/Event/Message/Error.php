<?php

namespace Appwrite\Event\Message;

use Utopia\Database\Document;

/**
 * An error event for `worker-errors`, as the Rust API publishes it (`appwrite_errors::event::Message`).
 */
final class Error extends Base
{
    /**
     * @param array<string, mixed> $event With the snake_case field names of `appwrite_errors::event::Event`.
     * @param array{ipHash?: string, userAgent?: string, country?: string} $client
     */
    public function __construct(
        public readonly Document $project,
        public readonly array $event,
        public readonly string $receivedAt,
        public readonly array $client = [],
    ) {
    }

    #[\Override]
    public function toArray(): array
    {
        return [
            'project' => [
                '$id' => $this->project->getId(),
                '$sequence' => (string) $this->project->getSequence(),
            ],
            'event' => $this->event,
            'receivedAt' => $this->receivedAt,
            'client' => [
                'ipHash' => $this->client['ipHash'] ?? '',
                'userAgent' => $this->client['userAgent'] ?? '',
                'country' => $this->client['country'] ?? '',
            ],
        ];
    }

    #[\Override]
    public static function fromArray(array $data): static
    {
        return new self(
            project: new Document($data['project'] ?? []),
            event: $data['event'] ?? [],
            receivedAt: $data['receivedAt'] ?? '',
            client: $data['client'] ?? [],
        );
    }
}
