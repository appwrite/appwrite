<?php

namespace Appwrite\ClickHouse;

use Psr\Http\Client\ClientInterface;
use Throwable;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Order as OrderException;
use Utopia\Database\Query;
use Utopia\DSN\DSN;
use Utopia\Psr7\Method;
use Utopia\Psr7\Request\Factory as RequestFactory;
use Utopia\Query\Builder\ClickHouse as ClickHouseBuilder;
use Utopia\Query\Builder\ClickHouse\Format;
use Utopia\Query\Builder\Statement;
use Utopia\Query\Method as QueryMethod;

/**
 * Append-only ClickHouse persistence for one kind of project document, such
 * as executions.
 *
 * Rows are immutable snapshots of a document. ReplacingMergeTree and the
 * version column make updates and deletes append-only, and reads resolve the
 * latest snapshot at query time instead of waiting for background merges:
 * lists and counts read the table with FINAL, a single document and the bulk
 * deletes with argMax.
 *
 * Every table has the same frame: the project, the document's id, timestamps,
 * sequence and permissions first, the whole document, its expiry, a tombstone
 * flag and the version last. A store adds the columns its queries filter and
 * order on in between, and maps a document to them.
 */
abstract class Store
{
    private const int READY_TTL_SECONDS = 15;

    private const int VERSION_SHIFT = 60;

    private const int VERSION_DELETE_RANK = 7;

    /** Documents one tombstone insert resolves and writes. */
    private const int DELETE_BATCH = 1_000;

    /** The expiry of a row written without a retention, the latest DateTime64 holds. */
    private const string NEVER = '2299-12-31 23:59:59';

    private const array HEAD = [
        'projectId' => 'String',
        'id' => 'String',
        'createdAt' => 'String',
        'updatedAt' => 'String',
        'sequence' => 'UInt64',
        'permissions' => 'Array(String)',
        'readRoles' => 'Array(String)',
    ];

    private const array TAIL = [
        'document' => 'String CODEC(ZSTD(3))',
        'expiresAt' => 'DateTime64(6)',
        'deleted' => 'UInt8',
        'version' => 'UInt64',
    ];

    private const array QUERY_COLUMNS = [
        '$id' => ['id', 'String'],
        '$createdAt' => ['createdAt', 'DateTime'],
        '$updatedAt' => ['updatedAt', 'DateTime'],
        '$sequence' => ['sequence', 'UInt64'],
    ];

    private readonly RequestFactory $requestFactory;

    private ?string $host = null;

    private int $port = 8123;

    private string $database = 'default';

    private string $username = 'default';

    private string $password = '';

    private bool $secure = false;

    private bool $ready = false;

    private float $checkedAt = 0.0;

    /** @var array<int, int> */
    private array $lastVersions = [];

    /**
     * @param int $retention Seconds a snapshot is kept from its creation, and
     *                       a tombstone from its deletion. 0 keeps them forever.
     */
    public function __construct(
        private readonly string $dsn,
        private readonly ?ClientInterface $client,
        private readonly int $retention = 1_209_600,
    ) {
        $this->requestFactory = new RequestFactory();
    }

    /** The table name. */
    abstract protected function name(): string;

    /** What one document is, for error messages: `execution`. */
    abstract protected function noun(): string;

    /**
     * The store's own columns and their ClickHouse types, in table order.
     *
     * @return array<string, string>
     */
    abstract protected function schema(): array;

    /**
     * The sorting key. It must identify one document: FINAL keeps one row
     * per key, so every column in it must be immutable for a document.
     *
     * @return list<string>
     */
    abstract protected function key(): array;

    /**
     * Query attributes the store filters and orders on, beyond `$id`,
     * `$createdAt`, `$updatedAt` and `$sequence`: the column and its query
     * parameter type (`String`, `Int32`, `UInt8`, `UInt64`, `Float64`,
     * `DateTime`, or `Array(String)` for the contains and exists methods,
     * never for an order).
     *
     * @return array<string, array{0: string, 1: string}>
     */
    abstract protected function attributes(): array;

    /**
     * The values of the store's own columns for a document.
     *
     * @return array<string, mixed>
     */
    abstract protected function row(Document $document): array;

    /**
     * The version rank of a live snapshot, from 1 to 6: a snapshot with a
     * higher rank wins over one written later with a lower rank, and a
     * tombstone wins over both.
     */
    abstract protected function rank(Document $document): int;

    /** The PARTITION BY expression, or empty for none. */
    protected function partition(): string
    {
        return '';
    }

    /**
     * Document attributes stored and returned as ISO 8601.
     *
     * @return list<string>
     */
    protected function dates(): array
    {
        return ['$createdAt', '$updatedAt'];
    }

    public function setup(): void
    {
        $this->connect();
        $database = $this->identifier($this->database);
        $table = $this->table();

        $columns = [];
        foreach ([...self::HEAD, ...$this->schema(), ...self::TAIL] as $column => $type) {
            $columns[] = "{$column} {$type}";
        }
        $columns = \implode(",\n", $columns);
        $partition = $this->partition() === '' ? '' : 'PARTITION BY ' . $this->partition();
        $key = \implode(', ', $this->key());

        $this->query("CREATE DATABASE IF NOT EXISTS {$database}");
        $engine = $this->replicated() ? 'ReplicatedReplacingMergeTree' : 'ReplacingMergeTree';
        $this->query(<<<SQL
            CREATE TABLE IF NOT EXISTS {$table} (
                {$columns}
            )
            ENGINE = {$engine}(version)
            {$partition}
            ORDER BY ({$key})
            SQL);

        // A table created before a column joined the schema gets it, and
        // expiresAt a default for the rows it already holds.
        $retention = \max(0, $this->retention);
        $never = self::NEVER;
        $default = $retention > 0 ? "parseDateTime64BestEffort(createdAt) + INTERVAL {$retention} SECOND" : "toDateTime64('{$never}', 6)";
        $additions = [];
        $previous = \array_key_last(self::HEAD);
        foreach ($this->schema() as $column => $type) {
            $additions[] = "ADD COLUMN IF NOT EXISTS {$column} {$type} AFTER {$previous}";
            $previous = $column;
        }
        $additions[] = "ADD COLUMN IF NOT EXISTS expiresAt DateTime64(6) DEFAULT {$default} AFTER document";
        $this->query("ALTER TABLE {$table}\n" . \implode(",\n", $additions));
        if ($retention > 0) {
            // Rows written without a retention expire as if written with this one, tombstones a retention later so they outlive what they hide.
            $this->query(<<<SQL
                ALTER TABLE {$table}
                MODIFY TTL if(expiresAt = toDateTime64('{$never}', 6), parseDateTime64BestEffort(createdAt) + toIntervalSecond({$retention} * (1 + deleted)), expiresAt) DELETE
                SQL);
        } elseif ($this->hasTtl()) {
            $this->query("ALTER TABLE {$table} REMOVE TTL");
        }

        $this->ready = true;
        $this->checkedAt = \microtime(true);
    }

    /** @return array<string, mixed> */
    public function healthCheck(): array
    {
        try {
            $rows = $this->rows($this->query(
                'SELECT count() AS tables FROM system.tables WHERE database = {database:String} AND name = {table:String} FORMAT JSON',
                [
                    'database' => $this->database(),
                    'table' => $this->name(),
                ]
            ));
            $ready = (int) ($rows[0]['tables'] ?? 0) === 1;
            if ($ready) {
                // Every column a snapshot writes, so a table missing one of a subclass's is not reported ready.
                $columns = \implode(', ', $this->columns());
                $this->query("SELECT {$columns} FROM " . $this->table() . ' LIMIT 0 FORMAT JSON');
            }

            return [
                'healthy' => true,
                'schemaReady' => $ready,
                'database' => $this->database,
            ];
        } catch (Throwable $th) {
            return [
                'healthy' => false,
                'schemaReady' => false,
                'error' => $th->getMessage(),
            ];
        }
    }

    public function isReady(): bool
    {
        if ($this->ready && (\microtime(true) - $this->checkedAt) < self::READY_TTL_SECONDS) {
            return true;
        }

        $this->ready = ($this->healthCheck()['schemaReady'] ?? false) === true;
        $this->checkedAt = \microtime(true);

        return $this->ready;
    }

    /**
     * Writes a new snapshot of each document, versioned by its rank.
     *
     * @param array<Document> $documents
     */
    public function upsertMany(string $projectId, array $documents): void
    {
        $this->writeSnapshots($projectId, $documents);
    }

    public function delete(string $projectId, Document $document): void
    {
        $this->insert([$this->snapshot($projectId, $document, true)]);
    }

    public function deleteProject(string $projectId): void
    {
        $this->deleteWhere($projectId);
    }

    /**
     * @param list<string>|null $roles Null skips document authorization.
     */
    public function get(string $projectId, string $id, ?array $roles = null): Document
    {
        $params = [
            'projectId' => $projectId,
            'id' => $id,
        ];
        $permission = $this->permissionSql($roles, $params);
        $latest = $this->latestSql('source.projectId = {projectId:String} AND source.id = {id:String}');
        $builder = $this->builder()
            ->from('__latest__')
            ->select(['document'])
            ->whereRaw("deleted = 0{$permission}")
            ->limit(1);
        $rows = $this->rows($this->select($builder->build(), "({$latest})", $params));

        return $this->document($rows[0]['document'] ?? null);
    }

    /**
     * @param array<Query> $queries
     * @param list<string>|null $roles Null skips document authorization.
     * @return array<Document>
     */
    public function find(string $projectId, array $queries, ?array $roles = null): array
    {
        $params = ['projectId' => $projectId];
        [$filters, $order, $limit, $offset, $cursor] = $this->compileQueries($queries, $params);
        $permission = $this->permissionSql($roles, $params);
        if ($permission !== '') {
            $filters[] = \substr($permission, 5);
        }

        // The order first: it refuses the array columns a cursor cannot compare.
        $before = $cursor?->getMethod() === QueryMethod::CursorBefore;
        $orderSql = $this->orderSql($order, $before);

        if ($cursor instanceof Query) {
            $cursorSql = $this->cursorSql($cursor, $order, $params);
            if ($cursorSql !== '') {
                $filters[] = $cursorSql;
            }
        }
        $builder = $this->builder()
            ->from('__latest__')
            ->select(['document'])
            ->whereRaw(\implode(' AND ', ['projectId = {projectId:String}', ...$filters]))
            ->orderByRaw(\substr($orderSql, 9))
            ->limit($limit)
            ->offset($offset);
        $response = $this->select($builder->build(), $this->latestTable(), $params);

        $documents = [];
        foreach ($this->rows($response) as $row) {
            $document = $this->document($row['document'] ?? null);
            if (!$document->isEmpty()) {
                $documents[] = $document;
            }
        }

        if ($before) {
            $documents = \array_reverse($documents);
        }

        return $documents;
    }

    /**
     * @param array<Query> $queries
     * @param list<string>|null $roles Null skips document authorization.
     */
    public function count(string $projectId, array $queries, int $max, ?array $roles = null): int
    {
        $params = ['projectId' => $projectId, 'max' => $max];
        [$filters] = $this->compileQueries($queries, $params);
        $permission = $this->permissionSql($roles, $params);
        if ($permission !== '') {
            $filters[] = \substr($permission, 5);
        }

        $builder = $this->builder()
            ->from('__latest__')
            ->selectRaw('least(count(), {max:UInt64}) AS total')
            ->whereRaw(\implode(' AND ', ['projectId = {projectId:String}', ...$filters]));
        $rows = $this->rows($this->select($builder->build(), $this->latestTable(), $params));

        return (int) ($rows[0]['total'] ?? 0);
    }

    /**
     * Writes a new snapshot of each document.
     *
     * By default the insert bypasses ClickHouse's async insert buffer, so the
     * snapshot is readable once this returns. With $async the server buffers
     * it and writes the snapshots of every writer together, and this returns
     * as soon as the snapshot is buffered: it is readable once the buffer is
     * flushed, and a failure to flush is not reported here.
     *
     * @param array<Document> $documents
     * @param int|null $retention Seconds to keep the snapshots from their
     *                            creation, instead of the store's retention.
     *                            At most the store's, which tombstones keep,
     *                            so a deleted document never outlives its
     *                            tombstone. Every snapshot of a document needs
     *                            the same one, or an older one outlives it.
     */
    protected function writeSnapshots(string $projectId, array $documents, bool $async = false, ?int $retention = null): void
    {
        if ($retention !== null && ($this->retention <= 0 || $retention > $this->retention)) {
            throw new \InvalidArgumentException("A {$this->noun()} retention of {$retention} seconds needs a store retention at least as long, not {$this->retention}");
        }

        if ($documents === []) {
            return;
        }

        $this->insert(\array_map(fn (Document $document) => $this->snapshot($projectId, $document, false, $retention), $documents), $async);
    }

    /**
     * Tombstones every live document of a project, narrowed to the columns
     * in $equal and to those created before $createdBefore.
     *
     * @param array<string, string> $equal String columns and their values.
     */
    protected function deleteWhere(string $projectId, array $equal = [], ?string $createdBefore = null): void
    {
        $params = ['projectId' => $projectId];
        $conditions = ['source.projectId = {projectId:String}'];
        foreach ($equal as $column => $value) {
            $params[$column] = $value;
            $conditions[] = "source.{$column} = {{$column}:String}";
        }
        if ($createdBefore !== null) {
            $params['createdBefore'] = $this->date($createdBefore);
            $conditions[] = 'source.createdAt < {createdBefore:String}';
        }

        // Most documents in the window were tombstoned by an earlier run, and
        // their tombstones stay until the TTL drops them. Resolving the latest
        // snapshot reads every column, the document included, so pick the
        // documents still live from the id, version and deleted columns
        // first and resolve snapshots only for those.
        //
        // They are tombstoned in id ranges of DELETE_BATCH documents. One
        // insert for all of them carries every document through the
        // aggregation, and a large backlog does not fit in the query memory
        // limit. The range boundaries come from one aggregation of the live
        // ids, so the cost stays linear in the backlog: looking up each next
        // batch would aggregate every remaining id once per batch.
        $where = \implode(' AND ', $conditions);
        $columns = \implode(', ', \array_filter(
            $this->columns(),
            fn (string $column) => !\in_array($column, ['expiresAt', 'deleted', 'version'], true)
        ));
        $deleteVersionBase = $this->versionBase(self::VERSION_DELETE_RANK);
        $expiresAt = $this->retention > 0 ? "now64(6) + INTERVAL {$this->retention} SECOND" : "toDateTime64('" . self::NEVER . "', 6)";
        $batch = self::DELETE_BATCH;

        $boundaries = $this->rows($this->query(
            'SELECT id FROM (SELECT id, row_number() OVER (ORDER BY id) AS position, count() OVER () AS total FROM ('
                . $this->liveSql($where)
                . ")) WHERE position % {$batch} = 0 OR position = total ORDER BY id FORMAT JSON",
            $params,
        ));

        $params['after'] = '';
        foreach ($boundaries as $boundary) {
            $params['last'] = (string) ($boundary['id'] ?? '');
            $range = "{$where} AND source.id > {after:String} AND source.id <= {last:String}";
            $latest = $this->latestSql("{$range} AND source.id IN (" . $this->liveSql($range) . ')');
            $this->query(<<<SQL
                INSERT INTO {$this->table()} ({$columns}, expiresAt, deleted, version)
                SELECT {$columns}, {$expiresAt}, 1, toUInt64({$deleteVersionBase}) + toUInt64(toUnixTimestamp64Micro(now64(6)))
                FROM ({$latest})
                WHERE deleted = 0
                SQL, $params);

            $params['after'] = $params['last'];
        }
    }

    /** The table, qualified with its database. */
    protected function table(): string
    {
        return $this->identifier($this->database()) . '.' . $this->identifier($this->name());
    }

    /** @param array<string, mixed> $params */
    protected function query(string $sql, array $params = []): string
    {
        $this->connect();
        $parts = ['query' => $sql];
        foreach ($params as $key => $value) {
            $parts['param_' . $key] = (string) $value;
        }
        $request = $this->requestFactory->multipart(Method::POST, $this->url(), $parts, $this->headers());

        try {
            $response = $this->client()->sendRequest($request);
        } catch (Throwable $th) {
            throw new \RuntimeException("ClickHouse {$this->noun()} query failed: " . $th->getMessage(), previous: $th);
        }

        $body = (string) $response->getBody();
        if ($response->getStatusCode() !== 200) {
            throw new \RuntimeException("ClickHouse {$this->noun()} query failed with HTTP " . $response->getStatusCode() . ': ' . $body);
        }

        return $body;
    }

    /** @return list<array<string, mixed>> */
    protected function rows(string $response): array
    {
        $data = \json_decode($response, true);
        return \is_array($data) && \is_array($data['data'] ?? null) ? $data['data'] : [];
    }

    /** @return list<string> */
    private function columns(): array
    {
        return [...\array_keys(self::HEAD), ...\array_keys($this->schema()), ...\array_keys(self::TAIL)];
    }

    /** @return array<string, mixed> */
    private function snapshot(string $projectId, Document $document, bool $deleted, ?int $retention = null): array
    {
        $createdAt = $document->getCreatedAt();
        if ($createdAt === null || $createdAt === '') {
            $createdAt = DateTime::now();
            $document->setAttribute('$createdAt', $createdAt);
        }

        $updatedAt = $document->getUpdatedAt();
        if ($updatedAt === null || $updatedAt === '') {
            $updatedAt = $createdAt;
            $document->setAttribute('$updatedAt', $updatedAt);
        }

        $sequence = (int) $document->getSequence();
        if ($sequence <= 0) {
            $sequence = $this->sequenceFromCreatedAt($createdAt);
            $document->setAttribute('$sequence', $sequence);
        }

        $this->publicTimestamps($document);

        $permissions = \array_values($document->getPermissions());

        $readRoles = [];
        foreach ($permissions as $permission) {
            if (\strlen($permission) > 8 && \str_starts_with($permission, 'read("') && \str_ends_with($permission, '")')) {
                $readRoles[] = \substr($permission, 6, -2);
            }
        }

        return [
            'projectId' => $projectId,
            'id' => $document->getId(),
            'createdAt' => $this->date($createdAt),
            'updatedAt' => $this->date($updatedAt),
            'sequence' => $sequence,
            'permissions' => $permissions,
            'readRoles' => \array_values(\array_unique($readRoles)),
            ...$this->row($document),
            'document' => \json_encode($document->getArrayCopy(), JSON_THROW_ON_ERROR),
            'expiresAt' => $this->expiresAt($createdAt, $deleted, $retention ?? $this->retention),
            'deleted' => $deleted ? 1 : 0,
            'version' => $this->nextVersion($deleted ? self::VERSION_DELETE_RANK : $this->rank($document)),
        ];
    }

    /** @param array<array<string, mixed>> $rows */
    private function insert(array $rows, bool $async = false): void
    {
        $statement = (new ClickHouseBuilder())
            ->from($this->database() . '.' . $this->name())
            ->bulkInsert(Format::JSONEachRow, $rows, $this->columns());
        $settings = $async
            ? ['async_insert' => 1, 'wait_for_async_insert' => 0]
            : ['async_insert' => 0];
        $url = $this->url() . '?' . \http_build_query(['query' => $statement->query, ...$settings]);
        $request = $this->requestFactory->body(Method::POST, $url, $statement->body, 'application/x-ndjson', $this->headers());

        try {
            $response = $this->client()->sendRequest($request);
        } catch (Throwable $th) {
            throw new \RuntimeException("ClickHouse {$this->noun()} insert failed: " . $th->getMessage(), previous: $th);
        }

        if ($response->getStatusCode() !== 200) {
            throw new \RuntimeException("ClickHouse {$this->noun()} insert failed with HTTP " . $response->getStatusCode() . ': ' . (string) $response->getBody());
        }
    }

    /**
     * The ids of the documents matching $where whose latest version is not a
     * tombstone, read from the id, version and deleted columns alone.
     */
    private function liveSql(string $where): string
    {
        return 'SELECT source.id AS id FROM ' . $this->table()
            . " AS source WHERE {$where} GROUP BY source.id"
            . ' HAVING argMax(source.deleted, source.version) = 0';
    }

    private function latestSql(string $where): string
    {
        $columns = [];
        foreach ($this->columns() as $column) {
            if (\in_array($column, ['projectId', 'id'], true)) {
                $columns[] = "source.{$column} AS {$column}";
                continue;
            }
            if ($column === 'version') {
                continue;
            }
            $columns[] = "argMax(source.{$column}, source.version) AS {$column}";
        }

        return 'SELECT ' . \implode(', ', $columns)
            . ' FROM ' . $this->table()
            . " AS source WHERE {$where} GROUP BY source.projectId, source.id";
    }

    /**
     * The table as lists and counts read it: FINAL keeps each sorting key's
     * highest version, so every filter, the order and the limit apply to the
     * latest snapshot, the same row argMax(…, version) per id resolves.
     *
     * Filters on the sorting key prefix narrow the read through the primary
     * index; filters on other columns run after FINAL (ClickHouse moves only
     * sorting-key conditions ahead of it). An `ORDER BY … LIMIT` on top reads
     * the wide `document` column for the returned rows alone, instead of
     * carrying every version's document through an aggregation.
     */
    private function latestTable(): string
    {
        return $this->table() . ' FINAL';
    }

    /**
     * @param array<Query> $queries
     * @param array<string, mixed> $params
     * @return array{0: list<string>, 1: list<Query>, 2: int, 3: int, 4: ?Query}
     */
    private function compileQueries(array $queries, array &$params): array
    {
        $filters = ['deleted = 0'];
        $order = [];
        $limit = 25;
        $offset = 0;
        $cursor = null;

        foreach ($queries as $query) {
            match ($query->getMethod()) {
                QueryMethod::OrderAsc, QueryMethod::OrderDesc, QueryMethod::OrderRandom => $order[] = $query,
                QueryMethod::Limit => $limit = \max(1, (int) $query->getValue(25)),
                QueryMethod::Offset => $offset = \max(0, (int) $query->getValue(0)),
                QueryMethod::CursorAfter, QueryMethod::CursorBefore => $cursor = $query,
                QueryMethod::Select => null,
                default => $filters[] = $this->filterSql($query, $params),
            };
        }

        if ($order === []) {
            $order[] = Query::orderDesc('$sequence');
        }

        $unique = \array_filter(
            $order,
            fn (Query $query) => \in_array($query->getAttribute(), ['$id', '$sequence'], true)
        ) !== [];
        if (!$unique) {
            $first = $order[0];
            $method = \in_array($first->getAttribute(), ['$createdAt', '$updatedAt'], true)
                ? $first->getMethod()
                : QueryMethod::OrderAsc;
            $order[] = $method === QueryMethod::OrderDesc
                ? Query::orderDesc('$sequence')
                : Query::orderAsc('$sequence');
        }

        $hasId = false;
        foreach ($order as $query) {
            if ($query->getAttribute() === '$id') {
                $hasId = true;
                break;
            }
        }
        if (!$hasId) {
            $last = $order[\array_key_last($order)];
            $order[] = $last->getMethod() === QueryMethod::OrderAsc
                ? Query::orderAsc('$id')
                : Query::orderDesc('$id');
        }

        return [$filters, $order, $limit, $offset, $cursor];
    }

    /** @param array<string, mixed> $params */
    private function filterSql(Query $query, array &$params): string
    {
        $method = $query->getMethod();
        if ($method === QueryMethod::And || $method === QueryMethod::Or) {
            $parts = [];
            foreach ($query->getValues() as $nested) {
                if (!$nested instanceof Query) {
                    throw new \InvalidArgumentException("Invalid nested {$this->noun()} query");
                }
                $parts[] = $this->filterSql($nested, $params);
            }
            if ($parts === []) {
                throw new \InvalidArgumentException("Empty logical {$this->noun()} query");
            }
            return '(' . \implode($method === QueryMethod::And ? ' AND ' : ' OR ', $parts) . ')';
        }
        if ($method === QueryMethod::Exists || $method === QueryMethod::NotExists) {
            $parts = [];
            foreach ($query->getValues() as $attribute) {
                [$column, $type] = $this->column((string) $attribute);
                $parts[] = $this->emptySql($column, $type, $method === QueryMethod::NotExists);
            }
            if ($parts === []) {
                throw new \InvalidArgumentException("Empty {$this->noun()} exists query");
            }

            return '(' . \implode(' AND ', $parts) . ')';
        }

        [$column, $type] = $this->column($query->getAttribute());
        if ($method === QueryMethod::IsNull || $method === QueryMethod::IsNotNull) {
            return $this->emptySql($column, $type, $method === QueryMethod::IsNull);
        }
        if (\str_starts_with($type, 'Array(')) {
            return $this->arraySql($query, $column, \substr($type, 6, -1), $params);
        }

        $values = $query->getValues();
        $parameters = [];
        foreach ($values as $value) {
            $parameters[] = $this->parameter($type, $value, $params);
        }

        return match ($method) {
            QueryMethod::Equal => "{$column} IN (" . \implode(', ', $parameters) . ')',
            QueryMethod::NotEqual => "{$column} NOT IN (" . \implode(', ', $parameters) . ')',
            QueryMethod::LessThan => "{$column} < {$parameters[0]}",
            QueryMethod::LessThanEqual => "{$column} <= {$parameters[0]}",
            QueryMethod::GreaterThan => "{$column} > {$parameters[0]}",
            QueryMethod::GreaterThanEqual => "{$column} >= {$parameters[0]}",
            QueryMethod::Between => "{$column} BETWEEN {$parameters[0]} AND {$parameters[1]}",
            QueryMethod::NotBetween => "{$column} NOT BETWEEN {$parameters[0]} AND {$parameters[1]}",
            QueryMethod::Contains => $this->containsSql($column, $parameters, false),
            QueryMethod::ContainsAny => $this->containsSql($column, $parameters, false),
            QueryMethod::ContainsAll => $this->containsAllSql($column, $parameters),
            QueryMethod::NotContains => $this->containsSql($column, $parameters, true),
            QueryMethod::Search => "positionCaseInsensitive({$column}, {$parameters[0]}) > 0",
            QueryMethod::NotSearch => "positionCaseInsensitive({$column}, {$parameters[0]}) = 0",
            QueryMethod::StartsWith => "startsWith({$column}, {$parameters[0]})",
            QueryMethod::NotStartsWith => "NOT startsWith({$column}, {$parameters[0]})",
            QueryMethod::EndsWith => "endsWith({$column}, {$parameters[0]})",
            QueryMethod::NotEndsWith => "NOT endsWith({$column}, {$parameters[0]})",
            QueryMethod::Regex => "match({$column}, {$parameters[0]})",
            default => throw new \InvalidArgumentException("Unsupported {$this->noun()} query method: {$method->value}"),
        };
    }

    /**
     * A filter on a column holding no value, or with $empty false one holding a value: NULL in a
     * Nullable column, '' in a string or date one, no element in an array. Any other column
     * always holds a value.
     */
    private function emptySql(string $column, string $type, bool $empty): string
    {
        return match (true) {
            \str_starts_with($type, 'Array(') => $empty ? "empty({$column})" : "notEmpty({$column})",
            $this->nullable($column) => $column . ($empty ? ' IS NULL' : ' IS NOT NULL'),
            \in_array($type, ['String', 'DateTime'], true) => $column . ($empty ? " = ''" : " != ''"),
            default => $empty ? '0' : '1',
        };
    }

    /**
     * An array column matches on its elements: contains and containsAny on
     * any of the values, containsAll on every one, notContains on none.
     *
     * @param array<string, mixed> $params
     */
    private function arraySql(Query $query, string $column, string $type, array &$params): string
    {
        $parameters = [];
        foreach ($query->getValues() as $value) {
            $parameters[] = $this->parameter($type, $value, $params);
        }
        $values = '[' . \implode(', ', $parameters) . ']';

        return match ($query->getMethod()) {
            QueryMethod::Contains, QueryMethod::ContainsAny => "hasAny({$column}, {$values})",
            QueryMethod::ContainsAll => "hasAll({$column}, {$values})",
            QueryMethod::NotContains => "NOT hasAny({$column}, {$values})",
            default => throw new \InvalidArgumentException("Unsupported {$this->noun()} query method on {$query->getAttribute()}: {$query->getMethod()->value}"),
        };
    }

    /** @param list<string> $parameters */
    private function containsSql(string $column, array $parameters, bool $negated): string
    {
        $parts = \array_map(
            fn (string $parameter) => "position({$column}, {$parameter}) " . ($negated ? '= 0' : '> 0'),
            $parameters
        );

        return '(' . \implode($negated ? ' AND ' : ' OR ', $parts) . ')';
    }

    /** @param list<string> $parameters */
    private function containsAllSql(string $column, array $parameters): string
    {
        $parts = \array_map(
            fn (string $parameter) => "position({$column}, {$parameter}) > 0",
            $parameters
        );

        return '(' . \implode(' AND ', $parts) . ')';
    }

    /** @param list<Query> $order */
    private function orderSql(array $order, bool $before): string
    {
        $parts = [];
        foreach ($order as $query) {
            if ($query->getMethod() === QueryMethod::OrderRandom) {
                $parts[] = 'rand()';
                continue;
            }
            [$column, $type] = $this->column($query->getAttribute());
            if (\str_starts_with($type, 'Array(')) {
                throw new \InvalidArgumentException("Unsupported {$this->noun()} order attribute: {$query->getAttribute()}");
            }
            $ascending = $query->getMethod() === QueryMethod::OrderAsc;
            if ($before) {
                $ascending = !$ascending;
            }
            // NULL sorts last either way; a page read backwards, reversed afterwards, reads it first.
            $nulls = $this->nullable($column) ? ($before ? ' NULLS FIRST' : ' NULLS LAST') : '';
            $parts[] = $column . ($ascending ? ' ASC' : ' DESC') . $nulls;
        }

        return 'ORDER BY ' . \implode(', ', $parts);
    }

    /**
     * @param list<Query> $order
     * @param array<string, mixed> $params
     */
    private function cursorSql(Query $cursor, array $order, array &$params): string
    {
        $document = $cursor->getValue();
        if (!$document instanceof Document || $document->isEmpty()) {
            return '';
        }

        if ($order[0]->getMethod() === QueryMethod::OrderRandom) {
            return '';
        }

        $after = $cursor->getMethod() === QueryMethod::CursorAfter;
        $branches = [];
        $equal = [];

        foreach ($order as $query) {
            [$column, $type] = $this->column($query->getAttribute());
            $attribute = $query->getAttribute();
            $value = match ($attribute) {
                '$id' => $document->getId(),
                '$createdAt' => $document->getCreatedAt(),
                '$updatedAt' => $document->getUpdatedAt(),
                '$sequence' => $document->getSequence(),
                default => $document->getAttribute($attribute),
            };
            $nullable = $this->nullable($column);
            if ($value === null && !$nullable) {
                throw new OrderException(
                    message: "Order attribute '{$attribute}' is empty",
                    attribute: $attribute,
                );
            }

            $ascending = $query->getMethod() === QueryMethod::OrderAsc;
            $operator = ($ascending === $after) ? '>' : '<';
            // NULL sorts after every value (orderSql), so the rows after a value include those
            // without one, and the rows after NULL differ from it on a later column only.
            if ($value === null) {
                $beyond = $after ? null : "{$column} IS NOT NULL";
                $same = "{$column} IS NULL";
            } else {
                $parameter = $this->parameter($type, $value, $params);
                $beyond = $nullable && $after
                    ? "({$column} {$operator} {$parameter} OR {$column} IS NULL)"
                    : "{$column} {$operator} {$parameter}";
                $same = "{$column} = {$parameter}";
            }
            if ($beyond !== null) {
                $branches[] = '(' . \implode(' AND ', [...$equal, $beyond]) . ')';
            }
            $equal[] = $same;
        }

        return '(' . \implode(' OR ', $branches) . ')';
    }

    /**
     * Whether a store column holds NULL, `Nullable(…)` or `LowCardinality(Nullable(…))`: its
     * filters on NULL compile to `IS NULL`, and it sorts NULL last.
     */
    private function nullable(string $column): bool
    {
        $type = $this->schema()[$column] ?? '';

        return \str_starts_with($type, 'Nullable(') || \str_starts_with($type, 'LowCardinality(Nullable(');
    }

    /** @return array{0: string, 1: string} */
    private function column(string $attribute): array
    {
        $column = self::QUERY_COLUMNS[$attribute] ?? $this->attributes()[$attribute] ?? null;
        if ($column === null) {
            throw new \InvalidArgumentException("Unsupported {$this->noun()} query attribute: {$attribute}");
        }

        return $column;
    }

    /** @param array<string, mixed> $params */
    private function parameter(string $type, mixed $value, array &$params): string
    {
        $key = 'p' . \count($params);
        $params[$key] = match ($type) {
            'UInt64', 'Int32', 'UInt8' => (int) $value,
            'Float64' => (float) $value,
            'DateTime' => $this->date((string) $value),
            default => (string) $value,
        };
        $placeholder = $type === 'DateTime' ? 'String' : $type;

        return "{{$key}:{$placeholder}}";
    }

    /** @param list<string>|null $roles @param array<string, mixed> $params */
    private function permissionSql(?array $roles, array &$params): string
    {
        if ($roles === null) {
            return '';
        }
        if ($roles === []) {
            return ' AND 0';
        }

        $parameters = [];
        foreach ($roles as $role) {
            $parameters[] = $this->parameter('String', $role, $params);
        }

        return ' AND hasAny(readRoles, [' . \implode(', ', $parameters) . '])';
    }

    private function document(mixed $json): Document
    {
        if (!\is_string($json) || $json === '') {
            return new Document();
        }

        $data = \json_decode($json, true);
        if (!\is_array($data)) {
            return new Document();
        }

        $document = new Document($data);
        $this->publicTimestamps($document);

        return $document;
    }

    private function publicTimestamps(Document $document): void
    {
        foreach ($this->dates() as $attribute) {
            $value = $document->getAttribute($attribute);
            if (!\is_string($value) || $value === '') {
                continue;
            }
            $formatted = DateTime::formatTz($value);
            if (\is_string($formatted)) {
                $document->setAttribute($attribute, $formatted);
            }
        }
    }

    private function expiresAt(string $createdAt, bool $deleted, int $retention): string
    {
        if ($retention <= 0) {
            return self::NEVER;
        }

        try {
            $date = new \DateTime($deleted ? 'now' : $createdAt);
        } catch (\Throwable) {
            $date = new \DateTime();
        }
        $date->modify('+' . $retention . ' seconds');

        return DateTime::format($date);
    }

    private function date(string $value): string
    {
        return DateTime::setTimezone($value);
    }

    private function nextVersion(int $rank): int
    {
        $version = $this->versionBase($rank) + (int) \floor(\microtime(true) * 1_000_000);
        $this->lastVersions[$rank] = \max($version, ($this->lastVersions[$rank] ?? 0) + 1);

        return $this->lastVersions[$rank];
    }

    private function versionBase(int $rank): int
    {
        return $rank << self::VERSION_SHIFT;
    }

    private function sequenceFromCreatedAt(string $createdAt): int
    {
        try {
            $date = new \DateTime($createdAt);
        } catch (\Throwable) {
            $date = new \DateTime();
        }

        return ((int) $date->format('U') * 1_000_000) + (int) $date->format('u');
    }

    private function builder(): ClickHouseBuilder
    {
        return (new ClickHouseBuilder())->useNamedBindings();
    }

    /** @param array<string, mixed> $params */
    private function select(Statement $statement, string $source, array $params): string
    {
        $sql = \str_replace('FROM `__latest__`', "FROM {$source}", $statement->query) . ' FORMAT JSON';

        return $this->query($sql, \array_merge($params, $statement->namedBindings ?? []));
    }

    private function connect(): void
    {
        if ($this->host !== null) {
            return;
        }
        $noun = \ucfirst($this->noun());
        if ($this->dsn === '') {
            throw new \RuntimeException("{$noun} ClickHouse connection is not configured");
        }
        if ($this->client === null) {
            throw new \RuntimeException("{$noun} ClickHouse HTTP client is not configured");
        }

        try {
            $dsn = new DSN($this->dsn);
        } catch (\InvalidArgumentException $exception) {
            throw new \RuntimeException("Invalid {$this->noun()} ClickHouse DSN: " . $exception->getMessage(), previous: $exception);
        }

        $this->host = $dsn->getHost();
        $this->port = (int) ($dsn->getPort() ?: 8123);
        $this->database = \ltrim($dsn->getPath(), '/') ?: 'default';
        $this->username = $dsn->getUser() ?: 'default';
        $this->password = $dsn->getPassword();
        $this->secure = \strtolower((string) $dsn->getParam('secure', '')) === 'true';

        $this->identifier($this->database);
    }

    /**
     * Whether the database replicates its tables. A Replicated database runs
     * the CREATE on every replica, but a plain MergeTree made there keeps its
     * rows on the replica that wrote them, so reads miss the others' rows.
     */
    private function replicated(): bool
    {
        $rows = $this->rows($this->query(
            'SELECT engine FROM system.databases WHERE name = {database:String} FORMAT JSON',
            ['database' => $this->database()]
        ));

        return ($rows[0]['engine'] ?? '') === 'Replicated';
    }

    private function hasTtl(): bool
    {
        $rows = $this->rows($this->query(
            "SELECT count() AS tables FROM system.tables WHERE database = {database:String} AND name = {table:String} AND engine_full LIKE '% TTL %' FORMAT JSON",
            [
                'database' => $this->database(),
                'table' => $this->name(),
            ]
        ));

        return (int) ($rows[0]['tables'] ?? 0) === 1;
    }

    private function database(): string
    {
        $this->connect();
        return $this->database;
    }

    private function identifier(string $value): string
    {
        // Letters, digits and underscores, not starting with a digit.
        $rest = \str_replace('_', '', $value);
        if ($value === '' || \ctype_digit($value[0]) || ($rest !== '' && !\ctype_alnum($rest))) {
            throw new \RuntimeException("Invalid ClickHouse identifier: {$value}");
        }

        return '`' . $value . '`';
    }

    private function url(): string
    {
        $this->connect();
        return ($this->secure ? 'https' : 'http') . "://{$this->host}:{$this->port}/";
    }

    /** @return array<string, string> */
    private function headers(): array
    {
        return [
            'X-ClickHouse-User' => $this->username,
            'X-ClickHouse-Key' => $this->password,
            'X-ClickHouse-Database' => $this->database,
        ];
    }

    private function client(): ClientInterface
    {
        return $this->client ?? throw new \RuntimeException(\ucfirst($this->noun()) . ' ClickHouse HTTP client is not configured');
    }
}
