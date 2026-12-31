<?php

namespace Appwrite\Event\Context;

use Utopia\Database\Document;

class Audit
{
    /**
     * The details an audit event may carry. Anything else given to setData() is dropped, so a
     * producer cannot queue a whole document, with its tokens and secrets, by accident.
     */
    public const array DATA_KEYS = [
        'method',
        'provider',
        'providerEmail',
        'linkedAt',
        // A failed sign-in, recovery or MFA attempt (Appwrite\Auth\Attempt): the error type and status it failed
        // with, a keyed hash of the email, phone or user ID sent (never the value) and which of those it hashed, and,
        // on the event that starts dropping an IP's failures, how many a window keeps.
        'error',
        'code',
        'identifier',
        'identifierType',
        'limited',
        'limit',
        'window',
        // The stored API key behind the request, by id and type (never its secret).
        'keyId',
        'keyType',
    ];

    /**
     * Longest string value kept in the details.
     */
    public const int DATA_MAX_LENGTH = 256;

    /**
     * Allow-listed details of the event, set with setData().
     *
     * @var array<string, string|int|float|bool>
     */
    public array $data = [];

    /**
     * More events the request audits next to its own, each with the request's actor.
     *
     * @var list<array{event: string, resource: string, data: array<string, string|int|float|bool>}>
     */
    public array $events = [];

    public function __construct(
        public ?Document $project = null,
        public ?Document $user = null,
        public ?Document $impersonatorUser = null,
        public string $mode = '',
        public string $userAgent = '',
        public string $ip = '',
        public string $hostname = '',
        public string $sdk = '',
        public string $sdkVersion = '',
        public string $reason = '',
        public string $event = '',
        public string $resource = '',
        public array $payload = [],
        public string $keyId = '',
        public string $keyType = '',
    ) {
    }

    public function isEmpty(): bool
    {
        return $this->project === null
            && $this->user === null
            && $this->impersonatorUser === null
            && $this->mode === ''
            && $this->userAgent === ''
            && $this->ip === ''
            && $this->hostname === ''
            && $this->sdk === ''
            && $this->sdkVersion === ''
            && $this->reason === ''
            && $this->event === ''
            && $this->resource === ''
            && $this->payload === []
            && $this->keyId === ''
            && $this->keyType === ''
            && $this->data === []
            && $this->events === [];
    }

    /**
     * Add details to the event. Only keys in DATA_KEYS with scalar values are kept, and strings
     * are cut to DATA_MAX_LENGTH.
     *
     * @param array<string, mixed> $data
     */
    public function setData(array $data): static
    {
        $this->data = \array_merge($this->data, self::filterData($data));

        return $this;
    }

    /**
     * Audit another event in the same request, with the same actor as the request's own event.
     *
     * @param array<string, mixed> $data Filtered as setData() filters it
     */
    public function addEvent(string $event, string $resource, array $data = []): static
    {
        $this->events[] = [
            'event' => $event,
            'resource' => $resource,
            'data' => self::filterData($data),
        ];

        return $this;
    }

    /**
     * The details an identity's audit events carry: its provider and the provider's email, and
     * when it was linked. Never its tokens.
     *
     * @return array<string, string>
     */
    public static function identityData(Document $identity, bool $linkedAt = false): array
    {
        $data = [
            'provider' => (string) $identity->getAttribute('provider', ''),
            'providerEmail' => (string) $identity->getAttribute('providerEmail', ''),
        ];

        if ($linkedAt) {
            $data['linkedAt'] = (string) $identity->getCreatedAt();
        }

        return $data;
    }

    /**
     * The stored API key behind the request, by id and type and never its secret, as details
     * every event of the request carries. Empty when no stored key was used.
     *
     * @return array<string, string>
     */
    public function keyData(): array
    {
        return self::filterData([
            'keyId' => $this->keyId,
            'keyType' => $this->keyId === '' ? '' : $this->keyType,
        ]);
    }

    /**
     * @param array<string, mixed> $data
     * @return array<string, string|int|float|bool>
     */
    public static function filterData(array $data): array
    {
        $filtered = [];
        foreach (self::DATA_KEYS as $key) {
            $value = $data[$key] ?? null;
            if (\is_string($value)) {
                if ($value === '') {
                    continue;
                }
                $filtered[$key] = \mb_substr($value, 0, self::DATA_MAX_LENGTH);
            } elseif (\is_int($value) || \is_float($value) || \is_bool($value)) {
                $filtered[$key] = $value;
            }
        }

        return $filtered;
    }
}
