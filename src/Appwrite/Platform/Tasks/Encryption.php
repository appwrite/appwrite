<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\CachePurge;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Project\Owner;
use Appwrite\Encryption\Rewriter;
use Appwrite\Encryption\Wrapper\Env;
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
 *
 * With `--purge` it re-encrypts nothing and only deletes this region's cached copies
 * of rows that may hold encrypted values, as older releases cached them decrypted.
 * Run it once no server on such a release is left, and again after a rollback.
 */
class Encryption extends Action
{
    public const string TO_CURRENT_VERSION = 'current-version';

    public const string TO_PROJECT_KEYS = 'project-keys';

    /** Cloud's backup schedules: they name their project by `projectId` only */
    public const string SCHEDULE_BACKUP = 'backup';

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
            ->param('batch', 100, new Range(1, 1000), 'Documents read per query, or with --purge cached keys asked for per scan.', true)
            ->param('only', '', new WhiteList(['', 'documents', 'files'], true), 'Re-encrypt only stored documents or only storage files.', true)
            ->param('to', self::TO_CURRENT_VERSION, new WhiteList([self::TO_CURRENT_VERSION, self::TO_PROJECT_KEYS], true), 'What to re-encrypt onto: the current _APP_OPENSSL_KEY version, or each project\'s own key for stored values that have none yet (documents only: file keys stay on the server key). Projects without a key are skipped and fail the run: run migrate first.', true)
            ->param('pause', 100, new Range(0, 60000), 'Milliseconds to wait after each batch of documents that wrote something, and after every --batch files rewritten, so one project never floods its database or storage. With --purge, after each batch of cached keys that deleted something.', true)
            ->param('purge', false, new Boolean(true), 'Only delete the cached copies of rows that may hold encrypted values, in this region; they are cached again when next read. Without --commit=true, only count them. Not with --after, --projectId, --only or --to=project-keys; --to=current-version is the default, so it is ignored.', true)
            ->param('pattern', '', new WhiteList(['', CachePurge::DOCUMENTS, CachePurge::LISTS], true), 'With --purge, delete only cached documents or only cached lists of rows.', true)
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('databaseFactory')
            ->inject('projectKeys')
            ->callback($this->action(...));
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @param (callable(Document): Device)|null $getDeviceForFiles
     * @param (callable(): CachePurge)|null $getCachePurge
     * @return int How many documents, or moving onto project keys values, or with --purge cached keys, were found or written
     */
    public function action(bool|string $commit, string $after, string $projectId, int|string $batch, string $only, string $to, int|string $pause, Database $dbForPlatform, callable $getProjectDB, Provisioner $databaseFactory, Keys $projectKeys, ?callable $getDeviceForFiles = null, bool|string $purge = false, string $pattern = '', ?callable $getCachePurge = null): int
    {
        // Before anything else, as this needs no key and reads no row
        if (\strval($purge) === 'true' || $purge === true) {
            if ($after !== '' || $projectId !== '' || $only !== '' || $to !== self::TO_CURRENT_VERSION) {
                throw new \RuntimeException('--purge does not re-encrypt: give it without --after, --projectId, --only and --to. Nothing was deleted.');
            }
            // Another server than the default holds the cache: an empty one would look like a finished purge
            if ($getCachePurge === null && System::getEnv('_APP_CONNECTIONS_CACHE', '') !== '') {
                throw new \RuntimeException('--purge only knows the cache at _APP_REDIS_HOST, and _APP_CONNECTIONS_CACHE names another. Nothing was deleted.');
            }
            $getCachePurge ??= fn (): CachePurge => new CachePurge([$this->connect()], Config::getParam('collections', []));

            return $getCachePurge()->run(\strval($commit) === 'true' || $commit === true, $pattern, (int) $batch, (int) $pause);
        }
        if ($pattern !== '') {
            throw new \RuntimeException('--pattern needs --purge. Nothing was read.');
        }

        $moving = $to === self::TO_PROJECT_KEYS;
        $documents = \in_array($only, ['', 'documents'], true);
        // File keys stay on the server key until every server's storage opens one under a project key
        $files = !$moving && \in_array($only, ['', 'files'], true);
        $getDeviceForFiles ??= fn (Document $project): Device => getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId());
        $commit = \strval($commit) === 'true' || $commit === true;
        $batch = (int) $batch;
        $version = EncryptionKey::version();
        $this->pause = (int) $pause;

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

        $rewriter = new Rewriter($dbForPlatform, $databaseFactory, $projectKeys, $moving, $commit, $batch, (int) $pause);
        $total = 0;

        if ($after === '' && $projectId === '' && $moving && $documents) {
            if ($rewriter->hasKey(new Document(['$id' => Owner::CONSOLE_PROJECT]))) {
                $total += $rewriter->console();
                Console::log('Project console done');
            }
        }

        if ($after === '' && !$moving) {
            if ($documents) {
                $total += $rewriter->console();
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

            // Moving needs the project's key, which only project creation and `migrate` make
            if ($moving && !$rewriter->hasKey($project)) {
                continue;
            }

            if ($files) {
                $count += $this->files($dbForProject, $getDeviceForFiles($project), $project, $projectKeys, $version, $commit, $batch);
            }

            if (!$documents) {
                $total += $count;
                Console::log('Project ' . $project->getId() . ' done, ' . $count . $unit);
                continue;
            }

            $count += $rewriter->project($project, $dbForProject);

            $total += $count;
            Console::log('Project ' . $project->getId() . ' done, ' . $count . $unit);
        }

        if ($moving) {
            // Anything left on the server key fails the run, so one that ends well means none was
            $left = $rewriter->left();

            // No key is left to move them onto, so running it again would not help: told, but no failure
            $orphaned = $rewriter->orphaned();
            if ($orphaned !== null) {
                Console::warning($orphaned);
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
     * The server the cache is on. The cache itself cannot list its keys.
     */
    private function connect(): \Redis
    {
        $timeout = (float) System::getEnv('_APP_REDIS_TIMEOUT', 3);
        $redis = new \Redis();
        $redis->connect(System::getEnv('_APP_REDIS_HOST', 'redis'), (int) System::getEnv('_APP_REDIS_PORT', '6379'), $timeout);
        $redis->setOption(\Redis::OPT_READ_TIMEOUT, $timeout);

        $password = System::getEnv('_APP_REDIS_PASS', '');
        if ($password !== '') {
            $redis->auth(\array_values(\array_filter([System::getEnv('_APP_REDIS_USER', ''), $password])));
        }

        return $redis;
    }

    protected function wait(int $milliseconds): void
    {
        \usleep($milliseconds * 1000);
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
}
