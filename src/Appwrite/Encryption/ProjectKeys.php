<?php

namespace Appwrite\Encryption;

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
final class ProjectKeys
{
    public const string ALGORITHM = 'aes-256-gcm';

    public const string STATUS_ACTIVE = 'active';

    public const string STATUS_DECRYPT_ONLY = 'decrypt-only';

    private const int KEY_LENGTH = 32;

    public function __construct(
        private readonly Database $dbForPlatform,
        private readonly KeyWrapper $wrapper,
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
        $wrapped = $this->wrapper->wrap(\random_bytes(self::KEY_LENGTH), $this->context($project, $version));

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

        if ($row->getAttribute('wrapper') !== $this->wrapper->getName()) {
            throw new \RuntimeException('Project key ' . $id . ' is wrapped by ' . $row->getAttribute('wrapper') . ', not ' . $this->wrapper->getName() . '.');
        }

        return $this->wrapper->unwrap(
            $row->getAttribute('wrappedKey', ''),
            (string) $row->getAttribute('wrapperVersion', ''),
            $this->context($project, $version),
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
            $exists = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->id($console, 1)));

            if ($exists->isEmpty()) {
                $this->createOnce($console, 1);
            }

            return 1;
        }

        // The project's own row is being written: it carries the version, and this write stores it
        $writing = $slot->collection === 'projects' && $document->getSequence() === $slot->projectInternalId;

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

        return 1;
    }

    /**
     * Store a new project row with its first key, version 1.
     *
     * Encrypted attributes are bound to the project's internal id, which the
     * row only has once it is inserted. So the row is inserted with those
     * attributes unencrypted, then they are encrypted and the key version set,
     * in one transaction: no reader ever sees the row before it is encrypted.
     *
     * @throws Duplicate When the project id is taken
     */
    public function createProject(Document $project): Document
    {
        $cipher = new ProjectCipher($this);
        $encrypted = [];
        foreach ($this->dbForPlatform->getCollection('projects')->attributes() as $attribute) {
            if (\in_array('encrypt', $attribute->filters, true)) {
                $encrypted[] = $attribute->key;
            }
        }

        $id = $this->dbForPlatform->withTransaction(function () use ($project, $cipher, $encrypted) {
            $created = $this->dbForPlatform->skipFilters(fn () => $this->dbForPlatform->createDocument('projects', $project), ['encrypt']);
            $this->create($created, 1);

            $update = new Document(['encryptionKeyVersion' => 1]);
            foreach ($encrypted as $key) {
                $value = $created->getAttribute($key);
                if ($value === null) {
                    continue;
                }
                // The json filter runs before encrypt, so the plaintext is the JSON text
                $plaintext = \is_array($value) || $value instanceof \stdClass ? \json_encode($value, JSON_THROW_ON_ERROR) : (string) $value;
                $update->setAttribute($key, $cipher->encrypt($plaintext, new Slot($created->getSequence(), 'projects', $key), 1, $this->wrapper->getVersion()));
            }

            $this->dbForPlatform->skipFilters(fn () => $this->dbForPlatform->updateDocument('projects', $created->getId(), $update), ['encrypt']);

            return $created->getId();
        });

        // Read back through the filter once committed, as every later reader will
        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projects', $id));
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
     * Binds a wrapped key to its project and version, taken from the request
     * rather than the row, so a row copied under another id does not unwrap.
     */
    private function context(Document $project, int $version): string
    {
        return 'appwrite/project-key/1|' . $project->getSequence() . '|' . $version;
    }
}
