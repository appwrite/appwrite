<?php

namespace Appwrite\Functions;

use Utopia\Database\Document;

final class Logs
{
    /**
     * The execution as its log entry is queued, with every text valid UTF-8.
     *
     * @return array<string, mixed>
     */
    public static function entry(Document $execution): array
    {
        $entry = $execution->getArrayCopy();
        \array_walk_recursive($entry, static function (mixed &$value): void {
            if (\is_string($value)) {
                $value = self::scrub($value);
            }
        });

        return $entry;
    }

    /**
     * Logs are text, but a function can write any bytes. Invalid ones are replaced, then the
     * last characters within the limit are kept behind a warning. Anything but text is left out.
     */
    public static function truncate(string $kind, mixed $text, int $limit): string
    {
        if (!\is_string($text)) {
            return '';
        }

        $text = self::scrub($text);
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

    /**
     * Each invalid part becomes U+FFFD, as in the Rust port.
     */
    private static function scrub(string $text): string
    {
        $substitute = \mb_substitute_character();
        \mb_substitute_character(0xFFFD);
        $text = \mb_scrub($text, 'UTF-8');
        \mb_substitute_character($substitute);

        return $text;
    }
}
