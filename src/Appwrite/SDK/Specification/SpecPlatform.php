<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Account\Services\Http as AccountService;
use Appwrite\Platform\Modules\Databases\Services\Http as DatabasesService;
use Appwrite\Platform\Modules\Messaging\Services\Http as MessagingService;
use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\Platform\Modules\Users\Services\Http as UsersService;
use Appwrite\SDK\Declaration;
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
            $module = match (true) {
                $service instanceof AccountService => 'account',
                $service instanceof DatabasesService => 'databases',
                $service instanceof MessagingService => 'messaging',
                $service instanceof TeamsService => 'teams',
                $service instanceof UsersService => 'users',
                default => null,
            };
            if ($module === null) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes[$module])) {
                throw new \LogicException("Missing Rust $module declarations");
            }

            // Preserve registration order for database actions still documented by PHP.
            if (!$service instanceof DatabasesService) {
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
