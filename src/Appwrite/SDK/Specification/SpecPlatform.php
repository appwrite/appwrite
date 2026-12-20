<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Core;
use Appwrite\Platform\Modules\Databases\Services\Http as DatabasesService;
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
    public function __construct(private readonly array $routes, private readonly bool $reference = false)
    {
        parent::__construct();

        // The PHP reference registers ping in general.php before the first HTTP module.
        $slots = $reference ? self::RUST_ONLY : ['ping' => Core::class] + self::RUST_ONLY;
        foreach ($slots as $name => $after) {
            if (empty($this->routes[$name])) {
                throw new \LogicException("Missing Rust $name declarations");
            }
            $service = new class () extends Service {
            };
            $service->setType(Service::TYPE_HTTP);
            foreach ($this->routes[$name] as $definition) {
                $service->addAction($definition['name'], $this->declaration($definition));
            }
            $module = new class () extends Platform\Module {
            };
            $module->addService('http', $service);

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

    protected function initHttp(array $services): void
    {
        foreach ($services as $service) {
            // Match the module slot, independent of the SDK namespaces it publishes.
            $prefix = 'Appwrite\\Platform\\Modules\\';
            $suffix = '\\Services\\Http';
            $class = $service::class;
            $module = \strtolower(\substr($class, \strlen($prefix), -\strlen($suffix)));
            if ($this->reference || !\str_starts_with($class, $prefix) || !\str_ends_with($class, $suffix)) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes[$module])) {
                // A dropped export must never fall back to PHP for a migrated module.
                if (\in_array($module, ['account', 'advisor', 'alerts', 'avatars', 'databases', 'functions', 'graphql', 'messaging', 'migrations', 'organization', 'presences', 'project', 'projects', 'reviews', 'sites', 'teams', 'vcs', 'videos', 'webhooks'], true)) {
                    throw new \LogicException("Missing Rust $module declarations");
                }
                parent::initHttp([$service]);
                continue;
            }

            // Actions in partially migrated services are still documented by PHP, in registration order.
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
            if ($param['validator'] === 'AvatarCode') {
                $param = Declaration::avatarCode($param);
            }
            // PHP serializes the plan-dependent creation default as an empty object.
            // Associative JSON decoding loses the distinction between {} and [].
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
