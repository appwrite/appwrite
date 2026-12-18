<?php

namespace Appwrite\Storage;

use Appwrite\Auth\EncryptionKey;
use Appwrite\Encryption\Project\Keys;
use Appwrite\Extend\Exception;
use Appwrite\OpenSSL\OpenSSL;
use Utopia\Compression\Compression;
use Utopia\Database\Document;
use Utopia\Storage\Cipher;
use Utopia\Storage\Device;
use Utopia\Storage\Exception\StorageException;

/**
 * How a stored file is encrypted. Files written before segmented encryption
 * keep one AES-128-GCM envelope over the whole file. Segmented files have
 * their own random key, kept wrapped in the file's internal metadata: by the
 * project's key (`{key, projectKey}`), or, for files written before
 * project keys and for the console, by `_APP_OPENSSL_KEY_V*` (`{key, version}`).
 */
final readonly class Encryption
{
    /**
     * How a project key wraps a file key: the project key's own algorithm, which Keys enforces.
     */
    public const string METHOD = Keys::ALGORITHM;

    /**
     * The fields of an envelope wrapped by a project key.
     */
    private const array FIELDS = ['key', 'projectKey'];

    private const int KEY_LENGTH = 32;

    private const int IV_LENGTH = 12;

    private const int TAG_LENGTH = 16;

    /**
     * @param Document $bucket the bucket the file was read from
     * @param Document $project the project the bucket belongs to
     */
    public function __construct(
        private Document $file,
        private Document $bucket,
        private Document $project,
        private Keys $projectKeys,
    ) {
    }

    /**
     * A new key for the file, wrapped with the project's current key, as stored in file metadata.
     * The console has no project key, so its files' keys are wrapped with `_APP_OPENSSL_KEY_V*`.
     *
     * @return array{key: string, projectKey: string}|array{key: string, version: string}
     */
    public static function create(Keys $projectKeys, Document $project, Document $bucket, string $fileId): array
    {
        if ($project->getId() === 'console') {
            $master = EncryptionKey::current();
            if ($master === '') {
                throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Encryption key is not configured. Please configure _APP_OPENSSL_KEY_V' . EncryptionKey::version() . ' in .env file.');
            }

            return [
                'key' => \base64_encode(Cipher::generate()->wrap($master)),
                'version' => EncryptionKey::version(),
            ];
        }

        return self::wrap(\random_bytes(self::KEY_LENGTH), $projectKeys, $project, $bucket, $fileId);
    }

    /**
     * The same file key, moved from `_APP_OPENSSL_KEY_V*` to the project's current key, as stored in file
     * metadata. The file's bytes stay as they are. An envelope already wrapped by a project key, and any
     * envelope of the console, which has no project key, is returned as it is.
     *
     * @param array{key: string, version?: string, projectKey?: string} $envelope
     * @return array{key: string, version?: string, projectKey?: string}
     */
    public static function rewrap(array $envelope, Keys $projectKeys, Document $project, Document $bucket, string $fileId): array
    {
        if (isset($envelope['projectKey']) || $project->getId() === 'console') {
            return $envelope;
        }

        $wrapped = \base64_decode($envelope['key'], true);
        $master = EncryptionKey::get($envelope['version'] ?? '');
        // As Cipher::wrap() seals it: nonce | key | tag, under the SHA-256 of the master key, authenticated with the cipher's name
        $key = $wrapped === false || $master === '' || \strlen($wrapped) !== self::IV_LENGTH + self::KEY_LENGTH + self::TAG_LENGTH ? false : \openssl_decrypt(
            \substr($wrapped, self::IV_LENGTH, self::KEY_LENGTH),
            self::METHOD,
            \hash('sha256', $master, true),
            OPENSSL_RAW_DATA,
            \substr($wrapped, 0, self::IV_LENGTH),
            \substr($wrapped, -self::TAG_LENGTH),
            Cipher::NAME,
        );
        if ($key === false) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to unwrap the key of file ' . $fileId . '. Please check _APP_OPENSSL_KEY_V' . ($envelope['version'] ?? '') . ' in .env file.');
        }

        return self::wrap($key, $projectKeys, $project, $bucket, $fileId);
    }

    /**
     * @return array{key: string, projectKey: string}
     */
    private static function wrap(#[\SensitiveParameter] string $key, Keys $projectKeys, Document $project, Document $bucket, string $fileId): array
    {
        try {
            // The project's key for new data, created on its first write as for every other encrypted value
            $version = $projectKeys->current($project->getSequence(), 'bucket_' . $bucket->getSequence(), $project);
            $projectKey = $projectKeys->get($project, $version);
        } catch (\RuntimeException $error) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to load the project key: ' . $error->getMessage());
        }

        $iv = \random_bytes(self::IV_LENGTH);
        $tag = '';
        $wrapped = \openssl_encrypt($key, self::METHOD, $projectKey, OPENSSL_RAW_DATA, $iv, $tag, self::context($project, $bucket, $fileId), self::TAG_LENGTH);
        if ($wrapped === false) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to wrap the file key.');
        }

        return [
            'key' => \base64_encode($iv . $wrapped . $tag),
            'projectKey' => $project->getSequence() . ':' . $version,
        ];
    }

    /**
     * The file's key, unwrapped from its envelope. A key wrapped by a project key only opens for the
     * project, bucket and file it was created for.
     *
     * @param array{key: string, version?: string, projectKey?: string} $envelope
     */
    public static function cipher(array $envelope, Keys $projectKeys, Document $project, Document $bucket, string $fileId): Cipher
    {
        if (isset($envelope['projectKey'])) {
            return self::unwrap($envelope, $projectKeys, $project, $bucket, $fileId);
        }

        $wrapped = \base64_decode($envelope['key'], true);
        $master = EncryptionKey::get($envelope['version'] ?? '');
        if ($wrapped !== false && $master !== '') {
            try {
                return Cipher::unwrap($wrapped, $master);
            } catch (StorageException) {
            }
        }

        throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to unwrap the file key. Please check _APP_OPENSSL_KEY_V' . ($envelope['version'] ?? '') . ' in .env file.');
    }

    /**
     * True for segmented files stored without compression, which can be read by range.
     */
    public function isSegmented(): bool
    {
        return $this->file->getAttribute('openSSLCipher') === Cipher::NAME
            && $this->file->getAttribute('algorithm', Compression::NONE) === Compression::NONE;
    }

    /**
     * Decrypt the whole stored file, in either format.
     */
    public function decrypt(string $data): string
    {
        $cipher = $this->file->getAttribute('openSSLCipher');

        if ($cipher === Cipher::NAME) {
            return $this->open()->decrypt($data, 0, true);
        }

        $decrypted = OpenSSL::decrypt(
            $data,
            $cipher,
            EncryptionKey::get((string) $this->file->getAttribute('openSSLVersion')),
            0,
            \hex2bin($this->file->getAttribute('openSSLIV')),
            \hex2bin($this->file->getAttribute('openSSLTag'))
        );

        if ($decrypted === false) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Failed to decrypt file ' . $this->file->getId());
        }

        return $decrypted;
    }

    public function range(Device $device, int $start, int $end): string
    {
        return $this->open()->range($device, $this->path(), $this->size(), $start, $end);
    }

    /**
     * @param callable(string): void $sink
     */
    public function stream(Device $device, callable $sink): void
    {
        $this->open()->stream($device, $this->path(), $this->size(), $sink);
    }

    public function copy(Device $from, Device $to, string $target, string $contentType): void
    {
        $this->open()->copy($from, $this->path(), $this->size(), $to, $target, $contentType, APP_LIMIT_UPLOAD_CHUNK_SIZE);
    }

    private function open(): Cipher
    {
        return self::cipher(
            $this->file->getAttribute('metadata', [])['encryption'] ?? throw new Exception(Exception::GENERAL_SERVER_ERROR, 'File ' . $this->file->getId() . ' has no encryption key'),
            $this->projectKeys,
            $this->project,
            $this->bucket,
            $this->file->getId(),
        );
    }

    /**
     * @param array{key: string, projectKey: string} $envelope
     */
    private static function unwrap(array $envelope, Keys $projectKeys, Document $project, Document $bucket, string $fileId): Cipher
    {
        $unexpected = \array_diff(\array_keys($envelope), self::FIELDS);
        if ($unexpected !== []) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to unwrap the key of file ' . $fileId . ': its envelope has unexpected fields: ' . \implode(', ', $unexpected) . '.');
        }

        [$sequence, $version] = \explode(':', $envelope['projectKey'], 2) + ['', ''];
        if ($sequence !== (string) $project->getSequence() || !\ctype_digit($version)) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to unwrap the key of file ' . $fileId . ': it is not wrapped by a key of this project.');
        }

        try {
            $projectKey = $projectKeys->get($project, (int) $version);
        } catch (\RuntimeException $error) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to load the project key: ' . $error->getMessage());
        }

        $bytes = \base64_decode($envelope['key'], true);
        $key = $bytes === false || \strlen($bytes) !== self::IV_LENGTH + self::KEY_LENGTH + self::TAG_LENGTH ? false : \openssl_decrypt(
            \substr($bytes, self::IV_LENGTH, self::KEY_LENGTH),
            self::METHOD,
            $projectKey,
            OPENSSL_RAW_DATA,
            \substr($bytes, 0, self::IV_LENGTH),
            \substr($bytes, -self::TAG_LENGTH),
            self::context($project, $bucket, $fileId),
        );

        if ($key === false) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, 'Unable to unwrap the key of file ' . $fileId . ' with project key ' . $envelope['projectKey'] . '.');
        }

        return new Cipher($key);
    }

    /**
     * Binds a wrapped file key to the project, bucket and file it was created for, all ids that never
     * change, taken from where the file is read rather than from its row.
     */
    private static function context(Document $project, Document $bucket, string $fileId): string
    {
        return 'appwrite/file-key/1|' . $project->getSequence() . '|' . $bucket->getSequence() . '|' . $fileId;
    }

    private function path(): string
    {
        return $this->file->getAttribute('path', '');
    }

    private function size(): int
    {
        return (int) $this->file->getAttribute('sizeOriginal', 0);
    }
}
