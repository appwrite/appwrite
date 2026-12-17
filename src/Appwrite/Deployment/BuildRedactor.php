<?php

namespace Appwrite\Deployment;

use Appwrite\Auth\EncryptionKey;
use Utopia\Database\Document;

/**
 * Masks one build's logs as they arrive.
 *
 * The build receives its secrets when it is submitted; the logs are masked
 * later, with the variables as they are then. Values once seen are never
 * dropped, so a secret rotated or deleted mid-build stays masked. A secret
 * that changed before the first read is the gap: its submitted value, which
 * the build may print, is no longer known. The build is submitted with a
 * fingerprint of its secrets (see Redaction::fingerprint()); when the first
 * read does not match it, the build's output is withheld behind one notice.
 */
final class BuildRedactor
{
    /** @var list<string> */
    private array $values = [];

    private bool $read = false;

    private bool $hidden = false;

    private bool $noticed = false;

    /**
     * @param string $fingerprint The fingerprint the build was submitted with; empty for a build submitted before fingerprints, whose output is masked with what is read
     */
    public function __construct(private readonly string $fingerprint)
    {
    }

    /**
     * Take in the build's function or site, and its deployment, as they are read now.
     */
    public function observe(Document $resource, Document $deployment): void
    {
        if (!$this->read) {
            $this->read = true;
            $this->hidden = $this->fingerprint !== '' && !$this->matches($resource, $deployment);
        }

        if (!$resource->isEmpty()) {
            $this->values = \array_values(\array_unique([...$this->values, ...Redaction::secrets($resource, $deployment)]));
        }
    }

    /**
     * Whether the build's secrets are as submitted, under any accepted server
     * secret, so rotating the key alone does not withhold the output.
     */
    private function matches(Document $resource, Document $deployment): bool
    {
        foreach (\array_unique([EncryptionKey::current(), ...EncryptionKey::accepted()]) as $secret) {
            if (Redaction::fingerprint($resource, $deployment, $secret) === $this->fingerprint) {
                return true;
            }
        }

        return false;
    }

    /**
     * The chunk as it may be stored: secrets masked, or, once the output is
     * withheld, the notice the first time and nothing after.
     */
    public function redact(string $chunk): string
    {
        if ($this->hidden) {
            if ($this->noticed) {
                return '';
            }
            $this->noticed = true;

            return Redaction::HIDDEN;
        }

        return Redaction::redact($chunk, $this->values);
    }
}
