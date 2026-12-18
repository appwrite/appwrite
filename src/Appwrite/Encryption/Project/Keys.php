<?php

namespace Appwrite\Encryption\Project;

use Appwrite\Database\Factory;
use Appwrite\Encryption\Wrapper\Adapter as Wrapper;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Exception\Limit;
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
     * The key version a value written for a project encrypts with: the owning
     * project's `encryptionKeyVersion`. A project that has none yet (0, made
     * before project keys) gets version 1 on its first encrypted write. The
     * console has no projects row and always writes with version 1.
     *
     * @param string $project the internal id of the project that owns the row, from Factory::getProject()
     * @param string $collection the collection the row is written to
     * @param Document $document the row being written, which is the project itself for its own attributes
     *
     * @throws \RuntimeException When the project does not exist or its key cannot be created
     */
    public function current(string $project, string $collection, Document $document, ?Database $database = null): int
    {
        // A project's database carries the version its project had when the request read it, so its values need no lookup
        $metadata = $database?->getMetadata() ?? [];
        if (($metadata['projectSequence'] ?? null) === $project && ($metadata['encryptionKeyVersion'] ?? 0) > 0) {
            return (int) $metadata['encryptionKeyVersion'];
        }

        if ($project === Factory::CONSOLE_PROJECT) {
            $console = new Document(['$id' => Factory::CONSOLE_PROJECT, '$sequence' => Factory::CONSOLE_PROJECT]);
            $exists = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->id($console, 1)));

            if ($exists->isEmpty()) {
                $this->createOnce($console, 1);
            }

            return 1;
        }

        // The project's own row is being written: it carries the version, and this write stores it
        $writing = $collection === 'projects' && $document->getSequence() === $project;

        $row = $writing ? $document : $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->findOne('projects', [
            Query::equal('$sequence', [$project]),
            // Only the version: the rest of the row would run its own filters for nothing
            Query::select(['encryptionKeyVersion']),
        ]));

        if ($row->isEmpty()) {
            throw new \RuntimeException('Project ' . $project . ' not found, refusing to encrypt.');
        }

        $version = (int) $row->getAttribute('encryptionKeyVersion', 0);

        if ($version > 0) {
            return $version;
        }

        $this->createOnce($row, 1);

        if ($writing) {
            $document->setAttribute('encryptionKeyVersion', 1);
            // A bulk update writes only the shared update and the encrypted fields: record the version on its own too,
            // from 0 to 1 and no further. It runs no filters, so it cannot re-enter this one
            try {
                $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->increaseDocumentAttribute('projects', $document->getId(), 'encryptionKeyVersion', 1, 1));
            } catch (Limit) {
                // Already 1: a concurrent write recorded it
            }
        } else {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projects', $row->getId(), new Document([
                'encryptionKeyVersion' => 1,
            ])));
        }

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
     * A project whose key cannot be stored is not kept, so the id stays free to retry.
     *
     * @throws Duplicate When the project id is taken
     * @throws \RuntimeException When the master key is unavailable
     */
    public function createProject(Document $project): Document
    {
        $this->wrapper->verify();

        $created = $this->dbForPlatform->createDocument('projects', $project);
        try {
            $this->create($created, 1);
        } catch (\Throwable $error) {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->deleteDocument('projects', $created->getId()));
            throw $error;
        }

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
