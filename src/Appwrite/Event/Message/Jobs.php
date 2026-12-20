<?php

namespace Appwrite\Event\Message;

use Utopia\Database\Document;

/**
 * A single jobs-service callback (CloudEvents envelope) handed off to the jobs
 * worker. `project` provides the DI context so the worker can resolve
 * `dbForProject`; `event` is the CloudEvent `type`; `data` is the event `data`
 * payload; `id` is the CloudEvent id used for de-duplication; `time` is when
 * the jobs-service emitted it, so a callback delivered late is not timed by
 * its arrival.
 */
final class Jobs extends Base
{
    public function __construct(
        public readonly Document $project,
        public readonly string $id,
        public readonly string $event,
        public readonly array $data = [],
        public readonly string $time = '',
    ) {
    }

    #[\Override]
    public function toArray(): array
    {
        return [
            'project' => ProjectContext::fromDocument($this->project)->toArray(),
            'id' => $this->id,
            'event' => $this->event,
            'data' => $this->data,
            'time' => $this->time,
        ];
    }

    #[\Override]
    public static function fromArray(array $data): static
    {
        return new self(
            project: new Document($data['project'] ?? []),
            id: $data['id'] ?? '',
            event: $data['event'] ?? '',
            data: $data['data'] ?? [],
            time: $data['time'] ?? '',
        );
    }
}
