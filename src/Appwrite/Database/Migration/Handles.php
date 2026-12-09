<?php

namespace Appwrite\Database\Migration;

use Appwrite\Database\Factory;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Hook\Tenancy;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Group;

/**
 * The database handles a project move reads and writes through. Each writes rows as
 * given: validation is off, dates are kept, and unknown attributes are dropped. None
 * carries the relationship or unique id hooks: the copy moves relationship columns and
 * junction rows as they are, and creating a relationship is schema work on the handle,
 * not the hook's. Callers run reads and writes inside an authorization skip.
 */
final readonly class Handles
{
    public function __construct(
        private Group $pools,
        private Cache $cache,
        private Authorization $authorization,
    ) {
    }

    /**
     * The project's legacy dedicated tables on $host, under the `_{sequence}` namespace.
     */
    public function source(Document $project, string $host): Database
    {
        $database = $this->configure(new Database($this->adapter($host), $this->cache));

        $database
            ->setSharedTables(false)
            ->setTenant(null)
            ->setNamespace('_' . $project->getSequence());

        return $database->addHook(new Permissions());
    }

    /**
     * The project's tenant of the shared tables under $namespace on $host. Every table
     * the move creates for the project, user tables, database and bucket tables and
     * junctions alike, is created through this handle, so its `_metadata` row carries
     * the tenant.
     */
    public function destination(Document $project, string $host, string $namespace): Verbatim
    {
        $database = $this->configure(new Verbatim($this->adapter($host), $this->cache));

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
     * The shared tables under $namespace on $host with no tenant, for creating the global
     * system collections every tenant shares. Never use it for a project's own tables:
     * their `_metadata` rows would carry no tenant, which makes them visible to, and
     * deletable by, every other project.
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
    private function configure(Database $database): Database
    {
        $database
            ->setAuthorization($this->authorization)
            ->setValidation(false)
            ->setPreserveDates(true)
            ->setDropUnknownAttributes(true)
            ->setDocumentType('users', User::class)
            ->setDocumentType('projects', Project::class);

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
