<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

/**
 * Reads the boxes of an MP4 file, which is how a test sees whether media is
 * encrypted without taking the packager's own manifest for it.
 */
final class Boxes
{
    /** Boxes that hold nothing but other boxes. */
    private const array CONTAINERS = ['moov', 'trak', 'mdia', 'minf', 'stbl', 'sinf', 'schi', 'moof', 'traf', 'mvex', 'edts', 'dinf'];

    /** Sample entries, and the bytes of their own fields before their child boxes. */
    private const array ENTRIES = ['encv' => 78, 'avc1' => 78, 'hvc1' => 78, 'hev1' => 78, 'vp09' => 78, 'enca' => 28, 'mp4a' => 28];

    /**
     * Every box in the file, depth first, with the body of each.
     *
     * @return list<array{type: string, body: string}>
     */
    public static function read(string $path): array
    {
        $data = (string) \file_get_contents($path);
        $boxes = [];

        self::walk($data, 0, \strlen($data), $boxes);

        return $boxes;
    }

    /**
     * @return list<string>
     */
    public static function types(string $path): array
    {
        return \array_map(static fn (array $box): string => $box['type'], self::read($path));
    }

    /**
     * The scheme a protected track names, from its scheme type box.
     */
    public static function scheme(string $path): ?string
    {
        foreach (self::read($path) as $box) {
            if ($box['type'] === 'schm') {
                return \substr($box['body'], 4, 4);
            }
        }

        return null;
    }

    /**
     * The key ID a protected track names by default, from its track encryption box.
     */
    public static function kid(string $path): ?string
    {
        foreach (self::read($path) as $box) {
            if ($box['type'] === 'tenc') {
                return \bin2hex(\substr($box['body'], 8, 16));
            }
        }

        return null;
    }

    /**
     * @param  list<array{type: string, body: string}>  $boxes
     */
    private static function walk(string $data, int $start, int $end, array &$boxes): void
    {
        $at = $start;

        while ($at + 8 <= $end) {
            $size = self::number('N', \substr($data, $at, 4));
            $type = \substr($data, $at + 4, 4);
            $header = 8;

            if ($size === 1) {
                $size = self::number('J', \substr($data, $at + 8, 8));
                $header = 16;
            } elseif ($size === 0) {
                $size = $end - $at;
            }

            if ($size < $header || $at + $size > $end) {
                return;
            }

            $boxes[] = ['type' => $type, 'body' => \substr($data, $at + $header, $size - $header)];

            if (\in_array($type, self::CONTAINERS, true)) {
                self::walk($data, $at + $header, $at + $size, $boxes);
            } elseif ($type === 'stsd') {
                // A full box, then an entry count, then the sample entries.
                self::walk($data, $at + $header + 8, $at + $size, $boxes);
            } elseif (isset(self::ENTRIES[$type])) {
                self::walk($data, $at + $header + self::ENTRIES[$type], $at + $size, $boxes);
            }

            $at += $size;
        }
    }

    /**
     * A big-endian unsigned number: 'N' for 32 bits, 'J' for 64.
     */
    private static function number(string $format, string $bytes): int
    {
        $unpacked = \unpack($format, $bytes);
        $value = \is_array($unpacked) ? ($unpacked[1] ?? 0) : 0;

        return \is_int($value) ? $value : 0;
    }
}
