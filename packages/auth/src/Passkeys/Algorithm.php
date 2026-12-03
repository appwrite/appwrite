<?php

declare(strict_types=1);

namespace Utopia\Auth\Passkeys;

use Cose\Algorithm\Signature\ECDSA\ES256;
use Cose\Algorithm\Signature\RSA\RS256;
use Cose\Algorithm\Signature\Signature;

/**
 * Passkey signature algorithms, by COSE identifier. Adding one is a case and its verifier here.
 */
enum Algorithm: int
{
    case ES256 = -7;
    case RS256 = -257;

    // Post-quantum (RFC 9964), once cose-lib and authenticators support them
    // case MLDSA44 = -48;
    // case MLDSA65 = -49;
    // case MLDSA87 = -50;

    public function getSignature(): Signature
    {
        return match ($this) {
            self::ES256 => ES256::create(),
            self::RS256 => RS256::create(),
        };
    }
}
