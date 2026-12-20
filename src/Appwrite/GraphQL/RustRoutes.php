<?php

namespace Appwrite\GraphQL;

use Appwrite\SDK\Declaration;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Http\Route;
use Utopia\Platform\Enum;

/**
 * Routes of retired modules as the Rust API declares them, in the shape the GraphQL schema reads,
 * so the schema does not need the PHP route registrations.
 */
final class RustRoutes
{
    private const EXPORTER = '/usr/local/bin/appwrite-rust';

    /** @var array<string, list<array<string, mixed>>>|null */
    private static ?array $exported = null;

    /** @var array<string, list<Route>> */
    private static array $modules = [];

    /**
     * @return list<Route>
     */
    public static function users(): array
    {
        return self::module('users');
    }

    /**
     * @return list<Route>
     */
    public static function storage(): array
    {
        return self::module('storage');
    }

    /**
     * @return list<Route>
     */
    public static function module(string $name): array
    {
        return self::$modules[$name] ??= self::load($name);
    }

    /**
     * @return list<Route>
     */
    private static function load(string $module): array
    {
        if (self::$exported === null) {
            if (!\is_executable(self::EXPORTER)) {
                throw new \RuntimeException('The Rust route exporter is not installed.');
            }

            $routes = '';
            $stderr = '';
            if (Console::execute((new Command(self::EXPORTER))->argument('spec-routes'), '', $routes, $stderr) !== 0) {
                throw new \RuntimeException('Rust route export failed.');
            }

            self::$exported = \json_decode($routes, true, flags: JSON_THROW_ON_ERROR);
        }

        $definitions = self::$exported[$module] ?? [];
        if ($definitions === []) {
            throw new \RuntimeException("Missing Rust {$module} declarations.");
        }

        return \array_map(static fn (array $definition): Route => self::route($definition, $module), $definitions);
    }

    /**
     * @param array<string, mixed> $definition
     */
    private static function route(array $definition, string $module): Route
    {
        $route = new Route($definition['method'], $definition['path']);
        $route
            ->desc($definition['summary'])
            ->label('sdk', Declaration::sdk($definition))
            ->label('graphql.rust', $module);

        foreach ($definition['params'] as $param) {
            $route->param(
                $param['name'],
                $param['default'],
                Declaration::validator($param),
                $param['description'],
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
                enum: isset($param['enum']) ? new Enum(...$param['enum']) : null,
            );
        }

        return $route;
    }
}
