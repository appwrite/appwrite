<?php

namespace Appwrite\Encryption\Project;

use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * The project that owns an encrypted value, read only from where its row lives,
 * never from the request.
 */
final class Owner
{
    /** The console project's internal id, `$sequence` in app/config/console.php */
    public const string CONSOLE_PROJECT = 'console';

    /**
     * A project's dedicated database: its own tables (no shared tables) in namespace ''
     * (cloud#9223). Its values stay on the legacy server key, so callers check this
     * before {@see self::getProject()}, which throws for it.
     */
    public static function isDedicated(Database $database): bool
    {
        return !$database->hasSharedTables() && $database->getNamespace() === '';
    }

    /**
     * Internal id of the project that owns the encrypted values of a document read or written through `$database`.
     *
     * Shared tables belong to the tenant, a platform row to the console or to the
     * project the row names, and own tables to the project of their `_<internal id>`
     * namespace. A handle is the platform's when it has no shared tables and the
     * platform's namespace and pool hostname. When the owner cannot be told this
     * throws, so a value is never encrypted for the wrong project or for none.
     *
     * @throws \RuntimeException when the collection or the owning project is unknown
     */
    public static function getProject(Database $dbForPlatform, Database $database, string $collection, Document $document): string
    {
        if ($collection === '') {
            throw new \RuntimeException('An encrypted value needs a collection to find its project.');
        }

        if ($database->hasSharedTables()) {
            $tenant = $database->isTenantPerDocument() ? $document->getTenant() : $database->getTenant();
            $project = (string) ($tenant ?? '');
        } elseif (
            $database->getNamespace() === $dbForPlatform->getNamespace()
            && $database->getHostname() === $dbForPlatform->getHostname()
        ) {
            $project = self::getPlatformProject($collection, $document);
        } elseif (\str_starts_with($database->getNamespace(), '_')) {
            // A project with tables of its own is in namespace `_<project internal id>`
            $project = \substr($database->getNamespace(), 1);
        } else {
            $project = '';
        }

        if ($project === '') {
            throw new \RuntimeException("No owning project for encrypted values of collection '{$collection}'.");
        }

        return $project;
    }

    /**
     * The project a row of a platform collection with encrypted attributes belongs to, from
     * the `owner` its collection declares next to its schema in the merged collections config,
     * so an image that extends this one declares the owners of its own collections.
     */
    private static function getPlatformProject(string $collection, Document $document): string
    {
        $owner = Config::getParam('collections', [])['console'][$collection]['owner'] ?? [];

        return self::getDeclaredProject($owner, $document);
    }

    /**
     * One `owner` declaration: `project`, a fixed internal id; `attribute`, the row's attribute
     * holding it; or `by` an attribute whose value picks one of `cases`. When that names no
     * project, its `default` declaration is used if it has one.
     *
     * @param array<string, mixed> $owner
     */
    private static function getDeclaredProject(array $owner, Document $document): string
    {
        if (isset($owner['project'])) {
            $project = (string) $owner['project'];
        } elseif (isset($owner['attribute'])) {
            $project = (string) ($document->getAttribute($owner['attribute']) ?? '');
        } elseif (isset($owner['by'])) {
            $project = self::getDeclaredProject($owner['cases'][(string) $document->getAttribute($owner['by'], '')] ?? [], $document);
        } else {
            $project = '';
        }

        if ($project === '' && isset($owner['default'])) {
            return self::getDeclaredProject($owner['default'], $document);
        }

        return $project;
    }
}
