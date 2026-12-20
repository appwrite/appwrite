<?php

namespace Appwrite\Distribution\Artifact;

use Appwrite\Distribution\Platform;

enum Type: string
{
    case Ipa = 'ipa';
    case Aab = 'aab';

    /**
     * @return list<string>
     */
    public static function values(): array
    {
        return \array_map(static fn (self $type): string => $type->value, self::cases());
    }

    public function platform(): Platform
    {
        return match ($this) {
            self::Ipa => Platform::Ios,
            self::Aab => Platform::Android,
        };
    }
}
