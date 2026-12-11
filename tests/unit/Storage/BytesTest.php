<?php

declare(strict_types=1);

namespace Tests\Unit\Storage;

use Appwrite\Storage\Bytes;
use PHPUnit\Framework\TestCase;

final class BytesTest extends TestCase
{
    public function testValueJustBelowTheNextUnitRollsOver(): void
    {
        $this->assertSame('1.00MB', Bytes::human(999_999));
        $this->assertSame('1MB', Bytes::human(999_999, 0));
        $this->assertSame('1.00GB', Bytes::human(999_999_999));
    }

    public function testOrdinaryValuesAreUnchanged(): void
    {
        $this->assertSame('0.00B', Bytes::human(0));
        $this->assertSame('999.00B', Bytes::human(999));
        $this->assertSame('1.00kB', Bytes::human(1_000));
        $this->assertSame('548.73kB', Bytes::human(548_730));
    }
}
