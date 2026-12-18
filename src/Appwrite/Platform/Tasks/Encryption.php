<?php

namespace Appwrite\Platform\Tasks;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Database\Provisioner;
use Appwrite\Encryption\Project\Keys;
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
 */
class Encryption extends Action
{
    public static function getName(): string
    {
        return 'encryption';
    }

    public function __construct()
    {
        $this
            ->desc('Re-encrypt stored data with the current _APP_OPENSSL_KEY_CURRENT version')
            ->param('commit', false, new Boolean(true), 'Write the re-encrypted values. Without it, only count them.', true)
            ->param('after', '', new Text(36, 0), 'Resume after this project ID, the last one a previous run reported done.', true)
            ->param('batch', 100, new Range(1, 1000), 'Documents read per query.', true)
            ->param('only', '', new WhiteList(['', 'documents', 'files', 'keys'], true), 'Re-encrypt only stored documents or only storage files. With `keys`, create key version 1 for the console and every project without one, and re-encrypt nothing.', true)
            ->inject('dbForPlatform')
            ->inject('getProjectDB')
            ->inject('databaseFactory')
            ->inject('projectKeys')
            ->callback($this->action(...));
    }

    /**
     * @param callable(Document): Database $getProjectDB
     * @param (callable(Document): Device)|null $getDeviceForFiles
     */
    public function action(bool|string $commit, string $after, int|string $batch, string $only, Database $dbForPlatform, callable $getProjectDB, Provisioner $databaseFactory, Keys $projectKeys, ?callable $getDeviceForFiles = null): void
    {
        $documents = $only !== 'files';
        $files = $only !== 'documents';
        $getDeviceForFiles ??= fn (Document $project): Device => getDevice(APP_STORAGE_UPLOADS . '/app-' . $project->getId());
        $commit = \strval($commit) === 'true' || $commit === true;
        $batch = (int) $batch;

        if ($only === 'keys') {
            $this->keys($dbForPlatform, $projectKeys, $after, $commit, $batch);
            return;
        }

        $version = EncryptionKey::version();

        if (EncryptionKey::current() === '') {
            Console::error('_APP_OPENSSL_KEY_V' . $version . ' is not configured.');
            Console::exit(1);
            return;
        }

        Console::info(($commit ? 'Re-encrypting' : 'Counting (dry run)') . ' values not encrypted with key version ' . $version);

        $collections = Config::getParam('collections', []);
        $total = 0;

        if ($after === '') {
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
                return;
            }
            $queries[] = Query::cursorAfter($last);
        }

        foreach ($dbForPlatform->cursor('projects', $queries, batchSize: $batch) as $project) {
            $dbForProject = $getProjectDB($project);
            $count = 0;

            if ($files) {
                $count += $this->files($dbForProject, $getDeviceForFiles($project), $project, $projectKeys, $version, $commit, $batch);
            }

            if (!$documents) {
                $total += $count;
                Console::log('Project ' . $project->getId() . ' done, ' . $count . ' documents');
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
            Console::log('Project ' . $project->getId() . ' done, ' . $count . ' documents');
        }

        Console::success(($commit ? 'Re-encrypted ' : 'Found ') . $total . ' documents with values under an older key version');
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
     * Re-encrypt one collection's encrypted attributes, returning how many documents held an older version.
     */
    private function collection(Database $database, string $collection, string $version, bool $commit, int $batch): int
    {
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
        $cursor = null;

        do {
            $queries = [Query::orderAsc('$sequence'), Query::limit($batch)];
            if ($cursor !== null) {
                $queries[] = Query::cursorAfter($cursor);
            }

            // Raw, so each value still shows the key version it was encrypted with
            $documents = $database->skipFilters(fn () => $database->find($collection, $queries));

            foreach ($documents as $raw) {
                $stale = \array_values(\array_filter($keys, fn (string $key) => $this->isStale($raw->getAttribute($key), $version)));
                if ($stale === []) {
                    continue;
                }

                if (!$commit) {
                    $count++;
                    continue;
                }

                // Locked from read to write, so a client update in between is not overwritten
                // with the value read here. Writing through the encrypt filter stores the current version.
                $written = $database->withTransaction(function () use ($database, $collection, $raw, $stale): bool {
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

                if ($written) {
                    $count++;
                }
            }

            $cursor = \end($documents) ?: null;
        } while (\count($documents) === $batch);

        if ($count > 0) {
            Console::log('  ' . $collection . ': ' . $count);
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
                        $metadata['encryption'] = FileEncryption::create();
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
                            'openSSLVersion' => $version,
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
     * Whether a raw value, or any item of an array value, was encrypted with another key version.
     */
    private function isStale(mixed $value, string $version): bool
    {
        if (\is_array($value)) {
            return \array_any($value, fn (mixed $item) => $this->isStale($item, $version));
        }

        $envelope = $this->envelope($value);

        return $envelope !== null && (string) $envelope['version'] !== $version;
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
     * @return array{data: string, method: string, iv: string, tag: string, version: string|int}|null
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
