<?php

namespace Appwrite\Database\Migration;

use Appwrite\Database\Bootstrap;
use Appwrite\Database\Factory;
use Appwrite\Execution\Store;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\DSN\DSN;

/**
 * Moves a project off its legacy dedicated `_{sequence}` tables onto the shared tables,
 * offline, and finishes a move an earlier run left half done.
 *
 * Until the flip the dedicated tables stay the project's only copy: every run purges what
 * an earlier one wrote to the shared tables and copies again, so a crash anywhere before
 * the flip is a clean restart. The flip moves the project's DSN only once the copy
 * verifies. After it the dedicated tables are only a leftover: the platform rows that
 * named their sequences are repointed and the tables dropped, product hosts first and the
 * main host's `_metadata` last, so a surviving `_{sequence}__metadata` marks a move whose
 * drop has yet to finish.
 */
final class Relocation
{
    private const string CONSOLE = 'console';

    private const string PROJECTS = 'projects';

    private const string DATABASES = 'databases';

    private const string DATABASE = 'database';

    private const string TYPE = 'type';

    private const string NAMESPACE = 'namespace';

    /**
     * The scheme a legacy DSN that is only a host name is read with, as everything that
     * routes a project by its DSN reads it.
     */
    private const string LEGACY = 'mysql';

    private const array PRODUCTS = [DATABASE_TYPE_DOCUMENTSDB, DATABASE_TYPE_VECTORSDB];

    private const array CARRIED = [
        CollectionKind::System,
        CollectionKind::Database,
        CollectionKind::Collection,
        CollectionKind::Bucket,
    ];

    private const array SWEPT = [
        CollectionKind::System,
        CollectionKind::Database,
        CollectionKind::Bucket,
    ];

    private const int PAGE = 100;

    /**
     * @var list<string>
     */
    private readonly array $system;

    private readonly Sweep $sweep;

    private readonly Verifier $verifier;

    private readonly Purge $purge;

    /**
     * @var array<string, true> hosts whose shared namespace this process brought up
     */
    private array $ready = [];

    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly Handles $handles,
        private readonly Bootstrap $bootstrap,
        private readonly ?Store $executions = null,
        private readonly Copy $copy = new Copy(),
        private readonly Repoint $repoint = new Repoint(),
        private readonly ExecutionRepoint $executionRepoint = new ExecutionRepoint(),
        private readonly Drop $drop = new Drop(),
    ) {
        $this->system = Factory::projectGlobalCollections();
        $this->sweep = new Sweep($this->system);
        $this->verifier = new Verifier($this->system);
        $this->purge = new Purge($this->system);
    }

    /**
     * Whether the project still routes to dedicated tables: its DSN names any scheme but
     * the shared one, a bare host name included.
     */
    public static function dedicated(Document $project): bool
    {
        $dsn = (string) $project->getAttribute(self::DATABASE, '');

        return $project->getId() !== self::CONSOLE
            && $dsn !== ''
            && self::dsn($dsn)->getScheme() !== Factory::SCHEME;
    }

    /**
     * The project's dedicated tables on the host its DSN names.
     */
    public function source(Document $project): Database
    {
        return $this->handles->source($project, self::dsn((string) $project->getAttribute(self::DATABASE, ''))->getHost());
    }

    /**
     * Relocate a dedicated project and drop its dedicated tables; for a project already on
     * the shared tables, finish dropping any it left behind. Flipping sets the project's
     * new DSN on $project as well as on its platform row.
     *
     * @throws Unverified when the copy does not match the dedicated tables; the project is not flipped
     */
    public function move(Document $project): void
    {
        if ($project->getId() === self::CONSOLE) {
            return;
        }

        if ((string) $project->getAttribute(self::DATABASE, '') === '') {
            Console::warning("Project {$project->getId()} has no database DSN, so it was not relocated");

            return;
        }

        if (self::dedicated($project)) {
            $this->relocate($project);
        }

        $this->retire($project);
    }

    private function relocate(Document $project): void
    {
        $host = self::dsn((string) $project->getAttribute(self::DATABASE, ''))->getHost();
        $source = $this->handles->source($project, $host);

        $this->prepare($host, audit: true);

        if ($this->holds($source)) {
            $this->carry($project, $host, $source);
        }

        $this->flip($project, $host);
    }

    /**
     * Copy the project onto the shared tables of its main host and of every product host
     * its documentsdb and vectorsdb databases live on, then verify the copy.
     *
     * @throws Unverified
     */
    private function carry(Document $project, string $host, Database $source): void
    {
        $namespace = Factory::projectNamespace();
        $tenant = (string) $project->getSequence();
        $structure = new Structure();

        $destination = $this->handles->destination($project, $host, $namespace);
        $this->purge->run($destination, $tenant);

        $main = new ProjectScope($source, $destination, $this->system);
        $pairs = $this->build($source, $destination, $main, $structure);
        $rows = $this->fill($source, $destination, $main, $pairs);

        /** @var array<string, array{source: Database, destination: Verbatim, scope: ProjectScope, pairs: list<array{source: string, destination: string}>}> $products */
        $products = [];

        foreach ($this->products($source, $host, legacy: true) as $product) {
            $this->prepare($product, audit: false);

            $productSource = $this->handles->source($project, $product);
            $productDestination = $this->handles->destination($project, $product, $namespace);
            $this->purge->run($productDestination, $tenant);

            if (!$this->holds($productSource)) {
                continue;
            }

            $scope = new ProjectScope($productSource, $productDestination, $this->system, $main->resolver());
            $productPairs = $this->build($productSource, $productDestination, $scope, $structure);
            $rows += $this->fill($productSource, $productDestination, $scope, $productPairs);

            $products[$product] = [
                'source' => $productSource,
                'destination' => $productDestination,
                'scope' => $scope,
                'pairs' => $productPairs,
            ];
        }

        $this->sweep->run($destination, $this->swept($pairs));

        $issues = $this->verifier->verify($source, $destination, $pairs, $main, true);
        $discrepancies = $main->discrepancies();

        foreach ($products as $product => $moved) {
            foreach ($this->verifier->verify($moved['source'], $moved['destination'], $moved['pairs'], $moved['scope'], false) as $issue) {
                $issues[] = "{$product}: {$issue}";
            }

            foreach ($moved['scope']->discrepancies() as $discrepancy) {
                $discrepancies[] = "{$product}: {$discrepancy}";
            }
        }

        foreach ([...$discrepancies, ...$structure->discrepancies()] as $discrepancy) {
            Console::warning("Project {$project->getId()}: {$discrepancy}");
        }

        if ($issues !== []) {
            throw new Unverified($project->getId(), $issues);
        }

        $this->rewrite($destination);

        Console::info("Project {$project->getId()}: copied {$rows} row(s) onto the shared tables and verified them");
    }

    /**
     * Create the destination tables of every collection the scope carries, then link the
     * relationships between them, which names the junctions.
     *
     * @return list<array{source: string, destination: string}> the pairs to copy, junctions last
     */
    private function build(Database $source, Verbatim $destination, ProjectScope $scope, Structure $structure): array
    {
        $pairs = $scope->pairs(self::CARRIED);

        foreach ($pairs as $pair) {
            if ($this->kind($pair['source']) !== CollectionKind::System) {
                $structure->create($source, $destination, $pair['source'], $pair['destination']);
            }
        }

        foreach ($pairs as $pair) {
            if ($this->kind($pair['source']) === CollectionKind::Collection) {
                $structure->relate($source, $destination, $pair['source'], $scope);
            }
        }

        return [...$pairs, ...$scope->pairs([CollectionKind::Junction])];
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @return int rows written
     */
    private function fill(Database $source, Verbatim $destination, ProjectScope $scope, array $pairs): int
    {
        $rows = 0;

        foreach ($pairs as $pair) {
            $rows += $this->copy->run($source, $destination, $pair['source'], $scope);
        }

        return $rows;
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @return list<string> the destination collections whose references the sweep resolves
     */
    private function swept(array $pairs): array
    {
        $collections = [];

        foreach ($pairs as $pair) {
            if (\in_array($this->kind($pair['source']), self::SWEPT, true)) {
                $collections[] = $pair['destination'];
            }
        }

        return $collections;
    }

    /**
     * Point the project's databases that still name a dedicated DSN at the shared tables
     * of the same host, as a database created there is given.
     */
    private function rewrite(Verbatim $destination): void
    {
        foreach ($this->rows($destination, self::DATABASES) as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value === '' || self::dsn($value)->getScheme() === Factory::SCHEME) {
                continue;
            }

            $update = new Document([
                self::DATABASE => Factory::projectDsn(self::dsn($value)->getHost()),
                Document::UPDATED_AT => $row->getUpdatedAt(),
            ]);

            $destination->getAuthorization()->skip(
                static fn (): Document => Copy::withoutSubqueries(
                    $destination,
                    self::DATABASES,
                    static fn (): Document => $destination->verbatim(
                        static fn (): Document => $destination->updateDocument(self::DATABASES, $row->getId(), $update),
                    ),
                ),
            );
        }
    }

    private function flip(Document $project, string $host): void
    {
        $dsn = Factory::projectDsn($host);
        $update = new Document([self::DATABASE => $dsn]);

        $this->dbForPlatform->getAuthorization()->skip(
            fn (): Document => Copy::withoutSubqueries(
                $this->dbForPlatform,
                self::PROJECTS,
                fn (): Document => $this->dbForPlatform->updateDocument(self::PROJECTS, $project->getId(), $update),
            ),
        );
        $this->dbForPlatform->purgeCachedDocument(self::PROJECTS, $project->getId());

        $project->setAttribute(self::DATABASE, $dsn);

        Console::success("Project {$project->getId()}: now on the shared tables of {$host}");
    }

    /**
     * Repoint what still names the sequences of the project's dedicated tables, then drop
     * them, when the host its DSN names still holds them.
     */
    private function retire(Document $project): void
    {
        $dsn = self::dsn((string) $project->getAttribute(self::DATABASE, ''));
        $host = $dsn->getHost();
        $source = $this->handles->source($project, $host);

        if (!$this->holds($source)) {
            return;
        }

        $destination = $this->handles->destination($project, $host, $dsn->getParam(self::NAMESPACE, ''));

        $this->repoint->run($this->dbForPlatform, $destination, $project);

        if ($this->executions !== null && $this->executions->isEnabled()) {
            $this->executionRepoint->run($this->executions, $source, $destination, $project);
        }

        $this->forget($destination);

        $dropped = 0;

        foreach ($this->products($destination, $host, legacy: false) as $product) {
            $dropped += $this->drop->run($this->handles->source($project, $product));
        }

        $dropped += $this->drop->run($source);

        Console::info("Project {$project->getId()}: dropped {$dropped} dedicated table(s)");
    }

    /**
     * Drop what the cache holds of the tenant's tables, so nothing read while they were
     * being written outlives the move.
     */
    private function forget(Database $destination): void
    {
        $collections = $destination->getAuthorization()->skip(static function () use ($destination): array {
            $collections = [];

            foreach ($destination->cursor(Database::METADATA) as $metadata) {
                $collections[] = $metadata->getId();
            }

            return $collections;
        });

        foreach ($collections as $collection) {
            $destination->purgeCachedCollection($collection);
        }

        $destination->purgeCachedCollection(Database::METADATA);
    }

    /**
     * Bring the host's shared namespace up to the project schema, once per process.
     */
    private function prepare(string $host, bool $audit): void
    {
        if (isset($this->ready[$host])) {
            return;
        }

        $this->bootstrap->run($this->handles->setup($host, Factory::projectNamespace()), audit: $audit);
        $this->ready[$host] = true;
    }

    /**
     * The hosts other than $main the project's documentsdb and vectorsdb databases live
     * on, read from its `databases` rows on $database; with $legacy only those whose DSN
     * still names dedicated tables.
     *
     * @return list<string>
     */
    private function products(Database $database, string $main, bool $legacy): array
    {
        $hosts = [];

        foreach ($this->rows($database, self::DATABASES) as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value === '' || !\in_array($row->getAttribute(self::TYPE), self::PRODUCTS, true)) {
                continue;
            }

            $dsn = self::dsn($value);

            if ($legacy && $dsn->getScheme() === Factory::SCHEME) {
                continue;
            }

            if ($dsn->getHost() !== $main) {
                $hosts[$dsn->getHost()] = true;
            }
        }

        return \array_map(\strval(...), \array_keys($hosts));
    }

    private function holds(Database $source): bool
    {
        return $source->collectionExists(Database::METADATA);
    }

    private function kind(string $collection): CollectionKind
    {
        return CollectionKind::of($collection, $this->system);
    }

    /**
     * @return list<Document>
     */
    private function rows(Database $database, string $collection): array
    {
        $rows = [];
        $last = null;

        do {
            $queries = [Query::orderAsc(Document::SEQUENCE), Query::limit(self::PAGE)];

            if ($last !== null) {
                $queries[] = Query::cursorAfter($last);
            }

            $page = \array_values($database->getAuthorization()->skip(
                static fn (): array => Copy::withoutSubqueries(
                    $database,
                    $collection,
                    static fn (): array => $database->find($collection, $queries),
                ),
            ));

            \array_push($rows, ...$page);
            $last = $page === [] ? null : $page[\array_key_last($page)];
        } while (\count($page) === self::PAGE);

        return $rows;
    }

    private static function dsn(string $value): DSN
    {
        try {
            return new DSN($value);
        } catch (\InvalidArgumentException) {
            return new DSN(self::LEGACY . '://' . $value);
        }
    }
}
