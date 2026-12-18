<?php

namespace Appwrite\Database\Migration;

use Appwrite\Database\Factory;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Feature\Schemaless;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Group;

final readonly class Handles
{
    public function __construct(
        private Group $pools,
        private Cache $cache,
        private Authorization $authorization,
    ) {
    }

    public function source(Document $project, string $host, bool $schemaless = false): Database
    {
        return $this->raw($host, '_' . $project->getSequence(), $schemaless);
    }

    /**
     * Reads a shared namespace past its tenant filter, so it sees every tenant's rows.
     */
    public function raw(string $host, string $namespace, bool $schemaless = false): Database
    {
        $database = $this->configure(new Database($this->adapter($host), $this->cache), $schemaless);

        $database
            ->setSharedTables(false)
            ->setTenant(null)
            ->setNamespace($namespace);

        return $database->addHook(new Permissions());
    }

    public function destination(Document $project, string $host, string $namespace, bool $schemaless = false): Verbatim
    {
        $database = $this->configure(new Verbatim($this->adapter($host), $this->cache), $schemaless);

        $database
            ->setSharedTables(true)
            ->setGlobalCollections(Factory::projectGlobalCollections())
            ->setTenant($project->getSequence())
            ->setNamespace($namespace);

        $database
            ->addHook(new Permissions())
            ->addHook(new Tenancy());

        return $database;
    }

    /**
     * Only for the global system collections: a project table created through it carries no
     * tenant, which makes it visible to, and deletable by, every other project.
     */
    public function setup(string $host, string $namespace): Database
    {
        $database = $this->configure(new Database($this->adapter($host), $this->cache));

        $database
            ->setSharedTables(true)
            ->setTenant(null)
            ->setNamespace($namespace);

        return $database->addHook(new Permissions());
    }

    /**
     * @template T of Database
     * @param T $database
     * @return T
     */
    private function configure(Database $database, bool $schemaless = false): Database
    {
        $database
            ->setAuthorization($this->authorization)
            ->setValidation(false)
            ->setPreserveDates(true)
            ->setDropUnknownAttributes(!$schemaless)
            ->setDocumentType('users', User::class)
            ->setDocumentType('projects', Project::class);

        if ($database->getAdapter()->hasFeature(Schemaless::class)) {
            $database->setSchemaless($schemaless);
        }

        return $database;
    }

    private function adapter(string $host): DatabasePool
    {
        $database = Config::getParam('mongodb-databases', [])[$host] ?? '';

        return (new DatabasePool($this->pools->get($host)))
            ->setHostname($host)
            ->setDatabase($database !== '' ? $database : APP_DATABASE);
    }
}
