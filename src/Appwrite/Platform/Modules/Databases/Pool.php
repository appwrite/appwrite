<?php

namespace Appwrite\Platform\Modules\Databases;

use Appwrite\Database\Factory;
use Appwrite\Extend\Exception;
use Utopia\Config\Config;
use Utopia\System\System;

final class Pool
{
    public static function dsn(string $type, string $region, ?string $projectDsn): string
    {
        return match ($type) {
            DATABASE_TYPE_DOCUMENTSDB => self::select(
                type: $type,
                region: $region,
                pools: Config::getParam('pools-documentsdb', []),
                keys: System::getEnv('_APP_DATABASE_DOCUMENTSDB_KEYS', ''),
                override: System::getEnv('_APP_DATABASE_DOCUMENTSDB_OVERRIDE', ''),
            ),
            DATABASE_TYPE_VECTORSDB => self::select(
                type: $type,
                region: $region,
                pools: Config::getParam('pools-vectorsdb', []),
                keys: System::getEnv('_APP_DATABASE_VECTORSDB_KEYS', ''),
                override: System::getEnv('_APP_DATABASE_VECTORSDB_OVERRIDE', ''),
            ),
            default => empty($projectDsn)
                ? throw new Exception(Exception::GENERAL_SERVER_ERROR, "Project database DSN is required for {$type} databases")
                : $projectDsn,
        };
    }

    /**
     * @param array<string> $pools
     */
    private static function select(string $type, string $region, array $pools, string $keys, string $override): string
    {
        if ($region !== 'default') {
            $pools = \array_filter(
                \explode(',', $keys),
                fn (string $value): bool => \str_contains($value, $region)
            );
        }

        $pools = \array_values(\array_filter($pools, fn (string $value): bool => $value !== ''));

        if (empty($pools)) {
            throw new Exception(Exception::GENERAL_SERVER_ERROR, "No {$type} database pool available");
        }

        $pool = \in_array($override, $pools, true) ? $override : $pools[\array_rand($pools)];

        return Factory::projectDsn($pool);
    }
}
