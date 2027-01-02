<?php

namespace Appwrite\GraphQL;

use Appwrite\Platform\Retired;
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

    /** @var list<Route> */
    private static array $edition = [];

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
     * The routes retired one by one in modules that keep other PHP routes.
     *
     * @return list<Route>
     */
    public static function retired(): array
    {
        $entries = [];
        foreach (Retired::routes() as $entry) {
            $module = \explode('/', $entry)[2];
            if (!\in_array($module, Retired::MODULES, true)) {
                $entries[$module][$entry] = true;
            }
        }

        $routes = [];
        foreach ($entries as $module => $retired) {
            // Only the listed declarations are converted: a module's other ones need not be convertible.
            \array_push($routes, ...self::load($module, $retired));
        }

        return $routes;
    }

    /**
     * Names the edition's own routes for the schema, before the server starts: of the declarations
     * in `$file`, in the exporter's format, only `$names`, each as `GET /v1/users/usage`.
     *
     * @param list<string> $names
     */
    public static function extend(string $file, array $names): void
    {
        $contents = \is_readable($file) ? \file_get_contents($file) : false;
        if ($contents === false) {
            throw new \RuntimeException("Cannot read the route declarations in {$file}.");
        }

        $declared = [];
        foreach (\json_decode($contents, true, flags: JSON_THROW_ON_ERROR) as $module => $definitions) {
            foreach ($definitions as $definition) {
                $declared[$definition['method'] . ' ' . $definition['path']] = [$definition, $module];
            }
        }

        $routes = [];
        foreach ($names as $name) {
            if (!isset($declared[$name])) {
                throw new \RuntimeException("Missing the declaration of {$name} in {$file}.");
            }
            $routes[] = self::route(...$declared[$name]);
        }

        self::$edition = $routes;
    }

    /**
     * @return list<Route>
     */
    public static function edition(): array
    {
        return self::$edition;
    }

    /**
     * @param array<string, true>|null $only the declarations to convert, as `METHOD path`; all of them when null
     * @return list<Route>
     */
    private static function load(string $module, ?array $only = null): array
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

        if ($only !== null) {
            $definitions = \array_values(\array_filter($definitions, static fn (array $definition): bool => isset($only[$definition['method'] . ' ' . $definition['path']])));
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
            if (\str_contains($param['description'], '{codes}')) {
                $cards = \json_decode((string) \file_get_contents(\dirname(__DIR__, 3) . '/app/config/avatars/credit-cards.json'), true, flags: JSON_THROW_ON_ERROR);
                $param['description'] = \str_replace('{codes}', \implode(', ', \array_keys($cards)), $param['description']);
            }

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
