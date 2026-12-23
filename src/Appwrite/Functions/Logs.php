<?php

namespace Appwrite\Functions;

final class Logs
{
    /**
     * Logs are text, but a function can write any bytes. Invalid ones are replaced, then the
     * last characters within the limit are kept behind a warning. Anything but text is left out.
     */
    public static function truncate(string $kind, mixed $text, int $limit): string
    {
        if (!\is_string($text)) {
            return '';
        }

        $substitute = \mb_substitute_character();
        \mb_substitute_character(0xFFFD);
        $text = \mb_scrub($text, 'UTF-8');
        \mb_substitute_character($substitute);

        if (\strlen($text) <= $limit) {
            return $text;
        }

        $warning = "[WARNING] {$kind} truncated. The output exceeded {$limit} characters.\n";
        $length = \strlen($text);
        $start = $length - ($limit - \strlen($warning));
        while ($start < $length && (\ord($text[$start]) & 0xC0) === 0x80) {
            $start++;
        }

        return $warning . \substr($text, $start);
    }
}
