<?php

namespace Appwrite\Encryption\Wrapper;

/**
 * Seals project keys under a master key that never encrypts data itself.
 * Moving to another wrapper or master key version re-wraps the key rows; it
 * never re-encrypts the data those keys protect.
 */
interface Adapter
{
    /**
     * Name stored on each key row, so a row is unwrapped by the wrapper that sealed it.
     */
    public function getName(): string;

    /**
     * Master key version new wraps use, stored on each key row.
     */
    public function getVersion(): string;

    /**
     * Seal a key. The context is authenticated, not stored, and unwrap must be given the same one.
     *
     * @throws \RuntimeException When the master key is unavailable
     */
    public function wrap(#[\SensitiveParameter] string $key, string $context): string;

    /**
     * Open a key sealed under the given master key version.
     *
     * @throws \RuntimeException When the master key is unavailable or the wrapped key does not open with it and the context
     */
    public function unwrap(string $wrapped, string $version, string $context): string;

    /**
     * Check the master key new wraps use is available.
     *
     * @throws \RuntimeException
     */
    public function verify(): void;
}
