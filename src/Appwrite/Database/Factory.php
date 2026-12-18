<?php

namespace Appwrite\Database;

use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Database\Hook\UniqueId;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter;
use Utopia\Database\Adapter\Feature\Schemaless;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Relationships;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Validator\Authorization;
use Utopia\DSN\DSN;
use Utopia\Pools\Group;
use Utopia\System\System;

class Factory implements Provisioner
{
    /** The console project's internal id, `$sequence` in app/config/console.php */
    public const string CONSOLE_PROJECT = 'console';

    public function __construct(
        protected Group $pools,
        protected Cache $cache,
        protected Authorization $authorization,
        protected string $database = APP_DATABASE,
        protected string $platformNamespace = '_console',
    ) {
    }

    public function platform(
        int $timeout = 0,
        int $maxQueryValues = 0,
        array $metadata = [],
    ): Database {
        $database = $this->newDatabase($this->adapter('console'));

        $database
            ->setAuthorization($this->authorization)
            ->setDropUnknownAttributes(true)
            ->setNamespace($this->platformNamespace);

        $this->configureDocumentTypes($database);
        $this->configureOptions($database, $timeout, $maxQueryValues, $metadata);
        $this->applyHooks($database);

        return $database;
    }

    public function project(
        Document $project,
        int $timeout = 0,
        int $maxQueryValues = 0,
        array $metadata = [],
    ): Database {
        $dsn = $this->dsn($project->getAttribute('database'));
        $database = $this->newDatabase(
            $this->adapter($dsn->getHost()),
            $this->destinationFor($dsn)
        );

        $database
            ->setAuthorization($this->authorization)
            ->setDropUnknownAttributes(true);

        $this->configureDocumentTypes($database);
        $this->configureOptions($database, $timeout, $maxQueryValues, $metadata);
        // Read by the encrypt filter, so the project's values are sealed without looking its row up again
        // Cloud's factory writes the same names (Appwrite\Cloud\Database\Factory)
        $database
            ->setMetadata('projectSequence', (string) $project->getSequence())
            ->setMetadata('encryptionKeyVersion', (int) $project->getAttribute('encryptionKeyVersion', 0));

        return $this->applyHooks($this->configureProject($database, $project, $dsn));
    }

    /**
     * The database a project's own collections are created in.
     *
     * Built through the same adapter as {@see self::project()}: the collection
     * metadata cache is keyed by the adapter's hostname, so a provisioning
     * database that resolved a different one would rotate an epoch no reader
     * holds and leave its own invalidations unseen.
     */
    public function provisioning(Document $project): Database
    {
        $dsn = $this->dsn($project->getAttribute('database'));

        return $this->applyHooks(
            $this->newDatabase($this->adapter($dsn->getHost()))
                ->setSharedTables(false)
                ->setTenant(null)
                ->setNamespace('_' . $project->getSequence())
        );
    }

    public function setup(string $hostname): Database
    {
        return $this->applyHooks(
            $this->newDatabase($this->adapter($hostname))
                ->setSharedTables(true)
                ->setTenant(null)
                ->setNamespace(System::getEnv('_APP_DATABASE_SHARED_NAMESPACE', ''))
        );
    }

    public function overlayLiveDedicatedDsn(
        Document $databaseDocument,
        Document $project,
        int $timeout = 0,
        int $maxQueryValues = 0,
        bool $cache = true,
    ): Document {
        return $databaseDocument;
    }

    /**
     * Databases and tables the caller owns. Unknown attributes stay a rejected write here:
     * the schema is theirs, so dropping one would silently discard data they sent.
     */
    public function tenant(
        Document $databaseDocument,
        Document $project,
        int $timeout = 0,
        int $maxQueryValues = 0,
        array $metadata = [],
        bool $preserveDates = false,
    ): Database {
        $databaseDsn = $this->dsn($databaseDocument->getAttribute('database') ?: $project->getAttribute('database', ''));
        $projectDsn = $this->dsn($project->getAttribute('database'));
        $databaseType = $databaseDocument->getAttribute('type', '');

        $database = $this->newDatabase($this->adapter($databaseDsn->getHost()));

        $database
            ->setAuthorization($this->authorization)
            ->setCheckGrants(true);

        if ($database->getAdapter()->hasFeature(Schemaless::class)) {
            $database->setSchemaless($databaseType === DATABASE_TYPE_DOCUMENTSDB);
        }

        if ($preserveDates) {
            $database->setPreserveDates(true);
        }

        $this->configureOptions($database, $timeout, $maxQueryValues, $metadata);
        // As in project(): the encrypt filter seals the project's values without looking its row up again
        $database
            ->setMetadata('projectSequence', (string) $project->getSequence())
            ->setMetadata('encryptionKeyVersion', (int) $project->getAttribute('encryptionKeyVersion', 0));

        $sharedTables = \array_filter(\explode(',', System::getEnv('_APP_DATABASE_SHARED_TABLES', '')));
        $globalCollections = $this->projectGlobalCollections();
        $databaseHost = $databaseDsn->getHost();

        if ($databaseHost !== $projectDsn->getHost()) {
            $dbTypeSharedTables = match ($databaseType) {
                DATABASE_TYPE_DOCUMENTSDB => \array_filter(\explode(',', System::getEnv('_APP_DATABASE_DOCUMENTSDB_SHARED_TABLES', ''))),
                DATABASE_TYPE_VECTORSDB => \array_filter(\explode(',', System::getEnv('_APP_DATABASE_VECTORSDB_SHARED_TABLES', ''))),
                default => [],
            };

            if (\in_array($databaseHost, $dbTypeSharedTables, true)) {
                return $this->applyHooks(
                    $database
                        ->setSharedTables(true)
                        ->setGlobalCollections($globalCollections)
                        ->setTenant($project->getSequence())
                        ->setNamespace($databaseDsn->getParam('namespace')),
                    relationships: true,
                );
            }

            return $this->applyHooks(
                $database
                    ->setSharedTables(false)
                    ->setTenant(null)
                    ->setNamespace('_' . $project->getSequence()),
                relationships: true,
            );
        }

        if (\in_array($projectDsn->getHost(), $sharedTables, true)) {
            return $this->applyHooks(
                $database
                    ->setSharedTables(true)
                    ->setGlobalCollections($globalCollections)
                    ->setTenant($project->getSequence())
                    ->setNamespace($projectDsn->getParam('namespace')),
                relationships: true,
            );
        }

        return $this->applyHooks(
            $database
                ->setSharedTables(false)
                ->setTenant(null)
                ->setNamespace('_' . $project->getSequence()),
            relationships: true,
        );
    }

    protected function newDatabase(Adapter $adapter, ?Database $destination = null): Database
    {
        return new Database($adapter, $this->cache);
    }

    /**
     * A MongoDB pool keeps its data in the database its DSN names, every other pool in {@see self::$database}.
     */
    protected function adapter(string $name): DatabasePool
    {
        $database = Config::getParam('mongodb-databases', [])[$name] ?? '';

        return (new DatabasePool($this->pools->get($name)))
            ->setHostname($name)
            ->setDatabase($database !== '' ? $database : $this->database);
    }

    protected function configureDocumentTypes(Database $database): Database
    {
        return $database
            ->setDocumentType('users', User::class)
            ->setDocumentType('projects', Project::class);
    }

    protected function destinationFor(DSN $dsn): ?Database
    {
        return null;
    }

    protected function configureProject(Database $database, Document $project, DSN $dsn): Database
    {
        $sharedTables = \explode(',', System::getEnv('_APP_DATABASE_SHARED_TABLES', ''));

        if (\in_array($dsn->getHost(), $sharedTables, true)) {
            return $database
                ->setSharedTables(true)
                ->setGlobalCollections($this->projectGlobalCollections())
                ->setTenant($project->getSequence())
                ->setNamespace($dsn->getParam('namespace'));
        }

        return $database
            ->setSharedTables(false)
            ->setTenant(null)
            ->setNamespace('_' . $project->getSequence());
    }

    private function applyHooks(Database $database, bool $relationships = false): Database
    {
        $database->addHook(new Permissions());

        if ($relationships) {
            $database->addHook(new Relationships());
            $database->addHook(new UniqueId());
        }

        if ($database->hasSharedTables() && $database->getTenant() !== null) {
            $database->addHook(new Tenancy());
        }

        return $database;
    }

    private function configureOptions(Database $database, int $timeout, int $maxQueryValues, array $metadata): void
    {
        foreach ($metadata as $key => $value) {
            $database->setMetadata($key, $value);
        }

        if ($timeout > 0) {
            $database->setTimeout($timeout);
        }

        if ($maxQueryValues > 0) {
            $database->setMaxQueryValues($maxQueryValues);
        }
    }

    private function dsn(?string $value): DSN
    {
        try {
            return new DSN($value ?? '');
        } catch (\InvalidArgumentException) {
            return new DSN('mysql://' . $value);
        }
    }

    /**
     * Internal id of the project that owns the encrypted values of a document read or written through `$database`.
     *
     * The owner is read only from where the row lives, never from the request: a project
     * database belongs to the project its tenant or namespace names, and a row of the
     * platform database belongs to the console or to the project the row names. When the
     * owner cannot be told this throws, so a value is never encrypted for the wrong
     * project or for none.
     *
     * @throws \RuntimeException when the collection or the owning project is unknown
     */
    public function getProject(Database $database, string $collection, Document $document): string
    {
        if ($collection === '') {
            throw new \RuntimeException('An encrypted value needs a collection to find its project.');
        }

        if ($database->hasSharedTables()) {
            $tenant = $database->isTenantPerDocument() ? $document->getTenant() : $database->getTenant();
            $project = (string) ($tenant ?? '');
        } elseif ($database->getNamespace() === $this->platformNamespace) {
            $project = $this->getPlatformProject($collection, $document);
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
    private function getPlatformProject(string $collection, Document $document): string
    {
        return match ($collection) {
            // The console's own users, and what signs them in
            'users', 'tokens', 'authenticators', 'challenges', 'sessions', 'devices', 'identities', 'memberships', 'providers' => self::CONSOLE_PROJECT,
            'projects' => $document->getSequence() ?? '',
            'schedules', 'webhooks', 'installations' => (string) $document->getAttribute('projectInternalId', ''),
            // Keys and transfers name the resource they act on; a project's are the only ones stored here
            'keys', 'transfers' => $document->getAttribute('resourceType') === RESOURCE_TYPE_PROJECTS
                ? (string) $document->getAttribute('resourceInternalId', '')
                : '',
            default => '',
        };
    }

    private function projectGlobalCollections(): array
    {
        /** @var array $collections */
        $collections = Config::getParam('collections', []);
        $globalCollections = \array_keys($collections['projects'] ?? []);
        $globalCollections[] = 'audit';

        return $globalCollections;
    }
}
