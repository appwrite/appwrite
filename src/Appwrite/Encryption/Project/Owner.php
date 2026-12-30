<?php

namespace Appwrite\Encryption\Project;

use Utopia\Database\Adapter\Pool;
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
     * Whether `$database` is the platform database: no shared tables, the platform's namespace, and the
     * same pool. Decided without a pooled connection, so a caller's open transaction never waits on it.
     */
    public static function isPlatform(Database $dbForPlatform, Database $database): bool
    {
        if ($database->hasSharedTables() || $database->getNamespace() !== $dbForPlatform->getNamespace()) {
            return false;
        }

        if ($database === $dbForPlatform) {
            return true;
        }

        $adapter = $database->getAdapter();
        $platform = $dbForPlatform->getAdapter();
        if ($adapter instanceof Pool && $platform instanceof Pool) {
            return $adapter->getPool()->name === $platform->getPool()->name;
        }

        // An adapter of its own has its connection already, so its host costs no borrow
        return $database->getHostname() === $dbForPlatform->getHostname();
    }

    /**
     * Whether a row of `$collection` is a project's own `projects` row, of any project or only of `$project`,
     * an internal id.
     */
    public static function isProjectRow(string $collection, Document $document, ?string $project = null): bool
    {
        return $collection === 'projects' && ($project === null || $document->getSequence() === $project);
    }

    /**
     * Whether a row being written is a project's own `projects` row before it has a key: it has no internal id
     * until it is created, and is at version 0 until `migrate` gives it one. The document of a bulk update is no
     * row: it stands for every row it matches, which may have keys, and has no `$id`, where a new row has one.
     */
    public static function isUnkeyedProjectRow(string $collection, Document $document): bool
    {
        if (!self::isProjectRow($collection, $document) || $document->getId() === '') {
            return false;
        }

        return ($document->getSequence() ?? '') === '' || (int) $document->getAttribute('encryptionKeyVersion', 0) < 1;
    }

    /**
     * Internal id of the project that owns the encrypted values of a document read or written through `$database`.
     *
     * Shared tables belong to the tenant, a platform row to the console or to the
     * project the row names, and own tables to the project of their `_<internal id>`
     * namespace. `$collection` is the one the row is stored in, as the library gives it to
     * a filter: the document of a bulk update or of an aggregate's group names none, or
     * the join's alias. A handle is the platform's when it has no shared tables and
     * the platform's namespace and pool. When the owner cannot be told this
     * throws, so a value is never encrypted for the wrong project or for none.
     *
     * @throws \RuntimeException when the owning project is unknown
     */
    public static function getProject(Database $dbForPlatform, Database $database, string $collection, Document $document): string
    {
        if ($database->hasSharedTables()) {
            $tenant = $database->isTenantPerDocument() ? $document->getTenant() : $database->getTenant();
            $project = (string) ($tenant ?? '');
        } elseif (self::isPlatform($dbForPlatform, $database)) {
            // The caller's handle reads what the row names, on the connection its transaction may hold
            $project = self::getPlatformProject($database, $collection, $document);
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
     * The project a row of a platform collection with encrypted attributes belongs to.
     * A new encrypted platform collection needs its rule here (cloud#9185 moves these next to the schema).
     */
    private static function getPlatformProject(Database $dbForPlatform, string $collection, Document $document): string
    {
        return match ($collection) {
            // The console's own users, and what signs them in
            'users', 'tokens', 'authenticators', 'challenges', 'sessions', 'devices', 'identities', 'memberships', 'providers' => self::CONSOLE_PROJECT,
            // Cloud's console collections, which CE's schema does not have
            'ssoProviders', 'appKeys', 'paymentMethods', 'billingInvoices_v2' => self::CONSOLE_PROJECT,
            // Cloud's too. An organization's monitor has no project
            'monitors' => (string) ($document->getAttribute('projectInternalId') ?: self::CONSOLE_PROJECT),
            'projects' => $document->getSequence() ?? '',
            'webhooks', 'installations' => (string) $document->getAttribute('projectInternalId', ''),
            'schedules' => match ($document->getAttribute('resourceType')) {
                SCHEDULE_RESOURCE_TYPE_FUNCTION, SCHEDULE_RESOURCE_TYPE_EXECUTION, SCHEDULE_RESOURCE_TYPE_MESSAGE => (string) $document->getAttribute('projectInternalId', '')
                    // Older schedules name their project only by its ID
                    ?: self::getProjectSequence($dbForPlatform, (string) $document->getAttribute('projectId', '')),
                // An organization's monitor may have no project; its schedules are the console's
                SCHEDULE_RESOURCE_TYPE_MONITOR, SCHEDULE_RESOURCE_TYPE_ESCALATION => (string) ($document->getAttribute('projectInternalId') ?: self::CONSOLE_PROJECT),
                // Cloud's backup schedules name their project only by its ID
                'backup' => self::getProjectSequence($dbForPlatform, (string) $document->getAttribute('projectId', '')),
                default => '',
            },
            // A project's key belongs to it; organization and account keys to the console
            'keys' => match ($document->getAttribute('resourceType')) {
                RESOURCE_TYPE_PROJECTS => (string) $document->getAttribute('resourceInternalId', ''),
                RESOURCE_TYPE_TEAMS, RESOURCE_TYPE_USERS => self::CONSOLE_PROJECT,
                default => '',
            },
            // Only a project's transfers are stored here
            'transfers' => $document->getAttribute('resourceType') === RESOURCE_TYPE_PROJECTS
                ? (string) $document->getAttribute('resourceInternalId', '')
                : '',
            default => '',
        };
    }

    /**
     * Internal id of the project with this ID, read through the document cache; '' when there is none.
     */
    private static function getProjectSequence(Database $dbForPlatform, string $projectId): string
    {
        if ($projectId === '') {
            return '';
        }

        $project = $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->getDocument('projects', $projectId));

        return (string) ($project->getSequence() ?? '');
    }
}
