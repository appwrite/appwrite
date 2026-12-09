<?php

namespace Appwrite\Database\Migration;

use Appwrite\Database\Bootstrap;
use Appwrite\Database\Factory;
use Appwrite\Execution\Store;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\NotFound;
use Utopia\Database\Query;
use Utopia\DSN\DSN;

final class Relocation
{
    private const string CONSOLE = 'console';

    private const string PROJECTS = 'projects';

    private const string DATABASES = 'databases';

    private const string DATABASE = 'database';

    private const string TYPE = 'type';

    private const string NAMESPACE = 'namespace';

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
     * @var array<string, true> hosts whose shared namespace this process bootstrapped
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

    public static function dedicated(Document $project): bool
    {
        $dsn = (string) $project->getAttribute(self::DATABASE, '');

        return $project->getId() !== self::CONSOLE
            && $dsn !== ''
            && !self::shared($dsn);
    }

    /**
     * @param list<Document> $databases the project's `databases` rows, whose DSNs may name more shared namespaces
     */
    public static function live(Document $project, array $databases = []): bool
    {
        $namespaces = [Factory::projectNamespace()];

        foreach ([$project, ...$databases] as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value !== '' && self::shared($value)) {
                $namespaces[] = self::dsn($value)->getParam(self::NAMESPACE, '');
            }
        }

        return \in_array(self::legacy($project), $namespaces, true);
    }

    public function source(Document $project): Database
    {
        return $this->handles->source($project, self::dsn((string) $project->getAttribute(self::DATABASE, ''))->getHost());
    }

    /**
     * Flipping sets the project's new DSN on $project as well as on its platform row.
     *
     * @throws Unverified when the copy or the platform pointers do not match; nothing is dropped
     * @throws \RuntimeException when the project's legacy namespace is the shared namespace itself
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
        } else {
            $this->settle($project);
        }

        $this->retire($project);
    }

    private function relocate(Document $project): void
    {
        $this->guard($project);

        $host = self::dsn((string) $project->getAttribute(self::DATABASE, ''))->getHost();
        $source = $this->handles->source($project, $host);

        $this->prepare($host, audit: true);

        if ($this->holds($source)) {
            $this->carry($project, $host, $source);
        }

        $this->flip($project, $host);
    }

    /**
     * @throws Unverified
     */
    private function carry(Document $project, string $host, Database $source): void
    {
        $structure = new Structure();

        $destination = $this->handles->destination($project, $host, Factory::projectNamespace());
        $databases = $this->rows($source, self::DATABASES);
        $hosts = $this->hosts($databases, $host, legacy: true);
        $schemaless = $this->schemaless($databases);

        $this->restart($project, $source, $destination, $hosts, $schemaless);

        $main = new ProjectScope($source, $destination, $this->system);
        $pairs = $this->build($source, $destination, $main, $structure);
        $rows = $this->fill($source, $destination, $main, $pairs);

        $products = $this->products($project, $hosts, $schemaless, $main->resolver(), $structure);

        $this->sweep->run($destination, $this->swept($pairs));

        $issues = [
            ...$this->verifier->verify($source, $destination, $pairs, $main, true),
            ...$products['issues'],
        ];

        $this->warn($project, [...$main->discrepancies(), ...$products['discrepancies'], ...$structure->discrepancies()]);

        if ($issues !== []) {
            throw new Unverified($project->getId(), $issues);
        }

        $this->rewrite($destination, [$host, ...$hosts]);

        $rows += $products['rows'];

        Console::info("Project {$project->getId()}: copied {$rows} row(s) onto the shared tables and verified them");
    }

    /**
     * The product tables an earlier attempt copied are named after the destination
     * `databases` rows that attempt wrote, so they are cleared before the purge removes those rows.
     *
     * @param list<string> $hosts
     * @param list<string> $schemaless
     */
    private function restart(Document $project, Database $source, Verbatim $destination, array $hosts, array $schemaless): void
    {
        if ($this->rows($destination, self::DATABASES) !== []) {
            $this->clear($project, $hosts, $schemaless, (new ProjectScope($source, $destination, $this->system))->resolver());
        }

        $this->purge->run($destination, (string) $project->getSequence());
    }

    /**
     * A project already on the shared tables may keep documentsdb and vectorsdb databases
     * on dedicated tables: the product hosts once had their own shared-tables switch.
     *
     * @throws Unverified
     */
    private function settle(Document $project): void
    {
        $dsn = self::dsn((string) $project->getAttribute(self::DATABASE, ''));
        $host = $dsn->getHost();
        $destination = $this->handles->destination($project, $host, $dsn->getParam(self::NAMESPACE, ''));

        $databases = $this->rows($destination, self::DATABASES);
        $hosts = $this->hosts($databases, $host, legacy: true);

        if ($hosts === []) {
            return;
        }

        $this->guard($project);

        $parents = new Resolver($destination, $destination, static fn (string $collection, Document $row): Document => $row, true);
        $schemaless = $this->schemaless($databases);
        $structure = new Structure();

        $this->clear($project, $hosts, $schemaless, $parents);
        $products = $this->products($project, $hosts, $schemaless, $parents, $structure);

        $this->warn($project, [...$products['discrepancies'], ...$structure->discrepancies()]);

        if ($products['issues'] !== []) {
            throw new Unverified($project->getId(), $products['issues']);
        }

        $this->rewrite($destination, $hosts);
        $this->forget($destination);

        Console::info("Project {$project->getId()}: copied {$products['rows']} product database row(s) onto the shared tables and verified them");
    }

    /**
     * @param list<string> $hosts
     * @param list<string> $schemaless the hosts among $hosts that serve documentsdb databases
     * @return array{rows: int, issues: list<string>, discrepancies: list<string>}
     */
    private function products(Document $project, array $hosts, array $schemaless, Resolver $parents, Structure $structure): array
    {
        $rows = 0;
        $issues = [];
        $discrepancies = [];

        foreach ($hosts as $host) {
            [$source, $destination] = $this->product($project, $host, $schemaless);

            if (!$this->holds($source)) {
                continue;
            }

            $scope = new ProjectScope($source, $destination, $this->system, $parents);
            $pairs = $this->build($source, $destination, $scope, $structure);
            $rows += $this->fill($source, $destination, $scope, $pairs);

            foreach ($this->verifier->verify($source, $destination, $pairs, $scope, false) as $issue) {
                $issues[] = "{$host}: {$issue}";
            }

            foreach ($scope->discrepancies() as $discrepancy) {
                $discrepancies[] = "{$host}: {$discrepancy}";
            }
        }

        return ['rows' => $rows, 'issues' => $issues, 'discrepancies' => $discrepancies];
    }

    /**
     * Drops only the product tables a copy of the legacy ones writes, never every table the
     * tenant owns on a product host: the tenant may keep live databases there.
     *
     * @param list<string> $hosts
     * @param list<string> $schemaless
     * @param Resolver $parents names the destination databases an earlier attempt copied
     */
    private function clear(Document $project, array $hosts, array $schemaless, Resolver $parents): void
    {
        foreach ($hosts as $host) {
            [$source, $destination] = $this->product($project, $host, $schemaless);

            if (!$this->holds($source)) {
                continue;
            }

            $pairs = \array_reverse((new ProjectScope($source, $destination, $this->system, $parents))->pairs([CollectionKind::Collection, CollectionKind::Junction]));

            $destination->getAuthorization()->skip(static function () use ($pairs, $destination): void {
                foreach ($pairs as $pair) {
                    Drop::table($destination, $pair['destination']);

                    if (!$destination->getDocument(Database::METADATA, $pair['destination'])->isEmpty()) {
                        $destination->deleteDocument(Database::METADATA, $pair['destination']);
                    }

                    $destination->purgeCachedCollection($pair['destination']);
                }
            });
        }
    }

    /**
     * @param list<string> $schemaless
     * @return array{0: Database, 1: Verbatim}
     */
    private function product(Document $project, string $host, array $schemaless): array
    {
        $this->prepare($host, audit: false);

        $documents = \in_array($host, $schemaless, true);

        return [
            $this->handles->source($project, $host, schemaless: $documents),
            $this->handles->destination($project, $host, Factory::projectNamespace(), schemaless: $documents),
        ];
    }

    /**
     * @return list<array{source: string, destination: string}> junctions last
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
     * @return list<string>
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
     * @param list<string> $hosts only databases whose legacy DSN names one of these hosts
     */
    private function rewrite(Verbatim $destination, array $hosts): void
    {
        foreach ($this->rows($destination, self::DATABASES) as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value === '' || self::shared($value) || !\in_array(self::dsn($value)->getHost(), $hosts, true)) {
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
     * Product hosts go first and the main `_metadata` last, so a surviving main
     * `_{sequence}__metadata` marks a drop that has yet to finish.
     *
     * @throws Unverified when a platform pointer still names a dedicated sequence
     */
    private function retire(Document $project): void
    {
        $dsn = self::dsn((string) $project->getAttribute(self::DATABASE, ''));
        $host = $dsn->getHost();
        $source = $this->handles->source($project, $host);
        $destination = $this->handles->destination($project, $host, $dsn->getParam(self::NAMESPACE, ''));
        $databases = $this->rows($destination, self::DATABASES);

        if (self::live($project, $databases)) {
            Console::warning("Project {$project->getId()}: namespace " . self::legacy($project) . ' is a shared-tables namespace, not a legacy one, so nothing was dropped');

            return;
        }

        $main = $this->holds($source);

        if ($main) {
            $this->repoint->run($this->dbForPlatform, $destination, $project);

            $issues = $this->repoint->verify($this->dbForPlatform, $destination, $project);

            if ($issues !== []) {
                throw new Unverified($project->getId(), $issues);
            }

            if ($this->executions !== null && $this->executions->isEnabled()) {
                $this->executionRepoint->run($this->executions, $source, $destination, $project);
            }

            $this->forget($destination);
        }

        $legacy = $this->hosts($databases, $host, legacy: true);
        $dropped = 0;

        foreach (\array_diff($this->hosts($databases, $host, legacy: false), $legacy) as $product) {
            $dropped += $this->drop->run($this->handles->source($project, $product));
        }

        if ($main) {
            $dropped += $this->drop->run($source);
        }

        if ($dropped > 0) {
            Console::info("Project {$project->getId()}: dropped {$dropped} dedicated table(s)");
        }
    }

    /**
     * @throws \RuntimeException
     */
    private function guard(Document $project): void
    {
        if (self::legacy($project) === Factory::projectNamespace()) {
            throw new \RuntimeException("Project {$project->getId()} cannot be relocated: its dedicated namespace " . self::legacy($project) . ' is the shared namespace _APP_DATABASE_SHARED_NAMESPACE names. Set _APP_DATABASE_SHARED_NAMESPACE to a namespace no project uses and run migrate again.');
        }
    }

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

    private function prepare(string $host, bool $audit): void
    {
        if (isset($this->ready[$host])) {
            return;
        }

        $this->bootstrap->run($this->handles->setup($host, Factory::projectNamespace()), audit: $audit);
        $this->ready[$host] = true;
    }

    /**
     * The hosts other than $main the documentsdb and vectorsdb databases among $databases
     * live on; with $legacy only those whose DSN still names dedicated tables.
     *
     * @param list<Document> $databases
     * @return list<string>
     */
    private function hosts(array $databases, string $main, bool $legacy): array
    {
        $hosts = [];

        foreach ($databases as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value === '' || !\in_array($row->getAttribute(self::TYPE), self::PRODUCTS, true)) {
                continue;
            }

            if ($legacy && self::shared($value)) {
                continue;
            }

            $host = self::dsn($value)->getHost();

            if ($host !== $main) {
                $hosts[$host] = true;
            }
        }

        return \array_map(\strval(...), \array_keys($hosts));
    }

    /**
     * @param list<Document> $databases
     * @return list<string>
     */
    private function schemaless(array $databases): array
    {
        $hosts = [];

        foreach ($databases as $row) {
            $value = (string) $row->getAttribute(self::DATABASE, '');

            if ($value !== '' && $row->getAttribute(self::TYPE) === DATABASE_TYPE_DOCUMENTSDB) {
                $hosts[self::dsn($value)->getHost()] = true;
            }
        }

        return \array_map(\strval(...), \array_keys($hosts));
    }

    /**
     * @param list<string> $discrepancies
     */
    private function warn(Document $project, array $discrepancies): void
    {
        foreach ($discrepancies as $discrepancy) {
            Console::warning("Project {$project->getId()}: {$discrepancy}");
        }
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

            try {
                $page = \array_values($database->getAuthorization()->skip(
                    static fn (): array => Copy::withoutSubqueries(
                        $database,
                        $collection,
                        static fn (): array => $database->find($collection, $queries),
                    ),
                ));
            } catch (NotFound) {
                return [];
            }

            \array_push($rows, ...$page);
            $last = $page === [] ? null : $page[\array_key_last($page)];
        } while (\count($page) === self::PAGE);

        return $rows;
    }

    private static function legacy(Document $project): string
    {
        return '_' . $project->getSequence();
    }

    private static function shared(string $value): bool
    {
        return self::dsn($value)->getScheme() === Factory::SCHEME;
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
