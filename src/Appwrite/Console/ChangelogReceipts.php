<?php

namespace Appwrite\Console;

use Utopia\Database\Database;
use Utopia\Database\Document;

final class ChangelogReceipts
{
    public const string KEY = 'console.changelog.seen';

    private const int PREFS_BYTES = 65535;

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
            $prefs = self::withReceipts($prefs, [...$seen, ...$added]);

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
            $prefs = self::withReceipts($prefs, self::seen($user));
            return $db->updateDocument('users', $userId, new Document(['prefs' => $prefs]));
        });
    }

    /**
     * Give settings priority, retaining the newest receipts that fit in the JSON column.
     * @param array<string, mixed> $prefs
     * @param list<string> $seen
     * @return array<string, mixed>
     */
    private static function withReceipts(array $prefs, array $seen): array
    {
        unset($prefs[self::KEY]);
        $bytes = strlen(json_encode(array_replace($prefs, [self::KEY => []]), JSON_THROW_ON_ERROR));
        $count = 0;
        for ($i = count($seen) - 1; $i >= 0; $i--) {
            $bytes += strlen(json_encode($seen[$i], JSON_THROW_ON_ERROR)) + ($count > 0 ? 1 : 0);
            if ($bytes > self::PREFS_BYTES) {
                break;
            }
            $count++;
        }
        if ($count > 0) {
            $prefs[self::KEY] = array_slice($seen, -$count);
        }
        return $prefs;
    }
}
