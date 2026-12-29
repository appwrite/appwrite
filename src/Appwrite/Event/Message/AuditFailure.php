<?php

namespace Appwrite\Event\Message;

/**
 * The audit of a request that failed: its Audit message, with details of the failure queued
 * under `data`. Only the keys in DETAILS, with scalar values, are queued, so a caller cannot
 * queue a password, a secret or a whole document by mistake.
 */
final class AuditFailure extends Base
{
    /**
     * - `error`: the error type the request failed with (`user_invalid_credentials`)
     * - `code`: its HTTP status code
     * - `method`: how the caller tried to sign in (`email-password`), when the route says
     * - `identifier`: a keyed hash of the email, phone or user ID the caller submitted, never the value
     * - `identifierType`: which of those it hashed (`email`, `phone` or `userId`)
     * - `limited`, `limit`, `window`: on the event that starts dropping an IP's failures, how many are kept per window
     */
    public const array DETAILS = [
        'error',
        'code',
        'method',
        'identifier',
        'identifierType',
        'limited',
        'limit',
        'window',
    ];

    /**
     * @var array<string, string|int|bool>
     */
    public readonly array $details;

    /**
     * @param array<string, mixed> $details Filtered to DETAILS
     */
    public function __construct(
        public readonly Audit $audit,
        array $details = [],
    ) {
        $this->details = self::filter($details);
    }

    #[\Override]
    public function toArray(): array
    {
        $message = $this->audit->toArray();
        $data = \is_array($message['data'] ?? null) ? $message['data'] : [];
        $message['data'] = \array_merge($data, $this->details);

        return $message;
    }

    #[\Override]
    public static function fromArray(array $data): static
    {
        return new self(
            audit: Audit::fromArray($data),
            details: \is_array($data['data'] ?? null) ? $data['data'] : [],
        );
    }

    /**
     * @param array<string, mixed> $details
     * @return array<string, string|int|bool>
     */
    private static function filter(array $details): array
    {
        $filtered = [];
        foreach (self::DETAILS as $key) {
            $value = $details[$key] ?? null;
            if ((\is_string($value) && $value !== '') || \is_int($value) || \is_bool($value)) {
                $filtered[$key] = $value;
            }
        }

        return $filtered;
    }
}
