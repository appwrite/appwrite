<?php

namespace Appwrite\Encryption;

/**
 * An encrypted value that did not decrypt, held as it is stored. It is not a string, so each use
 * of it fails on its own, and writing it back stores the same bytes: a read failure never erases it.
 */
final class Withheld
{
    public function __construct(private readonly string $stored)
    {
    }

    /**
     * The value exactly as stored, for writing it back unchanged.
     */
    public function getStored(): string
    {
        return $this->stored;
    }
}
