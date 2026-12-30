<?php

namespace Appwrite\Encryption;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Storage\Encryption as FileEncryption;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Psr7\Stream;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device;

/**
 * Re-encrypts storage files stored under an older `_APP_OPENSSL_KEY_V{version}`
 * with the current one.
 */
class FileRewriter
{
    public function __construct(
        private readonly Keys $projectKeys,
        private readonly bool $commit,
        private readonly int $batch,
        private readonly int $pause,
    ) {
    }

    protected function wait(int $milliseconds): void
    {
        \usleep($milliseconds * 1000);
    }

    /**
     * Re-encrypt every file in the project's buckets stored under an older key version, returning how many there were.
     */
    public function rewrite(Document $project, Database $dbForProject, Device $device): int
    {
        $count = 0;
        $version = EncryptionKey::version();

        foreach ($dbForProject->cursor('buckets', batchSize: $this->batch) as $bucket) {
            $collection = 'bucket_' . $bucket->getSequence();
            // A bucket's metadata row can outlive its table; querying the table then throws `Collection not found`
            if ($dbForProject->findCollection($collection) === null || !$dbForProject->collectionExists($collection)) {
                continue;
            }

            $stale = [Query::isNotNull('openSSLCipher'), Query::notEqual('openSSLVersion', $version)];

            foreach ($dbForProject->cursor($collection, $stale, batchSize: $this->batch) as $file) {
                // A key wrapped by a project key is under no `_APP_OPENSSL_KEY_V*` version: it is never rewritten here.
                // A null projectKey counts, as it does for the readers.
                $metadata = $file->getAttribute('metadata', []);
                $envelope = $metadata['encryption'] ?? null;
                if ($file->getAttribute('openSSLCipher', '') === '' || (\is_array($envelope) && \array_key_exists('projectKey', $envelope))) {
                    continue;
                }

                if (!$this->commit) {
                    $count++;
                    continue;
                }

                $old = (string) $file->getAttribute('path', '');
                $path = null;

                try {
                    if ($file->getAttribute('openSSLCipher') === Cipher::NAME) {
                        // Only the file's own key is under the old version: wrap it again, the stored bytes stay as they are
                        $metadata['encryption'] = [
                            'key' => \base64_encode(FileEncryption::cipher($metadata['encryption'] ?? throw new \RuntimeException('no file key'), $this->projectKeys, $project, $file->getId())->wrap(EncryptionKey::current())),
                            'version' => $version,
                        ];
                        $updates = ['metadata' => $metadata, 'openSSLVersion' => $version];
                    } else {
                        // One envelope over the whole file: stored again the way uploads are stored now, under a key of
                        // its own, so a later rotation only has to wrap that key again
                        $metadata['encryption'] = FileEncryption::create($this->projectKeys, $project);
                        $data = FileEncryption::cipher($metadata['encryption'], $this->projectKeys, $project, $file->getId())->encrypt(new FileEncryption($file, $project, $this->projectKeys)->decrypt((string) $device->read($old)), 0, true);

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
                if ($count % $this->batch === 0 && $this->pause > 0) {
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
