<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Databases\Services\Http as DatabasesService;
use Appwrite\Platform\Modules\Functions\Services\Http as FunctionsService;
use Appwrite\SDK\Declaration;
use Utopia\Database\Database;
use Utopia\Platform\Action;
use Utopia\Platform\Enum;
use Utopia\Platform\Service;

/** Register documentation in service order without constructing the corresponding HTTP actions. */
final class SpecPlatform extends Appwrite
{
    /** @param array<string, list<array<string, mixed>>> $routes */
    public function __construct(private readonly array $routes)
    {
        parent::__construct();
    }

    protected function initHttp(array $services): void
    {
        foreach ($services as $service) {
            // Match the module slot, independent of the SDK namespaces it publishes.
            $prefix = 'Appwrite\\Platform\\Modules\\';
            $suffix = '\\Services\\Http';
            $class = $service::class;
            $module = \strtolower(\substr($class, \strlen($prefix), -\strlen($suffix)));
            if (!\str_starts_with($class, $prefix) || !\str_ends_with($class, $suffix)) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes[$module])) {
                // A dropped export must never fall back to PHP for a migrated module.
                if (\in_array($module, ['account', 'databases', 'messaging', 'teams', 'users'], true)) {
                    throw new \LogicException("Missing Rust $module declarations");
                }
                parent::initHttp([$service]);
                continue;
            }

            // Actions in partially migrated services are still documented by PHP, in registration order.
            if (!$service instanceof DatabasesService && !$service instanceof FunctionsService) {
                $service = new class () extends Service {
                };
                $service->setType(Service::TYPE_HTTP);
            }
            foreach ($this->routes[$module] as $definition) {
                $service->addAction($definition['name'], $this->declaration($definition));
            }
            parent::initHttp([$service]);
        }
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
            $validator = Declaration::validator($param);
            $route->param(
                $param['name'],
                $param['default'],
                $validator,
                $param['description'],
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                enum: isset($param['enum']) ? new Enum(...$param['enum']) : null,
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
            );
        }

        return $route;
    }
}
