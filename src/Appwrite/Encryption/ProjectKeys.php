<?php

namespace Appwrite\Encryption;

use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;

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
     * The version the project's new data encrypts with. A project without a key gets
     * version 1 here, on its first write; concurrent first writes share that version.
     *
     * @throws \RuntimeException When the master key is unavailable
     */
    public function current(Document $project): int
    {
        $version = (int) $project->getAttribute('encryptionKeyVersion', 0);
        if ($version > 0) {
            return $version;
        }

        try {
            $this->create($project, 1);
        } catch (Duplicate) {
        }

        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projects', $project->getId(), new Document([
            'encryptionKeyVersion' => 1,
        ])));
        $project->setAttribute('encryptionKeyVersion', 1);

        return 1;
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
