<?php

namespace Appwrite\Console;

use Utopia\Database\Database;
use Utopia\Database\Document;

final class ChangelogReads
{
    public const string KEY = 'console.changelog.seen';

    /** @return list<string> */
    public static function seen(Document $user): array
    {
        $prefs = (array) $user->getAttribute('prefs', []);
        $seen = $prefs[self::KEY] ?? [];
        return is_array($seen) ? array_values(array_filter($seen, 'is_string')) : [];
    }

    /** @param list<string> $slugs */
    public static function record(Database $db, string $userId, array $slugs): Document
    {
        return $db->withTransaction(function () use ($db, $userId, $slugs): Document {
            $user = $db->getDocument('users', $userId, forUpdate: true);
            $prefs = (array) $user->getAttribute('prefs', []);
            $seen = self::seen($user);
            $added = array_diff(array_unique($slugs), $seen);
            if ($added === []) {
                return $user;
            }
            $prefs[self::KEY] = [...$seen, ...$added];

            return $db->updateDocument('users', $userId, new Document(['prefs' => $prefs]));
        });
    }

    /**
     * A Console tab saving settings can hold a snapshot from before the phone read an update.
     * Preserve the server-owned receipt key when replacing the rest of the preferences.
     * @param array<string, mixed> $prefs
     */
    public static function replacePrefs(Database $db, string $userId, array $prefs): Document
    {
        return $db->withTransaction(function () use ($db, $userId, $prefs): Document {
            $user = $db->getDocument('users', $userId, forUpdate: true);
            $current = (array) $user->getAttribute('prefs', []);
            unset($prefs[self::KEY]);
            if (isset($current[self::KEY])) {
                $prefs[self::KEY] = $current[self::KEY];
            }
            return $db->updateDocument('users', $userId, new Document(['prefs' => $prefs]));
        });
    }
}
