<?php

namespace Appwrite\Encryption;

use Utopia\Database\Database;
use Utopia\Database\Document;

/**
 * Where an encrypted value is stored: the project that owns it, and the
 * collection and attribute that hold it.
 *
 * The owner is read only from where the row lives, never from the request:
 * a project database belongs to the project its tenant or namespace names,
 * and a row of the platform database belongs to the console or to the
 * project the row names. When the owner cannot be told, finding the slot
 * fails, so a value is never encrypted for the wrong project or for none.
 */
class Slot
{
    /**
     * The console project's internal id, `$sequence` in app/config/console.php.
     */
    public const string CONSOLE = 'console';

    final public function __construct(
        public readonly string $projectInternalId,
        public readonly string $collection,
        public readonly string $attribute,
    ) {
    }

    /**
     * The slot of one attribute of a document read or written through `$database`.
     *
     * @param string $platformNamespace the namespace of the platform database, which holds the console's own rows and the platform rows of every project
     *
     * @throws \RuntimeException when the collection, the attribute or the owning project is unknown
     */
    public static function of(Database $database, string $platformNamespace, string $collection, string $attribute, Document $document): static
    {
        if ($platformNamespace === '' || $collection === '' || $attribute === '') {
            throw new \RuntimeException('An encrypted value needs a platform namespace, a collection and an attribute to find its project.');
        }

        $project = static::project($database, $platformNamespace, $collection, $document);

        if ($project === '') {
            throw new \RuntimeException("No owning project for encrypted attribute '{$attribute}' of collection '{$collection}'.");
        }

        return new static($project, $collection, $attribute);
    }

    protected static function project(Database $database, string $platformNamespace, string $collection, Document $document): string
    {
        if ($database->hasSharedTables()) {
            $tenant = $database->isTenantPerDocument() ? $document->getTenant() : $database->getTenant();

            return (string) ($tenant ?? '');
        }

        $namespace = $database->getNamespace();

        if ($namespace === $platformNamespace) {
            return static::platformProject($collection, $document);
        }

        // A project with tables of its own is in namespace `_<project internal id>`
        if (\str_starts_with($namespace, '_')) {
            return \substr($namespace, 1);
        }

        return '';
    }

    /**
     * The project a row of a platform collection with encrypted attributes belongs to.
     */
    protected static function platformProject(string $collection, Document $document): string
    {
        return match ($collection) {
            // The console's own users, and what signs them in
            'users', 'tokens', 'authenticators', 'challenges', 'sessions', 'devices', 'identities', 'memberships', 'providers' => self::CONSOLE,
            'projects' => $document->getSequence() ?? '',
            'schedules', 'webhooks', 'installations' => (string) $document->getAttribute('projectInternalId', ''),
            // Keys and transfers name the resource they act on; a project's are the only ones stored here
            'keys', 'transfers' => $document->getAttribute('resourceType') === RESOURCE_TYPE_PROJECTS
                ? (string) $document->getAttribute('resourceInternalId', '')
                : '',
            default => '',
        };
    }
}
