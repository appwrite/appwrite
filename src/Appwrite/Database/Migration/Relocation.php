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

    private const array CLAIMED = [
        CollectionKind::Database,
        CollectionKind::Collection,
        CollectionKind::Bucket,
    ];

    private const string DATABASE_PREFIX = 'database_';

    private const string COLLECTION_INFIX = '_collection_';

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
        $occupied = $this->occupied($databases);

        $this->restart($project, $source, $destination, $host, $databases, $hosts, $schemaless, $occupied);

        $main = new ProjectScope($source, $destination, $this->system);
        $pairs = $main->pairs(self::CARRIED);

        $this->claim($project, $this->conflicts($this->occupancy($destination, $host, $schemaless, $occupied), $pairs));

        $this->build($source, $destination, $main, $structure, $pairs);
        $pairs = [...$pairs, ...$main->pairs([CollectionKind::Junction])];
        $rows = $this->fill($source, $destination, $main, $pairs);

        $transfers = [
            ...$this->moves($project, $databases, $schemaless, $occupied, $main->resolver()),
            ...$this->plan($project, $hosts, $schemaless, $occupied, $main->resolver()),
        ];

        $this->claim($project, $this->collisions($transfers));

        $products = $this->transfer($transfers, $structure);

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
     * @param list<Document> $databases
     * @param list<string> $hosts
     * @param list<string> $schemaless
     * @param array<string, list<string>> $occupied
     */
    private function restart(Document $project, Database $source, Verbatim $destination, string $host, array $databases, array $hosts, array $schemaless, array $occupied): void
    {
        if ($this->rows($destination, self::DATABASES) !== []) {
            $parents = (new ProjectScope($source, $destination, $this->system))->resolver();

            $this->clear($project, $hosts, $schemaless, $occupied, $parents, $this->moves($project, $databases, $schemaless, $occupied, $parents));
        }

        $this->purge->run($destination, (string) $project->getSequence(), $occupied[self::location($host, Factory::projectNamespace())] ?? []);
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
        $occupied = $this->occupied($databases);
        $structure = new Structure();

        $this->clear($project, $hosts, $schemaless, $occupied, $parents);

        $transfers = $this->plan($project, $hosts, $schemaless, $occupied, $parents);

        $this->claim($project, $this->collisions($transfers));

        $products = $this->transfer($transfers, $structure);

        $this->warn($project, [...$products['discrepancies'], ...$structure->discrepancies()]);

        if ($products['issues'] !== []) {
            throw new Unverified($project->getId(), $products['issues']);
        }

        $this->rewrite($destination, $hosts);
        $this->forget($destination);

        Console::info("Project {$project->getId()}: copied {$products['rows']} product database row(s) onto the shared tables and verified them");
    }

    /**
     * A database a dedicated project already serves from shared tables keeps them named after
     * its dedicated sequence, which its shared `databases` row no longer has.
     *
     * @param list<Document> $databases
     * @param list<string> $schemaless
     * @param array<string, list<string>> $occupied
     * @return list<Transfer>
     */
    private function moves(Document $project, array $databases, array $schemaless, array $occupied, Resolver $parents): array
    {
        $moves = [];

        foreach ($databases as $row) {
            if (!self::served($row)) {
                continue;
            }

            $sequence = (string) $row->getSequence();

            try {
                $target = $parents->destination(self::DATABASES, $sequence);
            } catch (Vanished) {
                continue;
            }

            if ($target === $sequence) {
                continue;
            }

            $dsn = self::dsn((string) $row->getAttribute(self::DATABASE, ''));
            $host = $dsn->getHost();
            $handle = $this->handles->destination($project, $host, $dsn->getParam(self::NAMESPACE, ''), schemaless: \in_array($host, $schemaless, true));
            $occupancy = $this->occupancy($handle, $host, $schemaless, $occupied);
            $from = self::prefix($sequence);
            $names = [];

            foreach ($occupancy->owned() as $table) {
                if (\str_starts_with($table, $from)) {
                    $names[$table] = self::prefix($target) . \substr($table, \strlen($from));
                }
            }

            if ($names === []) {
                continue;
            }

            $pairs = [];
            foreach ($names as $source => $destination) {
                $pairs[] = ['source' => (string) $source, 'destination' => $destination];
            }

            $moves[] = new Transfer($host, $handle, $handle, new Rename($names), $pairs, $occupancy);
        }

        return $moves;
    }

    /**
     * @param list<string> $hosts
     * @param list<string> $schemaless the hosts among $hosts that serve documentsdb databases
     * @param array<string, list<string>> $occupied
     * @return list<Transfer>
     */
    private function plan(Document $project, array $hosts, array $schemaless, array $occupied, Resolver $parents): array
    {
        $transfers = [];

        foreach ($hosts as $host) {
            [$source, $destination] = $this->product($project, $host, $schemaless);

            if (!$this->holds($source)) {
                continue;
            }

            $scope = new ProjectScope($source, $destination, $this->system, $parents);

            $transfers[] = new Transfer($host, $source, $destination, $scope, $scope->pairs(self::CARRIED), $this->occupancy($destination, $host, $schemaless, $occupied));
        }

        return $transfers;
    }

    /**
     * @param list<Transfer> $transfers
     * @return array{rows: int, issues: list<string>, discrepancies: list<string>}
     */
    private function transfer(array $transfers, Structure $structure): array
    {
        $rows = 0;
        $issues = [];
        $discrepancies = [];

        foreach ($transfers as $transfer) {
            $this->build($transfer->source, $transfer->destination, $transfer->scope, $structure, $transfer->pairs);

            $pairs = [
                ...$transfer->pairs,
                ...($transfer->scope instanceof ProjectScope ? $transfer->scope->pairs([CollectionKind::Junction]) : []),
            ];

            $rows += $this->fill($transfer->source, $transfer->destination, $transfer->scope, $pairs);

            foreach ($this->verifier->verify($transfer->source, $transfer->destination, $pairs, $transfer->scope, false) as $issue) {
                $issues[] = "{$transfer->host}: {$issue}";
            }

            foreach ($transfer->scope->discrepancies() as $discrepancy) {
                $discrepancies[] = "{$transfer->host}: {$discrepancy}";
            }
        }

        return ['rows' => $rows, 'issues' => $issues, 'discrepancies' => $discrepancies];
    }

    /**
     * @param list<Transfer> $transfers
     * @return list<string>
     */
    private function collisions(array $transfers): array
    {
        $collisions = [];

        foreach ($transfers as $transfer) {
            foreach ($this->conflicts($transfer->occupancy, $transfer->pairs) as $conflict) {
                $collisions[] = "{$transfer->host}: {$conflict}";
            }
        }

        return $collisions;
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     * @return list<string>
     */
    private function conflicts(Occupancy $occupancy, array $pairs): array
    {
        $tables = [];

        foreach ($pairs as $pair) {
            if (\in_array($this->kind($pair['destination']), self::CLAIMED, true)) {
                $tables[] = $pair['destination'];
            }
        }

        return $occupancy->conflicts($tables);
    }

    /**
     * @param list<string> $conflicts
     *
     * @throws Unverified
     */
    private function claim(Document $project, array $conflicts): void
    {
        if ($conflicts !== []) {
            throw new Unverified($project->getId(), $conflicts);
        }
    }

    /**
     * Drops only the tables a copy writes, never every table the tenant owns on a product
     * host: the tenant may keep live databases there.
     *
     * @param list<string> $hosts
     * @param list<string> $schemaless
     * @param array<string, list<string>> $occupied
     * @param Resolver $parents names the destination databases an earlier attempt copied
     * @param list<Transfer> $moves
     */
    private function clear(Document $project, array $hosts, array $schemaless, array $occupied, Resolver $parents, array $moves = []): void
    {
        foreach ($moves as $move) {
            foreach ($move->pairs as $pair) {
                $move->occupancy->release($pair['destination']);
            }
        }

        foreach ($hosts as $host) {
            [$source, $destination] = $this->product($project, $host, $schemaless);

            if (!$this->holds($source)) {
                continue;
            }

            $occupancy = $this->occupancy($destination, $host, $schemaless, $occupied);

            foreach (\array_reverse((new ProjectScope($source, $destination, $this->system, $parents))->pairs([CollectionKind::Collection, CollectionKind::Junction])) as $pair) {
                $occupancy->release($pair['destination']);
            }
        }
    }

    /**
     * @param list<string> $schemaless
     * @param array<string, list<string>> $occupied
     */
    private function occupancy(Verbatim $tenant, string $host, array $schemaless, array $occupied): Occupancy
    {
        $namespace = $tenant->getNamespace();

        return new Occupancy(
            $tenant,
            $this->handles->raw($host, $namespace, schemaless: \in_array($host, $schemaless, true)),
            $occupied[self::location($host, $namespace)] ?? [],
        );
    }

    /**
     * The name prefixes of the databases among $databases already served from shared tables,
     * by the host and namespace that serve them.
     *
     * @param list<Document> $databases
     * @return array<string, list<string>>
     */
    private function occupied(array $databases): array
    {
        $occupied = [];

        foreach ($databases as $row) {
            if (!self::served($row)) {
                continue;
            }

            $dsn = self::dsn((string) $row->getAttribute(self::DATABASE, ''));
            $occupied[self::location($dsn->getHost(), $dsn->getParam(self::NAMESPACE, ''))][] = self::DATABASE_PREFIX . $row->getSequence() . '_';
        }

        return $occupied;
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
     * @param list<array{source: string, destination: string}> $pairs
     */
    private function build(Database $source, Verbatim $destination, Scope $scope, Structure $structure, array $pairs): void
    {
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
    }

    /**
     * @param list<array{source: string, destination: string}> $pairs
     */
    private function fill(Database $source, Verbatim $destination, Scope $scope, array $pairs): int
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

            $this->abandon($project, $source, $destination);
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
     * Drops the tables a moved database was served from before the flip. The dedicated
     * `databases` rows are the only record of its old sequence, so this runs before they go.
     */
    private function abandon(Document $project, Database $source, Verbatim $destination): void
    {
        $current = [];
        foreach ($this->rows($destination, self::DATABASES) as $row) {
            $current[$row->getId()] = (string) $row->getSequence();
        }

        foreach ($this->rows($source, self::DATABASES) as $row) {
            $sequence = (string) $row->getSequence();

            if (!self::served($row) || ($current[$row->getId()] ?? $sequence) === $sequence) {
                continue;
            }

            $dsn = self::dsn((string) $row->getAttribute(self::DATABASE, ''));
            $host = $dsn->getHost();
            $schemaless = $this->schemaless([$row]);
            $handle = $this->handles->destination($project, $host, $dsn->getParam(self::NAMESPACE, ''), schemaless: $schemaless !== []);
            $occupancy = $this->occupancy($handle, $host, $schemaless, []);
            $kept = \array_map(
                static fn (Document $table): string => self::prefix($sequence) . $table->getSequence(),
                $this->rows($destination, self::DATABASE_PREFIX . $sequence),
            );

            foreach ($occupancy->owned() as $table) {
                if (\str_starts_with($table, self::prefix($sequence)) && !\in_array($table, $kept, true)) {
                    $occupancy->release($table);
                }
            }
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

    private static function served(Document $row): bool
    {
        $value = (string) $row->getAttribute(self::DATABASE, '');

        return $value !== '' && self::shared($value);
    }

    private static function location(string $host, string $namespace): string
    {
        return $host . '/' . $namespace;
    }

    private static function prefix(string $sequence): string
    {
        return self::DATABASE_PREFIX . $sequence . self::COLLECTION_INFIX;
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
