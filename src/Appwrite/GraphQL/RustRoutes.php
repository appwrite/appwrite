<?php

namespace Appwrite\GraphQL;

use Appwrite\SDK\Declaration;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Http\Route;
use Utopia\Platform\Enum;

/**
 * The Users routes as the Rust API declares them, in the shape the GraphQL schema reads, so
 * the schema does not need the PHP route registrations.
 */
final class RustRoutes
{
    private const EXPORTER = '/usr/local/bin/appwrite-rust';

    /** @var list<Route>|null */
    private static ?array $users = null;

    /**
     * @return list<Route>
     */
    public static function users(): array
    {
        return self::$users ??= self::load();
    }

    /**
     * @return list<Route>
     */
    private static function load(): array
    {
        if (!\is_executable(self::EXPORTER)) {
            throw new \RuntimeException('The Rust route exporter is not installed.');
        }

        $routes = '';
        $stderr = '';
        if (Console::execute((new Command(self::EXPORTER))->argument('spec-routes'), '', $routes, $stderr) !== 0) {
            throw new \RuntimeException('Rust route export failed.');
        }

        $definitions = \json_decode($routes, true, flags: JSON_THROW_ON_ERROR)['users'] ?? [];
        if ($definitions === []) {
            throw new \RuntimeException('Missing Rust users declarations.');
        }

        return \array_map(self::route(...), $definitions);
    }

    /**
     * @param array<string, mixed> $definition
     */
    private static function route(array $definition): Route
    {
        $route = new Route($definition['method'], $definition['path']);
        $route
            ->desc($definition['summary'])
            ->label('sdk', Declaration::sdk($definition))
            ->label('graphql.rust', true);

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
