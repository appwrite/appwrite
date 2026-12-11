<?php

namespace Appwrite\Console;

use Utopia\Database\Database;
use Utopia\Database\Document;

final class Receipts
{
    public const array TYPES = ['changelog'];
    private const string KEY = 'console.receipts';
    private const int PREFS_BYTES = 65535;

    /** @return array<string, list<string>> */
    private static function groups(Document $user): array
    {
        $prefs = (array) $user->getAttribute('prefs', []);
        $groups = [];
        foreach ((array) ($prefs[self::KEY] ?? []) as $type => $ids) {
            if (is_string($type) && is_array($ids)) {
                $groups[$type] = array_values(array_filter($ids, 'is_string'));
            }
        }
        return $groups;
    }

    /**
     * @param list<string> $ids
     * @return list<string>
     */
    public static function record(Database $db, string $userId, string $type, array $ids): array
    {
        return $db->withTransaction(function () use ($db, $userId, $type, $ids): array {
            $user = $db->getDocument('users', $userId, forUpdate: true);
            $groups = self::groups($user);
            $seen = $groups[$type] ?? [];
            $added = array_diff(array_unique($ids), $seen);
            if ($added === []) {
                return $seen;
            }

            // Give the type just updated first claim on the available receipt space.
            $groups = [$type => [...$seen, ...$added]] + $groups;
            $prefs = self::withReceipts((array) $user->getAttribute('prefs', []), $groups);
            $saved = $db->updateDocument('users', $userId, new Document(['prefs' => $prefs]));
            return self::groups($saved)[$type] ?? [];
        });
    }

    /** @param array<string, mixed> $prefs */
    public static function replacePrefs(Database $db, string $userId, array $prefs): Document
    {
        return $db->withTransaction(function () use ($db, $userId, $prefs): Document {
            $user = $db->getDocument('users', $userId, forUpdate: true);
            $prefs = self::withReceipts($prefs, self::groups($user));
            return $db->updateDocument('users', $userId, new Document(['prefs' => $prefs]));
        });
    }

    /**
     * Settings take priority. Within each type, retain the newest IDs that fit.
     * @param array<string, mixed> $prefs
     * @param array<string, list<string>> $groups
     * @return array<string, mixed>
     */
    private static function withReceipts(array $prefs, array $groups): array
    {
        unset($prefs[self::KEY]);
        $bytes = strlen(json_encode(array_replace($prefs, [self::KEY => []]), JSON_THROW_ON_ERROR));
        $kept = [];
        foreach ($groups as $type => $ids) {
            // The object already has its two braces. Count the key, colon, array brackets and separator.
            $groupBytes = strlen(json_encode($type, JSON_THROW_ON_ERROR)) + 3 + ($kept === [] ? 0 : 1);
            $count = 0;
            for ($i = count($ids) - 1; $i >= 0; $i--) {
                $idBytes = strlen(json_encode($ids[$i], JSON_THROW_ON_ERROR)) + ($count > 0 ? 1 : 0);
                if ($bytes + $groupBytes + $idBytes > self::PREFS_BYTES) {
                    break;
                }
                $groupBytes += $idBytes;
                $count++;
            }
            if ($count > 0) {
                $kept[$type] = array_slice($ids, -$count);
                $bytes += $groupBytes;
            }
        }
        if ($kept !== []) {
            $prefs[self::KEY] = $kept;
        }
        return $prefs;
    }
}
