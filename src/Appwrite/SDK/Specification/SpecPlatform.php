<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Tokens\Module as TokensModule;
use Appwrite\SDK\Declaration;
use Utopia\Platform;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Service;
use Utopia\System\System;

/** Register documentation in service order without constructing the corresponding HTTP actions. */
final class SpecPlatform extends Appwrite
{
    /**
     * Modules whose PHP code is gone, each documented in the slot after the module named here.
     *
     * @var array<string, class-string<Platform\Module>>
     */
    public const array RUST_ONLY = ['users' => TokensModule::class];

    /**
     * @param array<string, list<array<string, mixed>>> $routes
     * @param bool $reference Document every module that still has PHP code from PHP, for comparison.
     */
    public function __construct(array $routes, bool $reference = false)
    {
        parent::__construct();

        // Contract tests register only the exported declarations. The reference
        // keeps the PHP module order and fills in services retired from PHP.
        if (!$reference) {
            $this->modules = \array_map($this->moduleFromRoutes(...), \array_values($routes));
            return;
        }

        foreach (self::RUST_ONLY as $name => $after) {
            if (empty($routes[$name])) {
                throw new \LogicException("Missing Rust $name declarations");
            }
            $module = $this->moduleFromRoutes($routes[$name]);

            $position = null;
            foreach ($this->modules as $index => $registered) {
                if ($registered instanceof $after) {
                    $position = $index + 1;
                }
            }
            if ($position === null) {
                throw new \LogicException("Missing module before Rust $name declarations");
            }
            \array_splice($this->modules, $position, 0, [$module]);
        }
    }

    /** @param list<array<string, mixed>> $routes */
    private function moduleFromRoutes(array $routes): Platform\Module
    {
        $service = new class () extends Service {
        };
        $service->setType(Service::TYPE_HTTP);
        foreach ($routes as $definition) {
            $service->addAction($definition['name'], $this->declaration($definition));
        }

        $module = new class () extends Platform\Module {
        };
        $module->addService('http', $service);

        return $module;
    }

    /** @param array<string, mixed> $definition */
    private function declaration(array $definition): Action
    {
        $limits = [];
        foreach ($definition['limits'] as $limit) {
            $limits[] = $limit['failures']
                ? Limit::failures($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone'])
                : Limit::attempts($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone']);
        }

        $sdk = Declaration::sdk($definition);

        $route = new class () extends Action {
        };
        $route->setHttpMethod($definition['method'])
            ->setHttpPath($definition['path'])
            ->callback(static fn () => throw new \LogicException('Documentation only'))
            ->desc($definition['summary'])
            ->label('scope', count($definition['scopes']) === 1 ? $definition['scopes'][0] : $definition['scopes'])
            ->label('abuse', $limits)
            ->label('sdk', $sdk);

        foreach ($definition['aliases'] as $alias) {
            $route->httpAlias($alias);
        }

        foreach ($definition['params'] as $param) {
            if ($param['validator'] === 'AvatarCode') {
                $param = Declaration::avatarCode($param);
            }
            // PHP serializes the plan-dependent creation default as an empty object.
            // Associative JSON decoding loses the distinction between {} and [].
            if ($param['validator'] === 'FileSize' && $param['default'] === []) {
                $param['default'] = static fn (array $plan) => empty($plan['fileSize']) ? (int) System::getEnv('_APP_STORAGE_LIMIT', 0) : $plan['fileSize'] * 1000 * 1000;
            }
            if ($param['validator'] === 'ComputeSpecification' && $param['default'] === []) {
                $param['default'] = new \stdClass();
            }
            $validator = Declaration::validator($param);
            $route->param(
                $param['name'],
                $param['validator'] === 'Region' ? System::getEnv('_APP_REGION', $param['default']) : $param['default'],
                $validator,
                $param['description'],
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                skipValidation: $param['skipValidation'] ?? false,
                aliases: $param['aliases'] ?? [],
                enum: isset($param['enum']) ? new Enum(...$param['enum']) : null,
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
            );
        }

        return $route;
    }
}
