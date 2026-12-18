<?php

namespace Appwrite\Database\Migration;

use Utopia\Database\Document;
use Utopia\Query\Schema\ColumnType;

/**
 * Whether a relationship still has its other side on the source. Creating a
 * relationship always creates both sides, so one whose other side was deleted, or
 * replaced by a plain attribute, cannot be created on the destination: it would gain
 * a side the source lacks, and removing that side removes both.
 *
 * Older versions let several relationships into one collection share the key of
 * their other side there, so that collection can hold more than one attribute under
 * the key, and any of them can be this relationship's other side.
 */
final class Pair
{
    public static function intact(string $collection, Document $relationship, Document $related): bool
    {
        $twoWayKey = (string) ($relationship->getAttribute('options', [])['twoWayKey'] ?? '');

        foreach ($related->getAttribute('attributes', []) as $attribute) {
            if ($attribute->getId() !== $twoWayKey || $attribute->getAttribute('type') !== ColumnType::Relationship->value) {
                continue;
            }

            $twin = $attribute->getAttribute('options', []);

            if (($twin['relatedCollection'] ?? null) === $collection && ($twin['twoWayKey'] ?? null) === $relationship->getId()) {
                return true;
            }
        }

        return false;
    }
}
