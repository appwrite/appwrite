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
    public const string SCHEME = 'appwrite';

    public const string PROJECT_NAMESPACE = '_projects';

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

        return $this->applyHooks($this->configureProject($database, $project, $dsn));
    }

    public function setup(string $hostname): Database
    {
        return $this->applyHooks(
            $this->newDatabase($this->adapter($hostname))
                ->setSharedTables(true)
                ->setTenant(null)
                ->setNamespace(self::projectNamespace())
        );
    }

    public static function projectNamespace(): string
    {
        return System::getEnv('_APP_DATABASE_SHARED_NAMESPACE', '') ?: self::PROJECT_NAMESPACE;
    }

    public static function projectDsn(string $host): string
    {
        return self::SCHEME . '://' . $host . '?database=' . APP_DATABASE . '&namespace=' . self::projectNamespace();
    }

    /**
     * @return list<string>
     */
    public static function projectGlobalCollections(): array
    {
        /** @var array $collections */
        $collections = Config::getParam('collections', []);
        $globalCollections = \array_keys($collections['projects'] ?? []);
        $globalCollections[] = 'audit';

        return $globalCollections;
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
        $dsn = $this->dsn($databaseDocument->getAttribute('database') ?: $project->getAttribute('database', ''));

        $database = $this->newDatabase($this->adapter($dsn->getHost()));

        $database
            ->setAuthorization($this->authorization)
            ->setCheckGrants(true);

        if ($database->getAdapter()->hasFeature(Schemaless::class)) {
            $database->setSchemaless($databaseDocument->getAttribute('type', '') === DATABASE_TYPE_DOCUMENTSDB);
        }

        if ($preserveDates) {
            $database->setPreserveDates(true);
        }

        $this->configureOptions($database, $timeout, $maxQueryValues, $metadata);

        return $this->applyHooks($this->configureProject($database, $project, $dsn), relationships: true);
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
        return $database
            ->setSharedTables(true)
            ->setGlobalCollections(self::projectGlobalCollections())
            ->setTenant($project->getSequence())
            ->setNamespace($dsn->getParam('namespace', ''));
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
}
