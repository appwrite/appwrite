<?php

// Utopia\Geo\Database is registered by the utopia PHP extension (crates/extension). This file only
// declares it for static analysis and editors; it is never loaded.

namespace Utopia\Geo;

/**
 * The country and continent of an IP address, from the database embedded in the extension
 * (DB-IP's IP to Country Lite, CC BY 4.0): no service, no file and no I/O.
 */
final class Database
{
    /**
     * Its methods are static: constructing it throws.
     *
     * @throws \Exception
     */
    public function __construct()
    {
    }

    /**
     * The country and continent of `$ip`, or `null` for an address no country is known for (a
     * private, reserved or unallocated one) and for a string that is not an IP address.
     *
     * @return ?array{countryCode: string, continentCode: string} ISO 3166-1 alpha-2, in upper case
     */
    public static function lookup(string $ip): ?array
    {
    }

    /**
     * The month of the embedded database, as `2026-12`.
     */
    public static function edition(): string
    {
    }

    /**
     * The credit the database's licence asks of whoever shows or uses what `lookup()` answers.
     */
    public static function attribution(): string
    {
    }
}
