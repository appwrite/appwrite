<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
use Appwrite\Network\RouterProtection;

trait Environment
{
    private const array VARIABLES = [
        Https::VARIABLE_FORCE,
        RouterProtection::VARIABLE,
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
    ];

    /**
     * @param array<string, string> $variables the variables of VARIABLES left out are unset
     * @param \Closure(): void $test
     */
    private function withEnvironment(array $variables, \Closure $test): void
    {
        $previous = [];
        foreach (self::VARIABLES as $name) {
            $previous[$name] = \getenv($name);
        }

        try {
            foreach (self::VARIABLES as $name) {
                \putenv(\array_key_exists($name, $variables) ? $name . '=' . $variables[$name] : $name);
            }

            $test();
        } finally {
            foreach ($previous as $name => $value) {
                \putenv($value === false ? $name : $name . '=' . $value);
            }
        }
    }
}
