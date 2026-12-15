<?php

namespace Appwrite\Integrity;

/**
 * How a project treats client requests without a valid integrity token.
 */
enum Mode: string
{
    /** Not checked. */
    case Disabled = 'disabled';

    /** Counted, but let through, to see what enforcing would block. */
    case Monitor = 'monitor';

    /** Rejected. */
    case Enforced = 'enforced';
}
