<?php

declare(strict_types=1);

namespace Utopia\Auth\Passkeys;

/**
 * A verified passkey: persist the record, and index the identifier to find it at sign-in.
 */
readonly class Credential
{
    /**
     * @param string $identifier lookup key derived from the credential ID
     * @param array<mixed> $record opaque verification material to store and pass back at sign-in
     * @param ?Algorithm $algorithm the passkey signs with, to find passkeys that need replacing; set by every ceremony
     */
    public function __construct(
        public string $identifier,
        public array $record,
        public ?Algorithm $algorithm = null,
    ) {
    }
}
