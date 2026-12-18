<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Factory;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Storage\Encryption as FileEncryption;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Platform\Action;
use Utopia\Psr7\Stream;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device;
use Utopia\System\System;
use Utopia\Validator\Boolean;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

/**
 * Re-encrypts values stored under an older `_APP_OPENSSL_KEY_V{version}` with
 * the current one, so the old key can be retired. Covers the platform
 * database, every project database in this region, the columns users
 * created with encryption, and encrypted storage files. Each value is read
 * raw to see its version, so a second run only touches what the first missed.
 *
 * With `--to=project-keys` it instead moves every value without a project
 * `key` onto its project's key, creating the key first when the project has
 * none. Values that already name a key are left as they are.
 *
 * Either way it also wraps every project key again under the master key version new
 * wraps use. That changes only the key rows: data encrypted with a project
 * key stays as it is. Runs without --only, or with --only=keys, count the
 * key rows left on each older master key version: never remove a master key
 * version while such a run still reports rows on it.
 */
class Encryption extends Action
{
    public const string TO_CURRENT_VERSION = 'current-version';

    public const string TO_PROJECT_KEYS = 'project-keys';

    /**
     * Rows that expire on their own within minutes to days, so moving them is wasted work: they are
     * left on the global key until they expire. A row without an `expire` is moved like any other.
     */
    public const array EXPIRING = ['tokens', 'challenges', 'transfers'];

    private string $to = self::TO_CURRENT_VERSION;

    /** Tells which project owns a platform row */
    private Provisioner $databaseFactory;

    private int $pause = 0;

    /** @var callable(int): void */
    private $sleep;

    public static function getName(): string
    {
        return 'encryption';
    }

    public function __construct()
    {
        $this
            ->desc('Re-encrypt stored data with the current _APP_OPENSSL_KEY_CURRENT version, and re-wrap project keys with the current master key version. Project keys are handled, and counted per master key version, only without --only or with --only=keys: never remove a master key version while such a run still reports project keys on it.')
            ->param('commit', false, new Boolean(true), 'Write the re-encrypted values. Without it, only count them.', true)
            ->param('after', '', new Text(36, 0), 'Resume after this project ID, the last one a previous run reported done.', true)
            ->param('batch', 100, new Range(1, 1000), 'Documents read per query.', true)
            ->param('only', '', new WhiteList(['', 'documents', 'files', 'keys'], true), 'Re-encrypt only stored documents or only storage files. With `keys`, create key version 1 for the console and every project without one, then re-wrap project keys, and re-encrypt nothing. Only runs that include project keys report the ones left on older master key versions.', true)
            ->param('to', self::TO_CURRENT_VERSION, new WhiteList([self::TO_CURRENT_VERSION, self::TO_PROJECT_KEYS], true), 'What to re-encrypt onto: the current _APP_OPENSSL_KEY version, or each project\'s own key for values that have none yet.', true)
            ->param('pause', 100, new Range(0, 60000), 'Milliseconds to wait after each batch that wrote something, so one project never floods its database.', true)
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('databaseFactory')
            ->inject('projectKeys')
            ->callback($this->action(...));
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @param (callable(Document): Device)|null $getDeviceForFiles
     * @param (callable(int): void)|null $sleep Waits the given milliseconds
     * @return int How many documents, or moving onto project keys values, were found or re-encrypted
     */
    public function action(bool|string $commit, string $after, int|string $batch, string $only, string $to, int|string $pause, Database $dbForPlatform, callable $getProjectDB, Provisioner $databaseFactory, Keys $projectKeys, ?callable $getDeviceForFiles = null, ?callable $sleep = null): int
    {
        $documents = \in_array($only, ['', 'documents'], true);
        $files = \in_array($only, ['', 'files'], true);
        $keys = \in_array($only, ['', 'keys'], true);
        $getDeviceForFiles ??= fn (Document $project): Device => getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId());
        $commit = \strval($commit) === 'true' || $commit === true;
        $batch = (int) $batch;

        if ($only === 'keys') {
            $this->keys($dbForPlatform, $projectKeys, $after, $commit, $batch);
            $this->rewrap($dbForPlatform, $projectKeys, $commit, $batch);
            return 0;
        }

        $version = EncryptionKey::version();
        $this->to = $to;
        $this->databaseFactory = $databaseFactory;
        $this->pause = (int) $pause;
        $this->sleep = $sleep ?? fn (int $milliseconds) => \usleep($milliseconds * 1000);

        $moving = $to === self::TO_PROJECT_KEYS;
        $unit = $moving ? ' values' : ' documents';

        if ($moving) {
            try {
                new Env()->verify();
            } catch (\RuntimeException $error) {
                Console::error($error->getMessage());
                Console::exit(1);
                return 0;
            }
            Console::info(($commit ? 'Moving' : 'Counting (dry run)') . ' values without a project key onto their project\'s key');
        } else {
            // Re-wrapping project keys uses only the master keys, so --only=keys runs without a data key
            if (($documents || $files) && EncryptionKey::current() === '') {
                Console::error('_APP_OPENSSL_KEY_V' . $version . ' is not configured.');
                Console::exit(1);
                return 0;
            }
            Console::info(($commit ? 'Re-encrypting' : 'Counting (dry run)') . ' values not encrypted with key version ' . $version);
        }

        // Key rows are not per project, so a run resumed with --after still re-wraps what is left of them
        if ($keys) {
            $this->rewrap($dbForPlatform, $projectKeys, $commit, $batch);
        }

        if (!$documents && !$files) {
            return 0;
        }

        $collections = Config::getParam('collections', []);
        $total = 0;

        if ($after === '' && $moving && $documents) {
            // The console's own users and what signs them in move onto the console's key; the platform
            // rows of projects are left to each project below
            foreach (\array_keys($collections['console'] ?? []) as $collection) {
                $total += $this->collection($dbForPlatform, $collection, $version, $commit, $batch, owner: Factory::CONSOLE_PROJECT);
            }
            Console::log('Project console done');
        }

        if ($after === '' && !$moving) {
            if ($documents) {
                foreach (\array_keys($collections['console'] ?? []) as $collection) {
                    $total += $this->collection($dbForPlatform, $collection, $version, $commit, $batch);
                }
            }
            // The console keeps buckets of its own, such as `default` for files uploaded to the console
            if ($files) {
                $console = new Document(['$id' => 'console', '$sequence' => 'console']);
                $total += $this->files($dbForPlatform, $getDeviceForFiles($console), $console, $projectKeys, $version, $commit, $batch);
            }
            Console::log('Project console done');
        }

        $queries = [
            Query::equal('region', [System::getEnv('_APP_REGION', 'default')]),
            Query::orderAsc('$sequence'),
        ];

        if ($after !== '') {
            $last = $dbForPlatform->getDocument('projects', $after);
            if ($last->isEmpty()) {
                Console::error('Project ' . $after . ' not found.');
                Console::exit(1);
                return 0;
            }
            $queries[] = Query::cursorAfter($last);
        }

        foreach ($dbForPlatform->cursor('projects', $queries, batchSize: $batch) as $project) {
            $dbForProject = $getProjectDB($project);
            $count = 0;

            if ($moving) {
                // The project's own row comes first: writing any of its values, or its key version, rewrites the whole row
                if ($documents) {
                    foreach ($this->platformRows($project) as $collection => $owned) {
                        $count += $this->collection($dbForPlatform, $collection, $version, $commit, $batch, $owned, $project->getSequence());
                    }
                }

                $this->projectKey($dbForPlatform, $projectKeys, $project, $commit);
            }

            if ($files) {
                $count += $moving
                    ? $this->fileKeys($dbForProject, $project, $projectKeys, $commit, $batch)
                    : $this->files($dbForProject, $getDeviceForFiles($project), $project, $projectKeys, $version, $commit, $batch);
            }

            if (!$documents) {
                $total += $count;
                Console::log('Project ' . $project->getId() . ' done, ' . $count . $unit);
                continue;
            }

            foreach (\array_keys($collections['projects'] ?? []) as $collection) {
                $count += $this->collection($dbForProject, $collection, $version, $commit, $batch);
            }

            foreach ($dbForProject->cursor('databases', batchSize: $batch) as $database) {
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

                $dbForDatabase = $databaseFactory->tenant($databaseFactory->overlayLiveDedicatedDsn($database, $project), $project, metadata: ['scope' => 'cli.encryption'], preserveDates: true);

                foreach ($dbForProject->cursor('database_' . $database->getSequence(), batchSize: $batch) as $table) {
                    $count += $this->collection($dbForDatabase, 'database_' . $database->getSequence() . '_collection_' . $table->getSequence(), $version, $commit, $batch);
                }
            }

            $total += $count;
            Console::log('Project ' . $project->getId() . ' done, ' . $count . $unit);
        }

        if ($moving) {
            Console::success(($commit ? 'Moved ' : 'Found ') . $total . ' values without a project key');
            return $total;
        }

        Console::success(($commit ? 'Re-encrypted ' : 'Found ') . $total . ' documents with values under an older key version');

        return $total;
    }

    /**
     * Backfill for projects created before project creation made their data key: key version 1 for the
     * console and every project with encryptionKeyVersion 0, then the version. The key is written before
     * the version and a key that exists and opens is kept, so an interrupted run is finished by the next
     * one. A key that exists and does not open fails its project and the run; it is never replaced here.
     */
    private function keys(Database $dbForPlatform, Keys $projectKeys, string $after, bool $commit, int $batch): void
    {
        Console::info(($commit ? 'Creating' : 'Counting (dry run)') . ' key version 1 for the console and projects without one');

        $created = 0;
        $done = 0;
        $failed = [];

        if ($after === '') {
            $console = new Document(['$id' => 'console', '$sequence' => 'console']);
            if ($this->hasKey($projectKeys, $console)) {
                $done++;
            } elseif (!$commit || $this->createKey($projectKeys, $console)) {
                $created++;
            } else {
                $failed[] = 'console';
            }
            Console::log('Project console done');
        }

        $queries = [Query::orderAsc('$sequence')];

        if ($after !== '') {
            $last = $dbForPlatform->getDocument('projects', $after);
            if ($last->isEmpty()) {
                Console::error('Project ' . $after . ' not found.');
                Console::exit(1);
                return;
            }
            $queries[] = Query::cursorAfter($last);
        }

        foreach ($dbForPlatform->cursor('projects', $queries, batchSize: $batch) as $project) {
            if ((int) $project->getAttribute('encryptionKeyVersion', 0) >= 1) {
                $done++;
                continue;
            }

            if ($commit) {
                // The project row stays locked until its key and version are written, so a delete waits or wins.
                // $projectKeys is on this same $dbForPlatform, so the key joins the transaction.
                $result = $dbForPlatform->withTransaction(function () use ($dbForPlatform, $projectKeys, $project): string {
                    $locked = $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);
                    if ($locked->isEmpty()) {
                        return 'deleted';
                    }
                    if (!$this->createKey($projectKeys, $locked)) {
                        return 'failed';
                    }
                    $dbForPlatform->getAuthorization()->skip(fn () => $dbForPlatform->updateDocument('projects', $locked->getId(), new Document([
                        'encryptionKeyVersion' => 1,
                    ])));

                    return 'created';
                });
                if ($result === 'deleted') {
                    Console::log('Project ' . $project->getId() . ' deleted, skipped');
                    continue;
                }
                if ($result === 'failed') {
                    $failed[] = $project->getId();
                    continue;
                }
            }
            $created++;
            Console::log('Project ' . $project->getId() . ' done');
        }

        Console::success(($commit ? 'Created' : 'Would create') . ' key version 1 for ' . $created . ' projects; ' . $done . ' already had it; ' . \count($failed) . ' failed');

        if ($failed !== []) {
            throw new \RuntimeException('Key version 1 exists and does not open for: ' . \implode(', ', $failed));
        }
    }

    /**
     * Whether key version 1 of the project exists and opens.
     */
    private function hasKey(Keys $projectKeys, Document $project): bool
    {
        try {
            $projectKeys->get($project, 1);
            return true;
        } catch (\RuntimeException) {
            return false;
        }
    }

    /**
     * Create key version 1, or keep the one a previous run created if it opens. False if it does not open.
     */
    private function createKey(Keys $projectKeys, Document $project): bool
    {
        try {
            $projectKeys->create($project, 1);
            return true;
        } catch (Duplicate) {
            if ($this->hasKey($projectKeys, $project)) {
                return true;
            }
            Console::error('Project ' . $project->getId() . ': key version 1 exists and does not open');
            return false;
        }
    }

    /**
     * Wrap every project key row still under an older master key version again
     * with the current one, then report the rows left on each older version.
     */
    private function rewrap(Database $dbForPlatform, Keys $projectKeys, bool $commit, int $batch): void
    {
        // Before the migration that creates the collection there are no key rows
        if ($dbForPlatform->findCollection('projectKeys') === null) {
            return;
        }

        if ($commit) {
            try {
                foreach ($projectKeys->rewrapAll($batch) as $id => $reason) {
                    Console::warning('  projectKeys/' . $id . ': ' . $reason . ', skipped');
                }
            } catch (\RuntimeException $error) {
                Console::error('Project keys not re-wrapped: ' . $error->getMessage());
            }
        }

        $pending = $projectKeys->pendingRewraps($batch);

        foreach ($pending as $old => $rows) {
            Console::warning('Project keys on master key version ' . $old . ': ' . $rows . '. Keep that version configured until none are left.');
        }

        if ($pending === []) {
            Console::log('Every project key is wrapped with the current master key version');
        }
    }

    /**
     * Give the project its first key when it has none. Safe to race another run: the key row's id is
     * fixed, so a second create fails as a duplicate, and the version is only set while it is still 0.
     */
    private function projectKey(Database $dbForPlatform, Keys $projectKeys, Document $project, bool $commit): void
    {
        if ((int) $project->getAttribute('encryptionKeyVersion', 0) > 0) {
            return;
        }

        if (!$commit) {
            Console::log('  no project key yet, one is created with --commit');
            return;
        }

        // Moving the project's own row already gave it a key
        if ((int) $dbForPlatform->getDocument('projects', $project->getId())->getAttribute('encryptionKeyVersion', 0) > 0) {
            return;
        }

        try {
            $projectKeys->create($project, 1);
        } catch (Duplicate) {
            // Created by another run, or by a run that stopped before setting the version
        }

        $dbForPlatform->withTransaction(function () use ($dbForPlatform, $project): void {
            $locked = $dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);
            if ((int) $locked->getAttribute('encryptionKeyVersion', 0) > 0) {
                return;
            }
            $dbForPlatform->withPreserveDates(true, fn () => $dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                'encryptionKeyVersion' => 1,
                '$updatedAt' => $locked->getUpdatedAt(),
            ])));
        });

        Console::log('  project key created');
    }

    /**
     * The platform collections holding rows of one project, each with the queries that select that project's rows.
     *
     * @return array<string, list<Query>>
     */
    private function platformRows(Document $project): array
    {
        $sequence = (string) $project->getSequence();

        return [
            'projects' => [Query::equal('$sequence', [$sequence])],
            'schedules' => [Query::equal('projectInternalId', [$sequence])],
            'webhooks' => [Query::equal('projectInternalId', [$sequence])],
            'installations' => [Query::equal('projectInternalId', [$sequence])],
            'keys' => [Query::equal('resourceType', [RESOURCE_TYPE_PROJECTS]), Query::equal('resourceInternalId', [$sequence])],
            'transfers' => [Query::equal('resourceType', [RESOURCE_TYPE_PROJECTS]), Query::equal('resourceInternalId', [$sequence])],
        ];
    }

    /**
     * Re-encrypt one collection's encrypted attributes. Returns how many documents held an older version or,
     * moving onto project keys, how many values had no project key.
     *
     * @param list<Query> $owned Narrows the walk to one project's rows of a platform collection
     * @param string|null $owner The project the rows must belong to; a row that belongs to another is left to it
     */
    private function collection(Database $database, string $collection, string $version, bool $commit, int $batch, array $owned = [], ?string $owner = null): int
    {
        $moving = $this->to === self::TO_PROJECT_KEYS;

        $metadata = $database->findCollection($collection);
        if ($metadata === null) {
            return 0;
        }

        $keys = [];
        foreach ($metadata->attributes() as $attribute) {
            if (\in_array('encrypt', $attribute->filters, true)) {
                $keys[] = $attribute->key;
            }
        }

        if ($keys === []) {
            return 0;
        }

        $count = 0;
        $skipped = 0;
        $unowned = 0;
        $cursor = null;

        do {
            $written = 0;
            $queries = [...$owned, Query::orderAsc('$sequence'), Query::limit($batch)];
            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            // Raw, so each value still shows the key version it was encrypted with
            $documents = $database->skipFilters(fn () => $database->find($collection, $queries));

            foreach ($documents as $raw) {
                $stale = \array_values(\array_filter($keys, fn (string $key) => $moving
                    ? $this->isWithoutProjectKey($raw->getAttribute($key))
                    : $this->isStale($raw->getAttribute($key), $version)));
                if ($stale === []) {
                    continue;
                }

                if ($moving && \in_array($collection, self::EXPIRING, true) && $raw->getAttribute('expire') !== null) {
                    $skipped += \count($stale);
                    continue;
                }

                if ($owner !== null) {
                    $belongsTo = $this->owner($database, $collection, $stale, $raw);
                    if ($belongsTo === null) {
                        $unowned += \count($stale);
                    }
                    if ($belongsTo !== $owner) {
                        continue;
                    }
                }

                if (!$commit) {
                    $count += $moving ? \count($stale) : 1;
                    continue;
                }

                // Locked from read to write, so a client update in between is not overwritten
                // with the value read here. Writing through the encrypt filter stores the current version.
                $write = fn (): bool => $database->withTransaction(function () use ($database, $collection, $raw, $stale): bool {
                    $locked = $database->skipFilters(fn () => $database->getDocument($collection, $raw->getId(), forUpdate: true));
                    if ($locked->isEmpty()) {
                        return false;
                    }

                    // A value whose key is gone would decrypt to false and be re-encrypted as garbage
                    foreach ($stale as $key) {
                        if (!$this->decrypts($locked->getAttribute($key))) {
                            Console::warning('  ' . $collection . '/' . $raw->getId() . ': ' . $key . ' does not decrypt with its recorded key version, skipped');
                            return false;
                        }
                    }

                    $document = $database->getDocument($collection, $raw->getId(), forUpdate: true);

                    $update = new Document(\array_combine($stale, \array_map(fn (string $key) => $document->getAttribute($key), $stale)));
                    $database->withPreserveDates(true, fn () => $database->updateDocument($collection, $raw->getId(), $update));

                    return true;
                });

                // A legacy value cached in another region still decrypts with the global key, so moving it onto
                // the project key purges only this region's copy: no purge per row is sent to other regions
                if ($moving ? $database->silent($write) : $write()) {
                    $count += $moving ? \count($stale) : 1;
                    $written++;
                }
            }

            if ($written > 0 && $this->pause > 0) {
                ($this->sleep)($this->pause);
            }

            $cursor = \end($documents) ?: null;
        } while (\count($documents) === $batch);

        if ($count > 0) {
            Console::log('  ' . $collection . ': ' . $count);
        }

        if ($skipped > 0) {
            Console::log('  ' . $collection . ': ' . $skipped . ' left to expire');
        }

        if ($unowned > 0) {
            Console::warning('  ' . $collection . ': ' . $unowned . ' left, no owning project');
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
            return $this->databaseFactory->getProject($database, $collection, $raw);
        } catch (\RuntimeException) {
            return null;
        }
    }

    /**
     * Wrap each segmented file's key with the project key instead of the server key, returning how many keys
     * were, or in a dry run would be, wrapped again. The stored bytes stay as they are.
     */
    private function fileKeys(Database $dbForProject, Document $project, Keys $projectKeys, bool $commit, int $batch): int
    {
        $count = 0;
        $failed = 0;

        foreach ($dbForProject->cursor('buckets', batchSize: $batch) as $bucket) {
            $collection = 'bucket_' . $bucket->getSequence();
            // A bucket's metadata row can outlive its table; querying the table then throws `Collection not found`
            if ($dbForProject->findCollection($collection) === null || !$dbForProject->collectionExists($collection)) {
                continue;
            }

            $cursor = null;

            do {
                $written = 0;
                // A key under the server key records its version; one under the project key records none
                $queries = [Query::equal('openSSLCipher', [Cipher::NAME]), Query::isNotNull('openSSLVersion'), Query::orderAsc('$sequence'), Query::limit($batch)];
                if ($cursor !== null) {
                    $queries[] = Query::cursorAfter($cursor);
                }

                $files = $dbForProject->find($collection, $queries);

                foreach ($files as $file) {
                    $metadata = $file->getAttribute('metadata', []);
                    $envelope = $metadata['encryption'] ?? null;
                    if (\is_array($envelope) && isset($envelope['projectKey'])) {
                        continue;
                    }

                    // A key under a server key is its wrapped bytes and that key's version: anything else cannot be opened
                    if (!\is_array($envelope) || !\is_string($envelope['key'] ?? null) || (!\is_string($envelope['version'] ?? null) && !\is_int($envelope['version'] ?? null))) {
                        Console::warning('  ' . $collection . '/' . $file->getId() . ': file key envelope is malformed, skipped');
                        $failed++;
                        continue;
                    }

                    if (!$commit) {
                        // Only a key that opens with its server key version would be moved
                        try {
                            FileEncryption::cipher($envelope, $projectKeys, $project, $bucket, $file->getId());
                            $count++;
                        } catch (AppwriteException) {
                            $failed++;
                        }
                        continue;
                    }

                    try {
                        $metadata['encryption'] = FileEncryption::rewrap($envelope, $projectKeys, $project, $bucket, $file->getId());
                    } catch (AppwriteException $error) {
                        Console::warning('  ' . $collection . '/' . $file->getId() . ': ' . $error->getMessage() . ', skipped');
                        $failed++;
                        continue;
                    }

                    // Only this region's cached copy is purged: a key under the server key still opens elsewhere until it expires
                    $updated = $dbForProject->silent(fn () => $dbForProject->withPreserveDates(true, fn () => $dbForProject->updateDocument($collection, $file->getId(), new Document([
                        'metadata' => $metadata,
                        'openSSLVersion' => null,
                        '$updatedAt' => $file->getUpdatedAt(),
                    ]))));

                    if (!$updated->isEmpty()) {
                        $count++;
                        $written++;
                    }
                }

                if ($written > 0 && $this->pause > 0) {
                    ($this->sleep)($this->pause);
                }

                $cursor = \end($files) ?: null;
            } while (\count($files) === $batch);
        }

        if ($count > 0) {
            Console::log('  file keys: ' . $count);
        }

        if ($failed > 0) {
            Console::warning('  file keys: ' . $failed . ' left, the key is malformed or does not open with its server key version');
        }

        return $count;
    }

    /**
     * Re-encrypt every file in the project's buckets stored under an older key version, returning how many there were.
     */
    private function files(Database $dbForProject, Device $device, Document $project, Keys $projectKeys, string $version, bool $commit, int $batch): int
    {
        $count = 0;

        foreach ($dbForProject->cursor('buckets', batchSize: $batch) as $bucket) {
            $collection = 'bucket_' . $bucket->getSequence();
            // A bucket's metadata row can outlive its table; querying the table then throws `Collection not found`
            if ($dbForProject->findCollection($collection) === null || !$dbForProject->collectionExists($collection)) {
                continue;
            }

            $stale = [Query::isNotNull('openSSLCipher'), Query::notEqual('openSSLVersion', $version)];

            foreach ($dbForProject->cursor($collection, $stale, batchSize: $batch) as $file) {
                // A key wrapped by a project key is under no `_APP_OPENSSL_KEY_V*` version: it is never rewritten here
                $metadata = $file->getAttribute('metadata', []);
                if ($file->getAttribute('openSSLCipher', '') === '' || isset($metadata['encryption']['projectKey'])) {
                    continue;
                }

                if (!$commit) {
                    $count++;
                    continue;
                }

                $old = (string) $file->getAttribute('path', '');
                $path = null;

                try {
                    if ($file->getAttribute('openSSLCipher') === Cipher::NAME) {
                        // Only the file's own key is under the old version: wrap it again, the stored bytes stay as they are
                        $metadata['encryption'] = [
                            'key' => \base64_encode(FileEncryption::cipher($metadata['encryption'] ?? throw new \RuntimeException('no file key'), $projectKeys, $project, $bucket, $file->getId())->wrap(EncryptionKey::current())),
                            'version' => $version,
                        ];
                        $updates = ['metadata' => $metadata, 'openSSLVersion' => $version];
                    } else {
                        // One envelope over the whole file: stored again the way uploads are stored now, under a key of
                        // its own, so a later rotation only has to wrap that key again
                        $metadata['encryption'] = FileEncryption::create($projectKeys, $project, $bucket, $file->getId());
                        $data = FileEncryption::cipher($metadata['encryption'], $projectKeys, $project, $bucket, $file->getId())->encrypt(new FileEncryption($file, $bucket, $project, $projectKeys)->decrypt((string) $device->read($old)), 0, true);

                        // Written beside the old object, not over it: until the document points here, a reader still
                        // holds the old IV and tag, and those only decrypt the old bytes. The extension stays, previews read it.
                        $extension = \pathinfo($old, PATHINFO_EXTENSION);
                        $path = \dirname($old) . '/' . Id::unique() . ($extension === '' ? '' : '.' . $extension);
                        $device->write($path, new Stream($data), (string) $file->getAttribute('mimeType', ''));

                        $updates = [
                            'path' => $path,
                            'metadata' => $metadata,
                            'sizeActual' => \strlen($data),
                            'openSSLVersion' => $metadata['encryption']['version'] ?? null,
                            'openSSLCipher' => Cipher::NAME,
                            'openSSLTag' => null,
                            'openSSLIV' => null,
                        ];
                    }

                    $updated = $dbForProject->withPreserveDates(true, fn () => $dbForProject->updateDocument($collection, $file->getId(), new Document($updates)));
                } catch (\Throwable $error) {
                    Console::warning('  ' . $collection . '/' . $file->getId() . ': ' . $error->getMessage() . ', skipped');
                    if ($path !== null && $device->exists($path)) {
                        $device->delete($path);
                    }
                    continue;
                }

                // Deleted while it was being rewritten: the new object is the only thing left of it
                if ($updated->isEmpty()) {
                    if ($path !== null) {
                        $device->delete($path);
                    }
                    continue;
                }

                if ($path !== null) {
                    $device->delete($old);
                }
                $count++;
            }
        }

        if ($count > 0) {
            Console::log('  files: ' . $count);
        }

        return $count;
    }

    /**
     * Whether a raw value, or any item of an array value, was encrypted with another global key version.
     */
    private function isStale(mixed $value, string $version): bool
    {
        if (\is_array($value)) {
            return \array_any($value, fn (mixed $item) => $this->isStale($item, $version));
        }

        $envelope = $this->envelope($value);

        // A value under a project key records the master key version that wraps that key, not a global key version
        return $envelope !== null && !isset($envelope['key']) && (string) $envelope['version'] !== $version;
    }

    /**
     * Whether a raw value, or any item of an array value, is encrypted without a project key.
     */
    private function isWithoutProjectKey(mixed $value): bool
    {
        if (\is_array($value)) {
            return \array_any($value, fn (mixed $item) => $this->isWithoutProjectKey($item));
        }

        $envelope = $this->envelope($value);

        return $envelope !== null && !isset($envelope['key']);
    }

    /**
     * Whether a raw value, and every item of an array value, decrypts with the key of its recorded version.
     */
    private function decrypts(mixed $value): bool
    {
        if (\is_array($value)) {
            return \array_all($value, fn (mixed $item) => $this->decrypts($item));
        }

        $envelope = $this->envelope($value);
        if ($envelope === null) {
            return true; // Not ciphertext, nothing to lose
        }

        $key = EncryptionKey::get((string) $envelope['version']);

        return $key !== '' && OpenSSL::decrypt($envelope['data'], $envelope['method'], $key, 0, \hex2bin($envelope['iv']), \hex2bin($envelope['tag'])) !== false;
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
