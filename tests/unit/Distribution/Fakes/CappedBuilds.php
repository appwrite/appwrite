<?php

declare(strict_types=1);

namespace Tests\Unit\Distribution\Fakes;

/**
 * Builds whose timeout limit is lowered by a subclass, the way a hosted plan lowers it.
 */
final readonly class CappedBuilds extends ExposedBuilds
{
    public const int LIMIT = 600;

    #[\Override]
    public function limit(): int
    {
        return self::LIMIT;
    }
}
