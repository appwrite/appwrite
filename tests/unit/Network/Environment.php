<?php

declare(strict_types=1);

namespace Tests\Unit\Network;

use Appwrite\Network\Https;
use Appwrite\Network\InternalHosts;
use Appwrite\Network\RouterProtection;

trait Environment
{
    private const string VARIABLE_CONSOLE_URL = '_APP_CONSOLE_URL';

    private const array VARIABLES = [
        Https::VARIABLE_FORCE,
        Https::VARIABLE_ROUTER_FORCE,
        RouterProtection::VARIABLE,
        InternalHosts::VARIABLE_JOBS_ENDPOINT,
        InternalHosts::VARIABLE_MIGRATION_HOST,
        InternalHosts::VARIABLE_DOMAIN,
        InternalHosts::VARIABLE_CONSOLE_DOMAIN,
        self::VARIABLE_CONSOLE_URL,
    ];

    /**
     * @template T
     * @param array<string, ?string> $variables a null value, or a variable of VARIABLES left out, is unset
     * @param \Closure(): T $test
     * @return T
     */
    private function withEnvironment(array $variables, \Closure $test): mixed
    {
        $previous = [];
        foreach (self::VARIABLES as $name) {
            $previous[$name] = \getenv($name);
        }

        try {
            foreach (self::VARIABLES as $name) {
                $value = $variables[$name] ?? null;
                \putenv($value === null ? $name : $name . '=' . $value);
            }

            return $test();
        } finally {
            foreach ($previous as $name => $value) {
                \putenv($value === false ? $name : $name . '=' . $value);
            }
        }
    }
}
