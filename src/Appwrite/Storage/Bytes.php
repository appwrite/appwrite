<?php

namespace Appwrite\Storage;

class Bytes
{
    private const UNITS = ['B', 'kB', 'MB', 'GB', 'TB', 'PB', 'EB', 'ZB', 'YB'];

    public static function human(int|float $bytes, int $decimals = 2): string
    {
        $value = $bytes;
        $factor = 0;

        // Step on the rounded value so a size that formats as 1000 of one unit
        // is shown in the next one instead, as 999999 bytes is 1.00MB, not 1000.00kB.
        while ($factor < \count(self::UNITS) - 1 && \round(\abs($value), $decimals) >= 1000) {
            $value /= 1000;
            $factor++;
        }

        return \sprintf("%.{$decimals}f%s", $value, self::UNITS[$factor]);
    }
}
