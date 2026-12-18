<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Factory;
use Appwrite\Database\Migration\Handles;
use Appwrite\Database\Migration\Verbatim;
use Appwrite\Utopia\Database\Documents\Project;
use Appwrite\Utopia\Database\Documents\User;
use PDO;
use Utopia\Audit\Adapter\Database as AuditDatabase;
use Utopia\Audit\Audit;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Pool as DatabasePool;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Hook\Permissions;
use Utopia\Database\Index;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Pools\Adapter\Stack;
use Utopia\Pools\Group;
use Utopia\Pools\Pool;

/**
 * An install as a project move finds it: the main project pool and a vectorsdb product
 * pool, each its own in-memory SQLite, the `_console` platform database on the main pool,
 * and legacy dedicated projects seeded under `_{sequence}` the way project creation
 * provisioned them before shared tables were the only mode.
 */
final class Fixture
{
    public const string MAIN = 'database_db_main';

    public const string VECTORS = 'vectorsdb_db_main';

    public const string NAMESPACE = '_projects';

    public const string PLATFORM = '_console';

    public const string PROJECTS = 'projects';

    public readonly Group $pools;

    public readonly Cache $cache;

    public readonly Authorization $authorization;

    public readonly Handles $handles;

    private ?Database $platform = null;

    /**
     * @var array<string, Database> host and namespace => tenant-less handle of that bootstrapped shared namespace
     */
    private array $shared = [];

    public function __construct()
    {
        $this->pools = new Group();

        foreach ([self::MAIN, self::VECTORS] as $host) {
            $adapter = self::adapter();
            $this->pools->add(new Pool(new Stack(), $host, 1, static fn (): SQLite => $adapter, 1.0));
        }

        $this->cache = new Cache(new MemoryCache());
        $this->authorization = new Authorization();
        $this->handles = new Handles($this->pools, $this->cache, $this->authorization);
    }

    /**
     * The project collection ids every tenant of a shared namespace shares.
     *
     * @return list<string>
     */
    public static function system(): array
    {
        return \array_values(Factory::projectGlobalCollections());
    }

    /**
     * The project collections project creation provisioned, keyed by id.
     *
     * @return array<string, array{attributes: list<Attribute>, indexes: list<Index>}>
     */
    public static function collections(): array
    {
        $collections = [];

        foreach (Config::getParam('collections', [])['projects'] ?? [] as $id => $collection) {
            if (($collection['$collection'] ?? '') !== Database::METADATA) {
                continue;
            }

            $collections[$id] = [
                'attributes' => \array_values($collection['attributes'] ?? []),
                'indexes' => \array_values($collection['indexes'] ?? []),
            ];
        }

        return $collections;
    }

    /**
     * The `_console` platform database, holding a `projects` collection with each
     * project's `name` and `database` DSN.
     */
    public function platform(): Database
    {
        if ($this->platform !== null) {
            return $this->platform;
        }

        $platform = new Database(
            (new DatabasePool($this->pools->get(self::MAIN)))->setHostname(self::MAIN)->setDatabase(APP_DATABASE),
            $this->cache,
        );

        $platform
            ->setAuthorization($this->authorization)
            ->setDropUnknownAttributes(true)
            ->setNamespace(self::PLATFORM)
            ->setDocumentType('users', User::class)
            ->setDocumentType(self::PROJECTS, Project::class)
            ->addHook(new Permissions());

        $platform->create();
        $platform->createCollection(Collection::create(
            id: self::PROJECTS,
            attributes: [
                Attribute::string(key: 'name', size: 128),
                Attribute::string(key: 'database', size: 256, required: true),
            ],
        ));

        return $this->platform = $platform;
    }

    /**
     * A project row on the platform database. Its DSN defaults to the bare main host a
     * legacy dedicated project was created with.
     */
    public function project(string $sequence, string $database = self::MAIN, ?string $id = null): Document
    {
        return $this->create($this->platform(), self::PROJECTS, [
            '$id' => $id ?? 'project-' . $sequence,
            '$sequence' => $sequence,
            'name' => 'Project ' . $sequence,
            'database' => $database,
        ]);
    }

    /**
     * Seed the project's legacy dedicated tables on $host under `_{sequence}`: the
     * database and its `_metadata`, and with $system every project collection and the
     * audit collection, as project creation provisioned them on the main pool. A
     * product pool held only the database and its `_metadata`.
     */
    public function legacy(Document $project, string $host = self::MAIN, bool $system = true): Database
    {
        return $this->seed($this->handles->source($project, $host), $system);
    }

    /**
     * Bootstrap the shared $namespace on $host once: the database and its `_metadata`,
     * and with $system every project collection and the audit collection, all global.
     * Returns the tenant-less handle the bootstrap ran through.
     */
    public function shared(string $host = self::MAIN, bool $system = true, string $namespace = self::NAMESPACE): Database
    {
        return $this->shared[$host . '/' . $namespace] ??= $this->seed($this->handles->setup($host, $namespace), $system);
    }

    public function source(Document $project, string $host = self::MAIN): Database
    {
        return $this->handles->source($project, $host);
    }

    public function destination(Document $project, string $host = self::MAIN): Verbatim
    {
        return $this->handles->destination($project, $host, self::NAMESPACE);
    }

    /**
     * @param array<string, mixed> $attributes
     */
    public function create(Database $database, string $collection, array $attributes): Document
    {
        return $database->getAuthorization()->skip(
            static fn (): Document => $database->createDocument($collection, new Document($attributes)),
        );
    }

    public function read(Database $database, string $collection, string $documentId): Document
    {
        return $database->getAuthorization()->skip(
            static fn (): Document => $database->getDocument($collection, $documentId),
        );
    }

    /**
     * @param list<Query> $queries
     * @return list<Document>
     */
    public function find(Database $database, string $collection, array $queries = []): array
    {
        return \array_values($database->getAuthorization()->skip(
            static fn (): array => $database->find($collection, $queries),
        ));
    }

    private function seed(Database $database, bool $system): Database
    {
        $database->create();

        if (!$system) {
            return $database;
        }

        (new Audit(new AuditDatabase($database)))->setup();

        foreach (self::collections() as $id => $collection) {
            $database->createCollection(Collection::create(
                id: $id,
                attributes: $collection['attributes'],
                indexes: $collection['indexes'],
            ));
        }

        return $database;
    }

    /**
     * SQLite keeps no database name, so it reports none as existing, while audit setup
     * refuses to run before its database exists: a namespace exists here once its
     * `_metadata` table does, as a created database would on a server.
     */
    private static function adapter(): SQLite
    {
        $connection = new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]);

        return new class ($connection) extends SQLite {
            #[\Override]
            public function exists(string $database): bool
            {
                return $this->collectionExists($database, Database::METADATA);
            }
        };
    }
}
