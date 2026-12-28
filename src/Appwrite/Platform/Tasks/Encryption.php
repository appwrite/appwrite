<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Wrapper\Env;
use Appwrite\OpenSSL\OpenSSL;
use Appwrite\Storage\Encryption as FileEncryption;
use Utopia\Config\Config;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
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
 * `key` onto its project's key. Values that already name a key are left as
 * they are. A project needs its key first: `migrate` creates it. File keys
 * stay on the server key, so only documents move. `--projectId` moves one project alone.
 *
 * Run it only once every server in every region reads and writes values under
 * project keys: an older one cannot open what it moves.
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

    /** What creates a missing project key */
    private const string CREATE_KEYS = 'run `migrate` first';

    /** Cloud's backup schedules: they name their project by `projectId` only */
    public const string SCHEDULE_BACKUP = 'backup';

    /** @var array<string, int> Values left on the global key because no project owns their row, per collection */
    private array $unowned = [];

    /** @var array<string, int> Values left on the global key because their row's project was deleted, per collection */
    private array $orphaned = [];

    /** @var array<string, int> Rows that could not be rewritten safely, per collection */
    private array $skipped = [];

    private string $to = self::TO_CURRENT_VERSION;

    /** Tells which project owns a platform row */
    private Database $dbForPlatform;

    private int $pause = 0;

    public static function getName(): string
    {
        return 'encryption';
    }

    public function __construct()
    {
        $this
            ->desc('Re-encrypt stored data with the current _APP_OPENSSL_KEY_CURRENT version, or move it onto project keys')
            ->param('commit', false, new Boolean(true), 'Write the re-encrypted values. Without it, only count them.', true)
            ->param('after', '', new Text(36, 0), 'Resume after this project ID, the last one a previous run reported done.', true)
            ->param('projectId', '', new Text(36, 0), 'With --to=project-keys, move only this project\'s values: not the console\'s, nor any other project\'s. Not with --after.', true)
            ->param('batch', 100, new Range(1, 1000), 'Documents read per query.', true)
            ->param('only', '', new WhiteList(['', 'documents', 'files'], true), 'Re-encrypt only stored documents or only storage files.', true)
            ->param('to', self::TO_CURRENT_VERSION, new WhiteList([self::TO_CURRENT_VERSION, self::TO_PROJECT_KEYS], true), 'What to re-encrypt onto: the current _APP_OPENSSL_KEY version, or each project\'s own key for stored values that have none yet (documents only: file keys stay on the server key). Projects without a key are skipped and fail the run: run migrate first.', true)
            ->param('pause', 100, new Range(0, 60000), 'Milliseconds to wait after each batch of documents that wrote something, and after every --batch files rewritten, so one project never floods its database or storage.', true)
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('databaseFactory')
            ->inject('projectKeys')
            ->callback($this->action(...));
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @param (callable(Document): Device)|null $getDeviceForFiles
     * @return int How many documents, or moving onto project keys values, were found or re-encrypted
     */
    public function action(bool|string $commit, string $after, string $projectId, int|string $batch, string $only, string $to, int|string $pause, Database $dbForPlatform, callable $getProjectDB, Provisioner $databaseFactory, Keys $projectKeys, ?callable $getDeviceForFiles = null): int
    {
        $moving = $to === self::TO_PROJECT_KEYS;
        $documents = \in_array($only, ['', 'documents'], true);
        // File keys stay on the server key until every server's storage opens one under a project key
        $files = !$moving && \in_array($only, ['', 'files'], true);
        $getDeviceForFiles ??= fn (Document $project): Device => getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId());
        $commit = \strval($commit) === 'true' || $commit === true;
        $batch = (int) $batch;
        $version = EncryptionKey::version();
        $this->to = $to;
        $this->dbForPlatform = $dbForPlatform;
        $this->pause = (int) $pause;
        $this->unowned = [];
        $this->orphaned = [];
        $this->skipped = [];

        $unit = $moving ? ' values' : ' documents';

        if ($projectId !== '') {
            // The rotation walks the platform rows of every project at once
            if (!$moving) {
                throw new \RuntimeException('--projectId needs --to=' . self::TO_PROJECT_KEYS . '. Nothing was read.');
            }
            if ($after !== '') {
                throw new \RuntimeException('Give --after or --projectId, not both. Nothing was read.');
            }
        }

        if ($moving && $only === 'files') {
            Console::error('File keys stay on the server key: --to=project-keys moves documents only.');
            Console::exit(1);
            return 0;
        }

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
            if (EncryptionKey::current() === '') {
                Console::error('_APP_OPENSSL_KEY_V' . $version . ' is not configured.');
                Console::exit(1);
                return 0;
            }
            Console::info(($commit ? 'Re-encrypting' : 'Counting (dry run)') . ' values not encrypted with key version ' . $version);
        }

        $region = System::getEnv('_APP_REGION', 'default');
        $queries = [
            Query::equal('region', [$region]),
            Query::orderAsc('$sequence'),
        ];

        if ($projectId !== '') {
            $project = $dbForPlatform->getDocument('projects', $projectId);
            if ($project->isEmpty()) {
                throw new \RuntimeException('Project ' . $projectId . ' given to --projectId was not found. Nothing was moved.');
            }
            // The walk covers this region only: it would pass over the project and report success
            if ($project->getAttribute('region') !== $region) {
                throw new \RuntimeException('Project ' . $projectId . ' given to --projectId is in region ' . $project->getAttribute('region') . ', not ' . $region . '. Nothing was moved.');
            }
            $queries[] = Query::equal('$id', [$projectId]);
            Console::info('Only project ' . $projectId);
        }

        $collections = Config::getParam('collections', []);
        $total = 0;
        // Moving needs each project's key, which only project creation and `migrate` make
        $keyless = [];

        if ($after === '' && $projectId === '' && $moving && $documents) {
            try {
                $projectKeys->current(Owner::CONSOLE_PROJECT);
                $consoleKeyed = true;
            } catch (\RuntimeException) {
                $consoleKeyed = false;
            }
            if (!$consoleKeyed) {
                $keyless[] = Owner::CONSOLE_PROJECT;
                Console::warning('Project console has no key, skipped: ' . self::CREATE_KEYS);
            } else {
                // The console's own users and what signs them in move onto the console's key; the platform
                // rows of projects are left to each project below
                foreach (\array_keys($collections['console'] ?? []) as $collection) {
                    $total += $this->collection($dbForPlatform, $collection, $version, $commit, $batch, owner: Owner::CONSOLE_PROJECT);
                }
                Console::log('Project console done');
            }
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
                if ((int) $project->getAttribute('encryptionKeyVersion', 0) < 1) {
                    $keyless[] = $project->getId();
                    Console::warning('Project ' . $project->getId() . ' has no key, skipped: ' . self::CREATE_KEYS);
                    continue;
                }

                if ($documents) {
                    foreach ($this->platformRows($project) as [$collection, $owned]) {
                        $count += $this->collection($dbForPlatform, $collection, $version, $commit, $batch, $owned, $project->getSequence());
                    }
                }
            }

            if ($files) {
                $count += $this->files($dbForProject, $getDeviceForFiles($project), $project, $projectKeys, $version, $commit, $batch);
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

                // A dedicated database keeps the server key: it has no project key to move onto
                if ($moving && Owner::isDedicated($dbForDatabase)) {
                    continue;
                }

                foreach ($dbForProject->cursor('database_' . $database->getSequence(), batchSize: $batch) as $table) {
                    $count += $this->collection($dbForDatabase, 'database_' . $database->getSequence() . '_collection_' . $table->getSequence(), $version, $commit, $batch);
                }
            }

            $total += $count;
            Console::log('Project ' . $project->getId() . ' done, ' . $count . $unit);
        }

        if ($moving) {
            // Anything left on the server key fails the run, so one that ends well means none was
            $left = [];
            if ($keyless !== []) {
                $left[] = \count($keyless) . ' projects have no key, nothing of theirs was moved: ' . \implode(', ', $keyless) . '. ' . \ucfirst(self::CREATE_KEYS) . '.';
            }
            if ($this->skipped !== []) {
                $left[] = \array_sum($this->skipped) . ' rows were skipped, nothing in them was moved: ' . $this->list($this->skipped) . '. Each is logged above as `skipped`: repair it, then run this again.';
            }
            if ($this->unowned !== []) {
                $left[] = \array_sum($this->unowned) . ' values have no owning project and stay on the server key: ' . $this->list($this->unowned) . '.';
            }

            // No key is left to move them onto, so running it again would not help: told, but no failure
            if ($this->orphaned !== []) {
                $this->warn(\array_sum($this->orphaned) . ' values belong to deleted projects and stay on the server key: ' . $this->list($this->orphaned) . '.');
            }

            $summary = ($commit ? 'Moved ' : 'Found ') . $total . ' values without a project key';
            if ($left !== []) {
                Console::warning($summary . ', not complete');
                foreach ($left as $reason) {
                    Console::error($reason);
                }
                throw new \RuntimeException(\implode(' ', $left));
            }
            Console::success($summary);

            return $total;
        }

        Console::success(($commit ? 'Re-encrypted ' : 'Found ') . $total . ' documents with values under an older key version');

        return $total;
    }

    /**
     * @param array<string, int> $counts
     */
    private function list(array $counts): string
    {
        return \implode(', ', \array_map(fn (string $collection, int $count) => $collection . ' ' . $count, \array_keys($counts), $counts));
    }

    protected function warn(string $message): void
    {
        Console::warning($message);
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
    private function collection(Database $database, string $collection, string $version, bool $commit, int $batch, array $owned = [], ?string $owner = null): int
    {
        $moving = $this->to === self::TO_PROJECT_KEYS;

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
            $queries = [...$owned, Query::orderAsc('$sequence'), Query::limit($batch)];
            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            // Raw, so each value still shows the key version it was encrypted with
            $documents = $database->skipFilters(fn () => $database->find($collection, $queries));

            foreach ($documents as $raw) {
                [$stale, $values] = $this->stale($raw, $keys, $version);
                if ($stale === []) {
                    $plain = $commit && $moving ? $this->unencrypted($raw, $keys) : null;
                    // A platform row is read on the console's walk too: only its owner's walk tells of it, or the console's when it has none
                    if ($plain !== null && ($owner === null || ($this->owner($database, $collection, [$plain], $raw) ?? Owner::CONSOLE_PROJECT) === $owner)) {
                        Console::warning('  ' . $collection . '/' . $raw->getId() . ': ' . $plain . ' does not decrypt, skipped');
                        $this->skipped[$collection] = ($this->skipped[$collection] ?? 0) + 1;
                    }
                    continue;
                }

                if ($moving && \in_array($collection, self::EXPIRING, true) && $raw->getAttribute('expire') !== null) {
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

                if (!$commit) {
                    $count += $values;
                    continue;
                }

                // Locked from read to write, so a client update in between is not overwritten
                // with the value read here. Writing through the encrypt filter stores the current version.
                $write = fn (): int => $database->withTransaction(function () use ($database, $collection, $raw, $keys, $others, $version): int {
                    $locked = $database->skipFilters(fn () => $database->getDocument($collection, $raw->getId(), forUpdate: true));
                    // A client may have written the row since it was listed: only what is still stale is written
                    [$stale, $values] = $this->stale($locked, $keys, $version);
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
                $rewritten = $moving ? $database->silent($write) : $write();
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
        } while (\count($documents) === $batch);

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
                // A key wrapped by a project key is under no `_APP_OPENSSL_KEY_V*` version: it is never rewritten here.
                // A null projectKey counts, as it does for the readers.
                $metadata = $file->getAttribute('metadata', []);
                $envelope = $metadata['encryption'] ?? null;
                if ($file->getAttribute('openSSLCipher', '') === '' || (\is_array($envelope) && \array_key_exists('projectKey', $envelope))) {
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
                            'key' => \base64_encode(FileEncryption::cipher($metadata['encryption'] ?? throw new \RuntimeException('no file key'), $projectKeys, $project, $file->getId())->wrap(EncryptionKey::current())),
                            'version' => $version,
                        ];
                        $updates = ['metadata' => $metadata, 'openSSLVersion' => $version];
                    } else {
                        // One envelope over the whole file: stored again the way uploads are stored now, under a key of
                        // its own, so a later rotation only has to wrap that key again
                        $metadata['encryption'] = FileEncryption::create($projectKeys, $project);
                        $data = FileEncryption::cipher($metadata['encryption'], $projectKeys, $project, $file->getId())->encrypt(new FileEncryption($file, $project, $projectKeys)->decrypt((string) $device->read($old)), 0, true);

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

                // As for documents: a wait after each batch of files written
                if ($count % $batch === 0 && $this->pause > 0) {
                    $this->wait($this->pause);
                }
            }
        }

        if ($count > 0) {
            Console::log('  files: ' . $count);
        }

        return $count;
    }

    /**
     * The attributes of a raw row to re-encrypt, and how many that counts as: moving counts values, each item of
     * an array apart, and rotating counts documents.
     *
     * @param list<string> $keys
     * @return array{0: list<string>, 1: int}
     */
    private function stale(Document $raw, array $keys, string $version): array
    {
        if ($this->to !== self::TO_PROJECT_KEYS) {
            $stale = \array_values(\array_filter($keys, fn (string $key) => $this->isStale($raw->getAttribute($key), $version)));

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
    private function isStale(mixed $value, string $version): bool
    {
        if (\is_array($value)) {
            return \array_any($value, fn (mixed $item) => $this->isStale($item, $version));
        }

        $envelope = $this->envelope($value);

        // A value under a project key is under no global key version
        return $envelope !== null && !\array_key_exists('key', $envelope) && (string) $envelope['version'] !== $version;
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
