<?php

declare(strict_types=1);

namespace Utopia\Domains\Registrar;

/**
 * A DS record: the digest of a zone's DNSSEC key, published by the registry (RFC 4034 section 5).
 */
final readonly class DelegationSigner
{
    /** Uppercase hex. */
    public string $digest;

    /**
     * @param int $algorithm IANA DNSSEC algorithm number of the key
     * @param int $digestType IANA DS digest type
     * @param string $digest Hex, in either case
     */
    public function __construct(
        public int $keyTag,
        public int $algorithm,
        public int $digestType,
        string $digest,
    ) {
        $this->digest = strtoupper($digest);
    }
}
