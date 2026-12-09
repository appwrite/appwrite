<?php

declare(strict_types=1);

namespace Utopia\Auth\Passkeys;

use Cose\Algorithm\Signature\ECDSA\ES256;
use Cose\Algorithm\Signature\MLDSA\MLDSA;
use Cose\Algorithm\Signature\MLDSA\MLDSA44;
use Cose\Algorithm\Signature\MLDSA\MLDSA65;
use Cose\Algorithm\Signature\MLDSA\MLDSA87;
use Cose\Algorithm\Signature\RSA\RS256;
use Cose\Algorithm\Signature\Signature;

/**
 * Passkey signature algorithms in default registration preference order. Adding one is a case and its verifier here.
 */
enum Algorithm: int
{
    case MLDSA87 = -50;
    case MLDSA65 = -49;
    case MLDSA44 = -48;

    case ES256 = -7;
    case RS256 = -257;

    public function isSupported(): bool
    {
        return match ($this) {
            self::ES256, self::RS256 => true,
            default => \class_exists(MLDSA::class) && MLDSA::isSupported(),
        };
    }

    public function getSignature(): Signature
    {
        return match ($this) {
            self::ES256 => ES256::create(),
            self::RS256 => RS256::create(),
            self::MLDSA44 => MLDSA44::create(),
            self::MLDSA65 => MLDSA65::create(),
            self::MLDSA87 => MLDSA87::create(),
        };
    }
}
