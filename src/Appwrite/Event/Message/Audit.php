<?php

namespace Appwrite\Event\Message;

use Appwrite\Event\Context\Audit as AuditContext;
use Utopia\Database\Document;

final class Audit extends Base
{
    /**
     * @param array $payload Not queued: no audits consumer reads it. Kept so producers that still pass it keep working.
     * @param array<string, string|int|float|bool> $data Allow-listed details of the event (see AuditContext::DATA_KEYS), queued only when there are any
     */
    public function __construct(
        public readonly string $event,
        public readonly array $payload = [],
        public readonly Document $project = new Document(),
        public readonly Document $user = new Document(),
        public readonly Document $impersonatorUser = new Document(),
        public readonly string $resource = '',
        public readonly string $mode = '',
        public readonly string $ip = '',
        public readonly string $userAgent = '',
        public readonly string $hostname = '',
        public readonly string $sdk = '',
        public readonly string $sdkVersion = '',
        public readonly string $reason = '',
        public readonly array $data = [],
    ) {
    }

    #[\Override]
    public function toArray(): array
    {
        $message = [
            'project' => ProjectContext::fromDocument($this->project)->toArray(),
            'user' => UserContext::fromDocument($this->user)->toArray(),
            'impersonatorUser' => UserContext::fromDocument($this->impersonatorUser)->toArray(),
            'resource' => $this->resource,
            'mode' => $this->mode,
            'ip' => $this->ip,
            'userAgent' => $this->userAgent,
            'event' => $this->event,
            'hostname' => $this->hostname,
            'sdk' => $this->sdk,
            'sdkVersion' => $this->sdkVersion,
            'reason' => $this->reason,
        ];

        // Most events have no details: leave the key out to keep their messages small.
        $data = AuditContext::filterData($this->data);
        if ($data !== []) {
            $message['data'] = $data;
        }

        return $message;
    }

    #[\Override]
    public static function fromArray(array $data): static
    {
        return new self(
            event: $data['event'] ?? '',
            project: new Document($data['project'] ?? []),
            // Messages queued by older producers carry the whole user document; keep only what consumers read.
            user: new Document(UserContext::fromArray($data['user'] ?? [])->toArray()),
            impersonatorUser: new Document(UserContext::fromArray($data['impersonatorUser'] ?? [])->toArray()),
            resource: $data['resource'] ?? '',
            mode: $data['mode'] ?? '',
            ip: $data['ip'] ?? '',
            userAgent: $data['userAgent'] ?? '',
            hostname: $data['hostname'] ?? '',
            sdk: $data['sdk'] ?? '',
            sdkVersion: $data['sdkVersion'] ?? '',
            reason: $data['reason'] ?? '',
            data: AuditContext::filterData(\is_array($data['data'] ?? null) ? $data['data'] : []),
        );
    }

    public static function fromContext(AuditContext $context): static
    {
        return new self(
            event: $context->event,
            payload: $context->payload,
            project: $context->project ?? new Document(),
            user: $context->user ?? new Document(),
            impersonatorUser: $context->impersonatorUser ?? new Document(),
            resource: $context->resource,
            mode: $context->mode,
            ip: $context->ip,
            userAgent: $context->userAgent,
            hostname: $context->hostname,
            sdk: $context->sdk,
            sdkVersion: $context->sdkVersion,
            reason: $context->reason,
            // The key behind the request is the request's, so it goes with every event's details.
            data: [...$context->data, ...$context->keyData()],
        );
    }

    /**
     * The messages for the other events the context added with addEvent(), each with the
     * context's actor and request.
     *
     * @return list<static>
     */
    public static function fromContextEvents(AuditContext $context): array
    {
        $messages = [];
        foreach ($context->events as $event) {
            $messages[] = new self(
                event: $event['event'],
                project: $context->project ?? new Document(),
                user: $context->user ?? new Document(),
                impersonatorUser: $context->impersonatorUser ?? new Document(),
                resource: $event['resource'],
                mode: $context->mode,
                ip: $context->ip,
                userAgent: $context->userAgent,
                hostname: $context->hostname,
                sdk: $context->sdk,
                sdkVersion: $context->sdkVersion,
                reason: $context->reason,
                data: [...$event['data'], ...$context->keyData()],
            );
        }

        return $messages;
    }
}
