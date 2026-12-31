<?php

namespace Appwrite\Encryption;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\OpenSSL\OpenSSL;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;

/**
 * Re-encrypts stored values, for `bin/encryption`: onto the current `_APP_OPENSSL_KEY_V{version}` or, moving, onto
 * the key of the project that owns each. A value is read raw to see the key it is under, so a second run only
 * touches what the first missed.
 */
class Rewriter
{
    /**
     * Rows that expire on their own within minutes to days, so moving them is wasted work: they are
     * left on the global key until they expire. A row without an `expire` is moved like any other.
     */
    public const array EXPIRING = ['tokens', 'challenges', 'transfers'];

    /** What creates a missing project key */
    private const string CREATE_KEYS = 'run `migrate` first';

    /** @var list<string> Projects without a key, whose values stay on the global key */
    private array $keyless = [];

    /** @var array<string, int> Values left on the global key because no project owns their row, per collection */
    private array $unowned = [];

    /** @var array<string, int> Values left on the global key because their row's project was deleted, per collection */
    private array $orphaned = [];

    /** @var array<string, int> Rows that could not be rewritten safely, per collection */
    private array $skipped = [];

    /** The global key version a rotated value ends up under */
    private readonly string $version;

    /**
     * @param Database $dbForPlatform Tells which project owns a platform row
     * @param bool $moving Move values onto their project's key, instead of the current global key version
     * @param bool $commit Write. Without it, only count
     * @param int $batch Rows read per query
     * @param int $pause Milliseconds to wait after each batch that wrote something
     */
    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly Provisioner $databaseFactory,
        private readonly Keys $projectKeys,
        private readonly bool $moving,
        private readonly bool $commit,
        private readonly int $batch,
        private readonly int $pause,
    ) {
        $this->version = EncryptionKey::version();
    }

    /**
     * Whether the project, or the console, has the key its values would move onto. One without is told and listed by left().
     */
    public function hasKey(Document $project): bool
    {
        if ($project->getId() === Owner::CONSOLE_PROJECT) {
            try {
                $this->projectKeys->current(Owner::CONSOLE_PROJECT);

                return true;
            } catch (\RuntimeException) {
            }
        } elseif ((int) $project->getAttribute('encryptionKeyVersion', 0) >= 1) {
            return true;
        }

        $this->keyless[] = $project->getId();
        Console::warning('Project ' . $project->getId() . ' has no key, skipped: ' . self::CREATE_KEYS);

        return false;
    }

    /**
     * Re-encrypt the platform's rows. Moving, only the console's own, such as its users and what signs them in, onto
     * the console's key: the platform rows of projects are left to project().
     *
     * @return int How many documents, or moving values, were found or re-encrypted
     */
    public function console(): int
    {
        $count = 0;
        foreach (\array_keys(Config::getParam('collections', [])['console'] ?? []) as $collection) {
            $count += $this->collection($this->dbForPlatform, $collection, owner: $this->moving ? Owner::CONSOLE_PROJECT : null);
        }

        return $count;
    }

    /**
     * Re-encrypt the project's database and, moving, its platform rows.
     *
     * @return int How many documents, or moving values, were found or re-encrypted
     */
    public function project(Document $project, Database $dbForProject): int
    {
        $count = 0;

        if ($this->moving) {
            foreach ($this->platformRows($project) as [$collection, $owned]) {
                $count += $this->collection($this->dbForPlatform, $collection, $owned, $project->getSequence());
            }
        }

        foreach (\array_keys(Config::getParam('collections', [])['projects'] ?? []) as $collection) {
            $count += $this->collection($dbForProject, $collection);
        }

        foreach ($dbForProject->cursor('databases', batchSize: $this->batch) as $database) {
            // Only legacy and TablesDB databases hold their tables as `database_<sequence>` collections that
            // can have encrypted columns. Schemaless and vector collections have none, and a dedicated engine
            // (a type such as `postgresql` on Cloud) keeps its tables outside Appwrite's metadata entirely.
            if (!\in_array($database->getAttribute('type', ''), ['', DATABASE_TYPE_LEGACY, DATABASE_TYPE_TABLESDB], true)) {
                continue;
            }

            // A database row can outlive its `database_<sequence>` collection, and then has no tables to walk
            if ($dbForProject->findCollection('database_' . $database->getSequence()) === null) {
                continue;
            }

            $dbForDatabase = $this->databaseFactory->tenant($this->databaseFactory->overlayLiveDedicatedDsn($database, $project), $project, metadata: ['scope' => 'cli.encryption'], preserveDates: true);

            // A dedicated database keeps the server key: it has no project key to move onto
            if ($this->moving && Owner::isDedicated($dbForDatabase)) {
                continue;
            }

            foreach ($dbForProject->cursor('database_' . $database->getSequence(), batchSize: $this->batch) as $table) {
                $count += $this->collection($dbForDatabase, 'database_' . $database->getSequence() . '_collection_' . $table->getSequence());
            }
        }

        return $count;
    }

    /**
     * Why values were left on the global key that should have moved, or nothing when none was.
     *
     * @return list<string>
     */
    public function left(): array
    {
        $left = [];
        if ($this->keyless !== []) {
            $left[] = \count($this->keyless) . ' projects have no key, nothing of theirs was moved: ' . \implode(', ', $this->keyless) . '. ' . \ucfirst(self::CREATE_KEYS) . '.';
        }
        if ($this->skipped !== []) {
            $left[] = \array_sum($this->skipped) . ' rows were skipped, nothing in them was moved: ' . $this->list($this->skipped) . '. Each is logged above as `skipped`: repair it, then run this again.';
        }
        if ($this->unowned !== []) {
            $left[] = \array_sum($this->unowned) . ' values have no owning project and stay on the server key: ' . $this->list($this->unowned) . '.';
        }

        return $left;
    }

    /**
     * What was left of deleted projects, or null. No key is left to move it onto, so running again would not help.
     */
    public function orphaned(): ?string
    {
        if ($this->orphaned === []) {
            return null;
        }

        return \array_sum($this->orphaned) . ' values belong to deleted projects and stay on the server key: ' . $this->list($this->orphaned) . '.';
    }

    /**
     * @param array<string, int> $counts
     */
    private function list(array $counts): string
    {
        return \implode(', ', \array_map(fn (string $collection, int $count) => $collection . ' ' . $count, \array_keys($counts), $counts));
    }

    protected function wait(int $milliseconds): void
    {
        \usleep($milliseconds * 1000);
    }

    /**
     * The platform rows a project owns, as collection and the queries that narrow the walk to them.
     *
     * @return list<array{0: string, 1: list<Query>}>
     */
    private function platformRows(Document $project): array
    {
        $sequence = (string) $project->getSequence();
        $region = System::getEnv('_APP_REGION', 'default');

        return [
            ['projects', [Query::equal('$sequence', [$sequence])]],
            // By projectId, which every schedule has: a backup schedule and older ones have no projectInternalId. A row
            // that belongs to another project, such as a deleted one of the same ID, is left to it
            ['schedules', [Query::equal('projectId', [$project->getId()]), Query::equal('region', [$region])]],
            ['webhooks', [Query::equal('projectInternalId', [$sequence])]],
            ['installations', [Query::equal('projectInternalId', [$sequence])]],
            ['keys', [Query::equal('resourceType', [RESOURCE_TYPE_PROJECTS]), Query::equal('resourceInternalId', [$sequence])]],
            ['transfers', [Query::equal('resourceType', [RESOURCE_TYPE_PROJECTS]), Query::equal('resourceInternalId', [$sequence])]],
        ];
    }

    /**
     * Re-encrypt one collection's encrypted attributes. Returns how many documents held an older version or,
     * moving onto project keys, how many values had no project key.
     *
     * @param list<Query> $owned Narrows the walk to one project's rows of a platform collection
     * @param string|null $owner The project the rows must belong to; a row that belongs to another is left to it
     */
    private function collection(Database $database, string $collection, array $owned = [], ?string $owner = null): int
    {
        $metadata = $database->findCollection($collection);
        if ($metadata === null) {
            return 0;
        }

        $keys = [];
        $filters = [];
        foreach ($metadata->attributes() as $attribute) {
            $filters = [...$filters, ...$attribute->filters];
            if (\in_array('encrypt', $attribute->filters, true)) {
                $keys[] = $attribute->key;
            }
        }

        if ($keys === []) {
            return 0;
        }

        $others = \array_values(\array_diff(\array_unique($filters), ['encrypt']));
        $count = 0;
        $skipped = 0;
        $unowned = 0;
        $cursor = null;

        do {
            $written = 0;
            // On the console's walk, which reads every platform row: the values of this batch that a project owns
            $projects = [];
            $queries = [...$owned, Query::orderAsc('$sequence'), Query::limit($this->batch)];
            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            // Raw, so each value still shows the key version it was encrypted with
            $documents = $database->skipFilters(fn () => $database->find($collection, $queries));

            foreach ($documents as $raw) {
                [$stale, $values] = $this->stale($raw, $keys);
                if ($stale === []) {
                    $plain = $this->commit && $this->moving ? $this->unencrypted($raw, $keys) : null;
                    // A platform row is read on the console's walk too: only its owner's walk tells of it, or the console's when it has none
                    if ($plain !== null && ($owner === null || ($this->owner($database, $collection, [$plain], $raw) ?? Owner::CONSOLE_PROJECT) === $owner)) {
                        Console::warning('  ' . $collection . '/' . $raw->getId() . ': ' . $plain . ' does not decrypt, skipped');
                        $this->skipped[$collection] = ($this->skipped[$collection] ?? 0) + 1;
                    }
                    continue;
                }

                if ($this->moving && \in_array($collection, self::EXPIRING, true) && $raw->getAttribute('expire') !== null) {
                    $skipped += $values;
                    continue;
                }

                if ($owner !== null) {
                    $belongsTo = $this->owner($database, $collection, $stale, $raw);
                    if ($belongsTo === null) {
                        $unowned += $values;
                    } elseif ($owner === Owner::CONSOLE_PROJECT && $belongsTo !== $owner) {
                        $projects[$belongsTo] = ($projects[$belongsTo] ?? 0) + $values;
                    }
                    if ($belongsTo !== $owner) {
                        continue;
                    }
                }

                if (!$this->commit) {
                    $count += $values;
                    continue;
                }

                // Locked from read to write, so a client update in between is not overwritten
                // with the value read here. Writing through the encrypt filter stores the current version.
                $write = fn (): int => $database->withTransaction(function () use ($database, $collection, $raw, $keys, $others): int {
                    $locked = $database->skipFilters(fn () => $database->getDocument($collection, $raw->getId(), forUpdate: true));
                    // A client may have written the row since it was listed: only what is still stale is written
                    [$stale, $values] = $this->stale($locked, $keys);
                    if ($stale === []) {
                        return 0;
                    }

                    // A value to write whose key is gone would stay as it is, and any value that is not encrypted would throw
                    foreach ($keys as $key) {
                        if (!$this->decrypts($locked->getAttribute($key), Owner::isProjectRow($collection, $locked), \in_array($key, $stale, true))) {
                            Console::warning('  ' . $collection . '/' . $raw->getId() . ': ' . $key . ' does not decrypt, skipped');
                            $this->skipped[$collection] = ($this->skipped[$collection] ?? 0) + 1;
                            return 0;
                        }
                    }

                    $document = $database->getDocument($collection, $raw->getId(), forUpdate: true);
                    // The same row only decrypted. Without a name, skipFilters() would skip `encrypt` too
                    $decrypted = $others === [] ? $document : $database->skipFilters(fn () => $database->getDocument($collection, $raw->getId(), forUpdate: true), $others);

                    // The whole row is encoded again, so a value its other filters do not give back would be stored as another.
                    // One that does not decrypt is written back as it is stored, so it does not hold up the rest of its row
                    $kept = \array_diff(\array_keys($document->getUndecoded()), $stale);
                    foreach (\array_diff($keys, $kept) as $key) {
                        if ($this->isLost($decrypted->getAttribute($key), $document->getAttribute($key))) {
                            Console::warning('  ' . $collection . '/' . $raw->getId() . ': ' . $key . ' holds a value that would not be written back as it is, skipped');
                            $this->skipped[$collection] = ($this->skipped[$collection] ?? 0) + 1;
                            return 0;
                        }
                    }

                    $update = new Document(\array_combine($stale, \array_map(fn (string $key) => $document->getAttribute($key), $stale)));
                    $database->withPreserveDates(true, fn () => $database->updateDocument($collection, $raw->getId(), $update));

                    return $values;
                });

                // A legacy value cached in another region still decrypts with the global key, so moving it onto
                // the project key purges only this region's copy: no purge per row is sent to other regions
                $rewritten = $this->moving ? $database->silent($write) : $write();
                if ($rewritten > 0) {
                    $count += $rewritten;
                    $written++;
                }
            }

            $orphaned = $this->orphans($projects);
            if ($orphaned > 0) {
                $this->orphaned[$collection] = ($this->orphaned[$collection] ?? 0) + $orphaned;
            }

            if ($written > 0 && $this->pause > 0) {
                $this->wait($this->pause);
            }

            // Only what the order reads: a query encodes its cursor, and the encrypt filter refuses a row without a project or a key
            $last = \end($documents);
            $cursor = $last ? new Document(['$id' => $last->getId(), '$sequence' => $last->getSequence(), '$collection' => $collection]) : null;
        } while (\count($documents) === $this->batch);

        if ($count > 0) {
            Console::log('  ' . $collection . ': ' . $count);
        }

        if ($skipped > 0) {
            Console::log('  ' . $collection . ': ' . $skipped . ' left to expire');
        }

        if ($unowned > 0) {
            Console::warning('  ' . $collection . ': ' . $unowned . ' left, no owning project');
            $this->unowned[$collection] = ($this->unowned[$collection] ?? 0) + $unowned;
        }

        return $count;
    }

    /**
     * The internal id of the project that owns the row's values, or null when it has none or it cannot be
     * told. Such a row is never written: the encrypt filter could not find its key either.
     *
     * @param list<string> $keys
     */
    private function owner(Database $database, string $collection, array $keys, Document $raw): ?string
    {
        if ($keys === []) {
            return null;
        }

        try {
            return Owner::getProject($this->dbForPlatform, $database, $collection, $raw);
        } catch (\RuntimeException) {
            return null;
        }
    }

    /**
     * How many of the values belong to a project that no longer exists, in one read of the `projects` ids.
     *
     * @param array<int|string, int> $values Values per project internal id
     */
    private function orphans(array $values): int
    {
        if ($values === []) {
            return 0;
        }

        $projects = $this->dbForPlatform->find('projects', [
            Query::equal('$sequence', \array_map(\strval(...), \array_keys($values))),
            Query::select(['$sequence']),
            Query::limit(\count($values)),
        ]);
        foreach ($projects as $project) {
            unset($values[$project->getSequence()]);
        }

        return \array_sum($values);
    }

    /**
     * The attributes of a raw row to re-encrypt, and how many that counts as: moving counts values, each item of
     * an array apart, and rotating counts documents.
     *
     * @param list<string> $keys
     * @return array{0: list<string>, 1: int}
     */
    private function stale(Document $raw, array $keys): array
    {
        if (!$this->moving) {
            $stale = \array_values(\array_filter($keys, fn (string $key) => $this->isStale($raw->getAttribute($key))));

            return [$stale, $stale === [] ? 0 : 1];
        }

        $values = \array_filter(\array_combine($keys, \array_map(fn (string $key) => $this->withoutProjectKey($raw->getAttribute($key)), $keys)));

        return [\array_keys($values), \array_sum($values)];
    }

    /**
     * The first attribute of a raw row that holds a value which is not encrypted, or null. An empty one stored as it
     * is does not count.
     *
     * @param list<string> $keys
     */
    private function unencrypted(Document $raw, array $keys): ?string
    {
        return \array_find($keys, fn (string $key) => !$this->decrypts($raw->getAttribute($key), projectRow: true, stale: false));
    }

    /**
     * Whether a raw value, or any item of an array value, was encrypted with another global key version.
     */
    private function isStale(mixed $value): bool
    {
        if (\is_array($value)) {
            return \array_any($value, fn (mixed $item) => $this->isStale($item));
        }

        $envelope = $this->envelope($value);

        // A value under a project key is under no global key version
        return $envelope !== null && !\array_key_exists('key', $envelope) && (string) $envelope['version'] !== $this->version;
    }

    /**
     * How many of a raw value, or of the items of an array value, are encrypted without a project key.
     */
    private function withoutProjectKey(mixed $value): int
    {
        if (\is_array($value)) {
            return \array_sum(\array_map(fn (mixed $item) => $this->withoutProjectKey($item), $value));
        }

        $envelope = $this->envelope($value);

        return $envelope !== null && !\array_key_exists('key', $envelope) ? 1 : 0;
    }

    /**
     * Whether a raw value, and every item of an array value, decrypts with the key of its recorded version. One under
     * a project key is left to the encrypt filter. One that is not encrypted does not, but for an empty value in a
     * project's row, which the filter reads as it is. A value that is not to be written only has to be encrypted.
     */
    private function decrypts(mixed $value, bool $projectRow, bool $stale): bool
    {
        if (\is_array($value)) {
            return \array_all($value, fn (mixed $item) => $this->decrypts($item, $projectRow, $stale));
        }

        if ($value === null || ($projectRow && \in_array($value, ['', '[]', '{}'], true))) {
            return true;
        }

        $envelope = $this->envelope($value);
        if ($envelope === null) {
            $decoded = \is_string($value) ? \json_decode($value, true) : null;

            return \is_array($decoded) && \array_key_exists('key', $decoded);
        }

        if (!$stale) {
            return true;
        }

        $key = EncryptionKey::get((string) $envelope['version']);

        return $key !== '' && OpenSSL::decrypt($envelope['data'], $envelope['method'], $key, 0, \hex2bin($envelope['iv']), \hex2bin($envelope['tag'])) !== false;
    }

    /**
     * Whether writing back what a decrypted value reads as would store something else. The `json` filter reads text
     * that is not JSON as an empty array, and stores a scalar as it is, so `""` would come back as an empty array.
     */
    private function isLost(mixed $decrypted, mixed $decoded): bool
    {
        if ($decrypted === null || $decrypted === '') {
            return false;
        }

        if (\is_array($decrypted)) {
            return \array_any($decrypted, fn (mixed $item, int|string $index) => $this->isLost($item, \is_array($decoded) ? $decoded[$index] ?? null : null));
        }

        if ($decoded === null || \is_scalar($decoded)) {
            return $decrypted === false || (string) $decoded !== (string) $decrypted;
        }

        return $decoded === [] && !\json_validate((string) $decrypted);
    }

    /**
     * The encrypt filter's envelope a raw value holds, or null when it is not one.
     *
     * @return array{data: string, method: string, iv: string, tag: string, version: string|int, key?: mixed}|null
     */
    private function envelope(mixed $value): ?array
    {
        if (!\is_string($value)) {
            return null;
        }

        $envelope = \json_decode($value, true);
        if (!\is_array($envelope)) {
            return null;
        }

        foreach (['data', 'method', 'iv', 'tag'] as $field) {
            if (!\is_string($envelope[$field] ?? null)) {
                return null;
            }
        }

        if (!\is_string($envelope['version'] ?? null) && !\is_int($envelope['version'] ?? null)) {
            return null;
        }

        return $envelope;
    }
}
