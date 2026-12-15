<?php

declare(strict_types=1);

namespace Utopia\Domains\Registrar;

use DateTime;

/**
 * A contact that has not confirmed its email address yet. ICANN requires the
 * registrant to verify within a deadline, usually 15 days; past it the
 * registrar suspends every domain listed here.
 */
final readonly class Verification
{
    /**
     * @param list<string> $domains Domains suspended if the contact misses the deadline
     */
    public function __construct(
        public string $id,
        public string $email,
        public array $domains,
        public ?DateTime $verifyBy = null,
        public ?DateTime $createdAt = null,
    ) {
    }
}
