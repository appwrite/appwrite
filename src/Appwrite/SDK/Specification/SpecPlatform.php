<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Account\Services\Http as AccountService;
use Appwrite\Platform\Modules\Messaging\Services\Http as MessagingService;
use Appwrite\Platform\Modules\Users\Services\Http as UsersService;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Queries\Identities;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Messages;
use Appwrite\Utopia\Database\Validator\Queries\Passkeys;
use Appwrite\Utopia\Database\Validator\Queries\Providers;
use Appwrite\Utopia\Database\Validator\Queries\Subscribers;
use Appwrite\Utopia\Database\Validator\Queries\Targets;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Appwrite\Utopia\Database\Validator\Queries\Topics;
use Appwrite\Utopia\Database\Validator\Queries\Users;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\Platform\Action;
use Utopia\Platform\Module;
use Utopia\Platform\Service;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean;
use Utopia\Validator\Text;

/** Register documentation in service order without constructing the corresponding HTTP actions. */
final class SpecPlatform extends Appwrite
{
    /** @param array<string, list<array<string, mixed>>> $routes */
    public function __construct(private readonly array $routes)
    {
        parent::__construct();
    }

    protected function teamsModule(): Module
    {
        if (empty($this->routes['teams'])) {
            throw new \LogicException('Missing Rust teams declarations');
        }

        $service = new class () extends Service {
        };
        $service->setType(Service::TYPE_HTTP);
        $paths = [];
        foreach ($this->routes['teams'] as $definition) {
            $name = $definition['name'];
            if ($service->getAction($name) !== null) {
                throw new \LogicException("Duplicate Rust teams declaration for $name");
            }
            foreach ([$definition['path'], ...$definition['aliases']] as $path) {
                // Parameter names do not distinguish two routes with the same shape.
                $key = $definition['method'] . ' ' . \preg_replace('~:[^/]+~', ':', $path);
                if (isset($paths[$key])) {
                    throw new \LogicException("Conflicting Rust teams routes for {$paths[$key]} and $name");
                }
                $paths[$key] = $name;
            }
            $service->addAction($name, $this->declaration($definition));
        }

        $module = new class () extends Module {
        };
        return $module->addService('http', $service);
    }

    protected function initHttp(array $services): void
    {
        foreach ($services as $service) {
            $module = match (true) {
                $service instanceof AccountService => 'account',
                $service instanceof MessagingService => 'messaging',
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

            $registered = [];
            foreach ($this->routes[$module] as $definition) {
                // Replacing an entry keeps its position and avoids resolving its PHP class.
                $registered[$definition['name']] = $this->declaration($definition);
                $service->addAction($definition['name'], $registered[$definition['name']]);
            }
            // A missing declaration must never compare PHP to itself.
            foreach ($service->getActions() as $name => $action) {
                // OAuth GETs participate in sign-in. QR tokens are still PHP-only.
                if ($module === 'account' && \in_array($name, [
                    'createOAuth2Session', 'getOAuth2Callback', 'getOAuth2Redirect',
                    'createOAuth2Token', 'getQRToken', 'getQRTokenStatus',
                ], true)) {
                    continue;
                }
                if (!isset($registered[$name]) && \in_array('GET', $action->getHttpMethods(), true)) {
                    throw new \LogicException("Missing Rust $module declaration for $name");
                }
            }
            parent::initHttp([$service]);
        }
    }

    /** @param array<string, mixed> $definition */
    private function method(array $definition): Method
    {
        return new Method(
            namespace: $definition['namespace'],
            group: $definition['group'],
            name: $definition['sdk'],
            description: $definition['description'],
            auth: array_map(AuthType::from(...), $definition['auth']),
            responses: array_map(fn (array $response) => new Response(...$response), $definition['responses']),
            deprecated: isset($definition['deprecated']) ? new Deprecated(...$definition['deprecated']) : null,
            requestExamples: $definition['requestExamples'] ?? [],
            public: $definition['public'] ?? true,
        );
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

        // A list label preserves the SDK order, including deprecated spellings.
        if (isset($definition['sdkAliases'])) {
            $sdk = [];
            foreach ($definition['sdkAliases'] as $alias) {
                $sdk[] = $this->method($alias + $definition);
            }
            $sdk[] = $this->method($definition);
        } else {
            $sdk = $this->method($definition);
        }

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
            $validator = match ($param['validator']) {
                'UID' => new UID(),
                'CustomId' => new CustomId(),
                'Assoc' => new Assoc(),
                'Email' => new Email(),
                'Phone' => new Phone(),
                'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
                'Redirect' => static fn ($redirectValidator) => $redirectValidator,
                'UserLabels' => new ArrayList(new Text($param['length'], allowList: [...Text::NUMBERS, ...Text::ALPHABET_UPPER, ...Text::ALPHABET_LOWER]), $param['max']),
                'Text' => new Text($param['max'], $param['min'] ?? 1),
                'Boolean' => new Boolean($param['loose'] ?? true),
                'Teams' => new Teams(),
                'Topics' => new Topics(),
                'Users' => new Users(),
                'Messages' => new Messages(),
                'Passkeys' => new Passkeys(),
                'Providers' => new Providers(),
                'Subscribers' => new Subscribers(),
                'Targets' => new Targets(),
                'Identities' => new Identities(),
                'Memberships' => new Memberships(),
                default => throw new \LogicException('Unknown SDK parameter validator'),
            };
            $route->param(
                $param['name'],
                $param['default'],
                $validator,
                $param['description'],
                $param['optional'] ?? false,
                $param['injections'] ?? [],
                deprecated: $param['deprecated'] ?? false,
                example: $param['example'] ?? '',
            );
        }

        return $route;
    }
}
