<?php

namespace Appwrite\SDK\Specification;

use Appwrite\Abuse\Limit;
use Appwrite\Auth\Validator\Phone;
use Appwrite\Platform\Appwrite;
use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\Deprecated;
use Appwrite\SDK\Method;
use Appwrite\SDK\Response;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Queries\Memberships;
use Appwrite\Utopia\Database\Validator\Queries\Teams;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\UID;
use Utopia\Emails\Validator\Email;
use Utopia\Http\Http;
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

    protected function initHttp(array $services): void
    {
        foreach ($services as $service) {
            if (!$service instanceof TeamsService) {
                parent::initHttp([$service]);
                continue;
            }

            if (empty($this->routes['teams'])) {
                throw new \LogicException('Missing Rust Teams declarations');
            }

            foreach ($this->routes['teams'] as $definition) {
                $this->register($definition);
            }
        }
    }

    /** @param array<string, mixed> $definition */
    private function register(array $definition): void
    {
        $limits = [];
        foreach ($definition['limits'] as $limit) {
            $limits[] = $limit['failures']
                ? Limit::failures($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone'])
                : Limit::attempts($limit['by'], $limit['limit'], $limit['seconds'], $limit['everyone']);
        }

        $route = Http::routes($definition['method'], $definition['path'])
            ->desc($definition['summary'])
            ->label('scope', $definition['scopes'][0])
            ->label('abuse', $limits)
            ->label('sdk', new Method(
                namespace: $definition['namespace'],
                group: $definition['group'],
                name: $definition['sdk'],
                description: $definition['description'],
                auth: array_map(AuthType::from(...), $definition['auth']),
                responses: array_map(fn (array $response) => new Response(...$response), $definition['responses']),
                deprecated: isset($definition['deprecated']) ? new Deprecated(...$definition['deprecated']) : null,
                requestExamples: $definition['requestExamples'] ?? [],
            ));

        foreach ($definition['aliases'] as $alias) {
            $route->alias($alias);
        }

        foreach ($definition['params'] as $param) {
            $validator = match ($param['validator']) {
                'CustomId' => new CustomId(),
                'UID' => new UID(),
                'Text' => new Text($param['max']),
                'Roles' => new ArrayList(new Key(maxLength: $param['length']), $param['max']),
                'Boolean' => new Boolean(true),
                'Teams' => new Teams(),
                'Memberships' => new Memberships(),
                'Assoc' => new Assoc(),
                'Email' => new Email(),
                'Phone' => new Phone(),
                'Redirect' => fn ($redirectValidator) => $redirectValidator,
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
    }
}
