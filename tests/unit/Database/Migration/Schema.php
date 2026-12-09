<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

/**
 * The collections and alert resources this repository's config files define,
 * read from the files rather than the runtime config, which an app built on
 * top of this one replaces with its own superset.
 */
final class Schema
{
    private const string CONFIG = __DIR__ . '/../../../../app/config';

    /** @var array<string, array<string, mixed>>|null */
    private static ?array $collections = null;

    /** @var array<string, mixed>|null */
    private static ?array $alerts = null;

    /**
     * @return array<string, array<string, mixed>>
     */
    public static function collections(): array
    {
        return self::$collections ??= include self::CONFIG . '/collections.php';
    }

    /**
     * @return array<string, mixed>
     */
    public static function alerts(): array
    {
        return self::$alerts ??= include self::CONFIG . '/alerts.php';
    }
}
