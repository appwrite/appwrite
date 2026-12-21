<?php

namespace Appwrite\Encryption\Project;

use Appwrite\Encryption\Wrapper\Adapter as Wrapper;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;

/**
 * Each project's data keys: random, versioned, and stored only wrapped, one
 * `projectKeys` row per version under the id `{projectInternalId}-{version}`.
 * Reads are a `getDocument` by that id, so the document cache holds the
 * wrapped rows; an unwrapped key is returned to the caller and kept nowhere.
 */
final class Keys
{
    public const string ALGORITHM = 'aes-256-gcm';

    public const string STATUS_ACTIVE = 'active';

    public const string STATUS_DECRYPT_ONLY = 'decrypt-only';

    private const int KEY_LENGTH = 32;

    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly Wrapper $wrapper,
    ) {
    }

    /**
     * Generate the project's key for a version and store it wrapped. A version
     * that already exists is never replaced.
     *
     * @return Document The stored row, holding only the wrapped key
     * @throws \InvalidArgumentException When the version is below 1; 0 means the project has no key
     * @throws \RuntimeException When the master key is unavailable
     * @throws \Utopia\Database\Exception\Duplicate When the version already exists
     */
    public function create(Document $project, int $version): Document
    {
        if ($version < 1) {
            throw new \InvalidArgumentException('Project key versions start at 1.');
        }

        $id = $this->id($project, $version);
        $wrapped = $this->wrapper->wrap(\random_bytes(self::KEY_LENGTH), $this->context((string) $project->getSequence(), $version));

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projectKeys', new Document([
            '$id' => $id,
            'projectInternalId' => $project->getSequence(),
            'projectId' => $project->getId(),
            'version' => $version,
            'wrappedKey' => $wrapped,
            'wrapper' => $this->wrapper->getName(),
            'wrapperVersion' => $this->wrapper->getVersion(),
            'algorithm' => self::ALGORITHM,
            'status' => self::STATUS_ACTIVE,
            'retiredAt' => null,
        ])));
    }

    /**
     * The project's unwrapped key for a version. Hold it only for the current request.
     *
     * @throws \RuntimeException When the version does not exist or does not unwrap
     */
    public function get(Document $project, int $version): string
    {
        $id = $this->id($project, $version);
        $row = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $id));

        if ($row->isEmpty()) {
            throw new \RuntimeException('Project key ' . $id . ' not found.');
        }

        return $this->unwrap($row, $this->context((string) $project->getSequence(), $version));
    }

    private function unwrap(Document $row, string $context): string
    {
        if ($row->getAttribute('wrapper') !== $this->wrapper->getName()) {
            throw new \RuntimeException('Project key ' . $row->getId() . ' is wrapped by ' . $row->getAttribute('wrapper') . ', not ' . $this->wrapper->getName() . '.');
        }

        // The row names the cipher its key is for; one this server does not know is refused, never guessed
        if ($row->getAttribute('algorithm') !== self::ALGORITHM) {
            throw new \RuntimeException('Project key ' . $row->getId() . ' is for ' . $row->getAttribute('algorithm') . ', which this server does not support.');
        }

        return $this->wrapper->unwrap(
            $row->getAttribute('wrappedKey', ''),
            (string) $row->getAttribute('wrapperVersion', ''),
            $context,
        );
    }

    /**
     * The key version a value written for a project encrypts with: the owning
     * project's `encryptionKeyVersion`, or 1 for the console, which has no
     * projects row. Only reads: a project gets its key when it is created, or
     * from `bin/encryption --only=keys` if it was made before project keys.
     *
     * @param string $project the internal id of the project that owns the row, from Owner::getProject()
     * @param Database|null $database the handle the row is written through; a project's carries its version
     *
     * @throws \RuntimeException When the project does not exist or has no key, refusing to encrypt
     */
    public function current(string $project, ?Database $database = null): int
    {
        if ($project === Owner::CONSOLE_PROJECT) {
            $console = new Document(['$id' => Owner::CONSOLE_PROJECT, '$sequence' => Owner::CONSOLE_PROJECT]);
            if ($this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->id($console, 1)))->isEmpty()) {
                throw new \RuntimeException('Project console has no encryption key version, refusing to encrypt.');
            }

            return 1;
        }

        // A project's database carries the version its project had when the request read it, so its values need no lookup
        $metadata = $database?->getMetadata() ?? [];
        if (($metadata['projectSequence'] ?? null) === $project && ($metadata['encryptionKeyVersion'] ?? 0) > 0) {
            return (int) $metadata['encryptionKeyVersion'];
        }

        $row = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->findOne('projects', [
            Query::equal('$sequence', [$project]),
            // Only the version: the rest of the row would run its own filters for nothing
            Query::select(['encryptionKeyVersion']),
        ]));

        if ($row->isEmpty()) {
            throw new \RuntimeException('Project ' . $project . ' not found, refusing to encrypt.');
        }

        $version = (int) $row->getAttribute('encryptionKeyVersion', 0);

        if ($version < 1) {
            throw new \RuntimeException('Project ' . $project . ' has no encryption key version, refusing to encrypt.');
        }

        return $version;
    }

    /**
     * Give a project created before key version 1 was made with it that key, then set its
     * `encryptionKeyVersion` to 1, in one platform transaction that locks the project row first. A
     * project that is gone is skipped. A key version 1 that already exists is kept if it opens, so a
     * second call finishes an interrupted one. The console has no project row: only its key is made.
     * Without commit it makes the same checks and writes nothing, so a dry run reports what a commit would.
     *
     * @return bool False when the project no longer exists
     * @throws \UnexpectedValueException When key version 1 exists and does not open; it is never replaced
     */
    public function backfill(Document $project, bool $commit = true): bool
    {
        if ($project->getId() === 'console') {
            $this->ensure($project, $commit);

            return true;
        }

        if (!$commit) {
            $stored = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projects', $project->getId()));
            if ($stored->isEmpty()) {
                return false;
            }

            $this->ensure($stored, false);

            return true;
        }

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->withTransaction(function () use ($project): bool {
            // Locked until its key and version are written, so a delete waits or wins
            $locked = $this->dbForPlatform->getDocument('projects', $project->getId(), forUpdate: true);
            if ($locked->isEmpty()) {
                return false;
            }

            $this->ensure($locked, true);

            if ((int) $locked->getAttribute('encryptionKeyVersion', 0) < 1) {
                $this->dbForPlatform->updateDocument('projects', $locked->getId(), new Document([
                    'encryptionKeyVersion' => 1,
                ]));
            }

            return true;
        }));
    }

    /**
     * Create key version 1, or check that the one already stored opens. Without commit, only check,
     * including that the master key can wrap a new key.
     *
     * @throws \UnexpectedValueException When key version 1 exists and does not open
     */
    private function ensure(Document $project, bool $commit): void
    {
        // Read before the insert: a duplicate insert would abort the surrounding transaction on PostgreSQL
        $row = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->id($project, 1)));
        if ($row->isEmpty()) {
            if ($commit) {
                try {
                    $this->create($project, 1);

                    return;
                } catch (Duplicate) {
                    // Another server created it since the read: check it as an existing key. Only the console, outside
                    // a transaction, can race here; a project's backfill holds its row lock.
                }
            } else {
                // Wrap a throwaway key, so a master key the commit cannot use fails here too
                $this->wrapper->wrap(\random_bytes(self::KEY_LENGTH), $this->context((string) $project->getSequence(), 1));

                return;
            }
        }

        try {
            $this->get($project, 1);
        } catch (\RuntimeException $error) {
            throw new \UnexpectedValueException('Key version 1 of project ' . $project->getId() . ' exists and does not open.', previous: $error);
        }
    }

    private function id(Document $project, int $version): string
    {
        if ($project->getSequence() === null || $project->getSequence() === '') {
            throw new \RuntimeException('Project has no internal id.');
        }

        return $project->getSequence() . '-' . $version;
    }

    /**
     * Binds a wrapped key to its project and version. Reads take them from the
     * request rather than the row, so a row copied under another id does not unwrap.
     */
    private function context(string $projectInternalId, int $version): string
    {
        return 'appwrite/project-key/1|' . $projectInternalId . '|' . $version;
    }
}
