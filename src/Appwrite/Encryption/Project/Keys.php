<?php

namespace Appwrite\Encryption\Project;

use Appwrite\Encryption\Slot;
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
 * With a KeyCache, rows and current versions already read in this process are
 * not read again, so a write holding the platform's only connection in its
 * transaction does not wait for another.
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
        private readonly ?KeyCache $cache = null,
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

        $row = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projectKeys', new Document([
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
        $this->keep($id, $row);

        return $row;
    }

    /**
     * The project's unwrapped key for a version. Hold it only for the current request.
     *
     * @throws \RuntimeException When the version does not exist or does not unwrap
     */
    public function get(Document $project, int $version): string
    {
        $id = $this->id($project, $version);
        $cached = $this->cache?->row($id);
        $row = $cached === null
            ? $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $id))
            : new Document([...$cached, 'algorithm' => self::ALGORITHM]);

        if ($row->isEmpty()) {
            throw new \RuntimeException('Project key ' . $id . ' not found.');
        }

        $key = $this->unwrap($row, $this->context((string) $project->getSequence(), $version));
        if ($cached === null) {
            $this->keep($id, $row);
        }

        return $key;
    }

    /**
     * Wrap every stored key still under an older master key version again with
     * the version new wraps use, so the older one can be removed. Only
     * `wrappedKey` and `wrapperVersion` change: the keys, and everything
     * encrypted with them, stay. A row that does not open is left as it is.
     *
     * @return array<string, string> Row id => why it was left, for each row left on its older version
     * @throws \RuntimeException When the master key new wraps use is unavailable
     */
    public function rewrapAll(int $batch = 100): array
    {
        $this->wrapper->verify();

        return $this->dbForPlatform->getAuthorization()->skip(function () use ($batch): array {
            $skipped = [];

            foreach ($this->dbForPlatform->cursor('projectKeys', [Query::notEqual('wrapperVersion', $this->wrapper->getVersion()), Query::orderAsc('$sequence')], batchSize: $batch) as $row) {
                try {
                    $this->rewrap($row);
                } catch (\RuntimeException $error) {
                    // Never dropped: configuring its master key version again and re-running moves it
                    $skipped[$row->getId()] = $error->getMessage();
                }
            }

            return $skipped;
        });
    }

    /**
     * @throws \RuntimeException When the row's master key version is unavailable or does not open it
     */
    private function rewrap(Document $row): void
    {
        // The row's own project and version: a re-wrapped key stays bound to the same ones
        $context = $this->context((string) $row->getAttribute('projectInternalId', ''), (int) $row->getAttribute('version', 0));
        $wrapped = $this->wrapper->wrap($this->unwrap($row, $context), $context);

        // The key itself is unchanged, so the row keeps its $updatedAt
        $this->dbForPlatform->withPreserveDates(true, fn () => $this->dbForPlatform->updateDocument('projectKeys', $row->getId(), new Document([
            'wrappedKey' => $wrapped,
            'wrapperVersion' => $this->wrapper->getVersion(),
            '$updatedAt' => $row->getUpdatedAt(),
        ])));
    }

    /**
     * How many key rows each older master key version still wraps. Removing a
     * master key version listed here makes those projects' keys unreadable.
     *
     * @return array<string, int> Master key version => rows
     */
    public function pendingRewraps(int $batch = 100): array
    {
        return $this->dbForPlatform->getAuthorization()->skip(function () use ($batch): array {
            $counts = [];

            foreach ($this->dbForPlatform->cursor('projectKeys', [Query::notEqual('wrapperVersion', $this->wrapper->getVersion())], batchSize: $batch) as $row) {
                $version = (string) $row->getAttribute('wrapperVersion', '');
                $counts[$version] = ($counts[$version] ?? 0) + 1;
            }

            \ksort($counts, SORT_NATURAL);

            return $counts;
        });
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
     * The key version a value written to the slot encrypts with: the owning
     * project's `encryptionKeyVersion`. A project that has none yet (0, made
     * before project keys) gets version 1 on its first encrypted write. The
     * console has no projects row and always writes with version 1.
     *
     * @param Document $document the row being written, which is the project itself for its own attributes
     *
     * @throws \RuntimeException When the project does not exist or its key cannot be created
     */
    public function current(Slot $slot, Document $document): int
    {
        if ($slot->projectInternalId === Slot::CONSOLE) {
            $console = new Document(['$id' => Slot::CONSOLE, '$sequence' => Slot::CONSOLE]);
            if ($this->cache?->row($this->id($console, 1)) !== null) {
                return 1;
            }

            $exists = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->id($console, 1)));

            if ($exists->isEmpty()) {
                $this->createOnce($console, 1);
            } else {
                $this->keep($this->id($console, 1), $exists);
            }

            return 1;
        }

        // The project's own row is being written: it carries the version, and this write stores it
        $writing = $slot->collection === 'projects' && $document->getSequence() === $slot->projectInternalId;

        $cached = $writing ? null : $this->cache?->version($slot->projectInternalId);
        if ($cached !== null) {
            return $cached;
        }

        $project = $writing ? $document : $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->findOne('projects', [
            Query::equal('$sequence', [$slot->projectInternalId]),
            // Only the version: the rest of the row would run its own filters for nothing
            Query::select(['encryptionKeyVersion']),
        ]));

        if ($project->isEmpty()) {
            throw new \RuntimeException('Project ' . $slot->projectInternalId . ' not found, refusing to encrypt.');
        }

        $version = (int) $project->getAttribute('encryptionKeyVersion', 0);

        if ($version > 0) {
            $this->cache?->keepVersion($slot->projectInternalId, $version);

            return $version;
        }

        $this->createOnce($project, 1);

        if ($writing) {
            $document->setAttribute('encryptionKeyVersion', 1);
        } else {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projects', $project->getId(), new Document([
                'encryptionKeyVersion' => 1,
            ])));
        }

        $this->cache?->keepVersion($slot->projectInternalId, 1);

        return 1;
    }

    /**
     * Store a new project row with its first key, version 1.
     *
     * The row's encrypted attributes are bound to its internal id, which it
     * only has once inserted, so the key is created after the insert. The
     * encrypted attributes a new project starts with are empty defaults,
     * which the `encrypt` filter stores as they are.
     *
     * @throws Duplicate When the project id is taken
     */
    public function createProject(Document $project): Document
    {
        $created = $this->dbForPlatform->createDocument('projects', $project);
        $this->create($created, 1);

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projects', $created->getId(), new Document([
            'encryptionKeyVersion' => 1,
        ])));
    }

    /**
     * Create a version unless a concurrent write already did; a version is never replaced.
     */
    private function createOnce(Document $project, int $version): void
    {
        try {
            $this->create($project, $version);
        } catch (Duplicate) {
        }
    }

    /**
     * Keep a row for the process, wrapped, once it is known to be for this server's cipher.
     */
    private function keep(string $id, Document $row): void
    {
        if ($row->getAttribute('algorithm') === self::ALGORITHM) {
            $this->cache?->keepRow($id, [
                'wrappedKey' => (string) $row->getAttribute('wrappedKey', ''),
                'wrapper' => (string) $row->getAttribute('wrapper', ''),
                'wrapperVersion' => (string) $row->getAttribute('wrapperVersion', ''),
            ]);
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
