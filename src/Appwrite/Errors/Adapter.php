<?php

namespace Appwrite\Errors;

/**
 * A backend that stores error events and their per-issue aggregates.
 *
 * Events are written and read by the Rust errors module and worker; the PHP
 * side owns only the schema, so it is created at boot like the other stores.
 */
abstract class Adapter
{
    abstract public function setup(): void;

    /** @return array<string, mixed> */
    abstract public function healthCheck(): array;
}
