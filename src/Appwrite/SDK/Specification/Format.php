<?php

namespace Appwrite\SDK\Specification;

use Appwrite\SDK\Method;
use Appwrite\Utopia\Response\Model;
use Utopia\DI\Container;
use Utopia\Http\Route;
use Utopia\OpenAPI\Model\Composition;
use Utopia\OpenAPI\Model\ParameterLocation;

abstract class Format
{
    protected Container $container;

    /**
     * @var array<Route>
     */
    protected array $routes;

    /**
     * @var array<Model>
     */
    protected array $models;

    protected array $services;

    /**
     * Security schemes per SDK platform, in `Specs::getPlatforms()` order.
     *
     * @var array<string, array<string, array<string, mixed>>>
     */
    protected array $keys;

    /**
     * Number of example credentials per SDK platform.
     *
     * @var array<string, int>
     */
    protected array $authCounts;

    /**
     * Platform the document is filtered to, or null for the canonical document.
     */
    protected ?string $platform;
    protected array $params = [
        'name' => '',
        'description' => '',
        'endpoint' => 'https://localhost',
        'endpoint.docs' => 'https://<REGION>.cloud.appwrite.io/v1',
        'version' => '1.0.0',
        'terms' => '',
        'support.email' => '',
        'support.url' => '',
        'contact.name' => '',
        'contact.email' => '',
        'contact.url' => '',
        'license.name' => '',
        'license.url' => '',
    ];

    public function __construct(Container $container, array $services, array $routes, array $models, array $keys, array $authCounts, ?string $platform)
    {
        $this->container = $container;
        $this->services = $services;
        $this->routes = $routes;
        $this->models = $models;
        $this->keys = $keys;
        $this->authCounts = $authCounts;
        $this->platform = $platform;
    }

    /**
     * Security schemes of this document, each carrying the platforms whose SDK
     * offers it: the platform's own schemes, or for the canonical document the
     * union in platform order where the first definition wins.
     *
     * @return array<string, array<string, mixed>>
     */
    protected function getSecuritySchemes(): array
    {
        $schemes = [];

        foreach ($this->keys as $platform => $platformSchemes) {
            if ($this->platform !== null && $platform !== $this->platform) {
                continue;
            }

            foreach ($platformSchemes as $name => $scheme) {
                if (($scheme['location'] ?? '') === ParameterLocation::PATH->value) {
                    continue;
                }
                $schemes[$name] ??= $scheme;
                $schemes[$name]['x-appwrite']['platforms'][] = $platform;
            }
        }

        return $schemes;
    }

    /**
     * Get Name.
     *
     * Get format name
     *
     * @return string
     */
    abstract public function getName(): string;

    /**
     * Parse
     *
     * Parses Appwrite App to given format
     *
     * @return array
     */
    abstract public function parse(): array;

    /**
     * Set Param.
     *
     * Set param value
     *
     * @param string $key
     * @param string $value
     *
     * @return self
     */
    public function setParam(string $key, string $value): self
    {
        $this->params[$key] = $value;

        return $this;
    }

    /**
     * Get Param.
     *
     * Get param value
     *
     * @param string $key
     * @param string $default
     *
     * @return string
     */
    public function getParam(string $key, string $default = ''): string
    {
        return $this->params[$key] ?? $default;
    }

    /**
     * @return array<string, mixed>
     */
    protected function getArrayItemsSchema(mixed $example): array
    {
        if (\is_string($example)) {
            $decoded = \json_decode($example, true);
            if (\is_array($decoded)) {
                $example = $decoded;
            }
        }

        if (!\is_array($example) || empty($example)) {
            return ['type' => 'object'];
        }

        foreach ($example as $item) {
            if ($item === null) {
                continue;
            }

            if (\is_array($item)) {
                if (!\array_is_list($item)) {
                    return [
                        'type' => 'object',
                        'additionalProperties' => true,
                    ];
                }

                return [
                    'type' => 'array',
                    'items' => $this->getArrayItemsSchema($item),
                ];
            }

            if (\is_int($item) || \is_float($item)) {
                return [
                    'type' => 'number',
                    'format' => 'double',
                ];
            }

            return [
                'type' => match (\gettype($item)) {
                    'boolean' => 'boolean',
                    'string' => 'string',
                    default => 'object',
                },
            ];
        }

        return ['type' => 'object'];
    }

    /**
     * Set Services.
     *
     * Get services value
     *
     */
    public function getServices(): array
    {
        return $this->services;
    }

    /**
     * @param list<string> $injections
     * @return array<string, mixed>
     */
    protected function getResources(array $injections): array
    {
        $resources = [];

        foreach ($injections as $name) {
            $resources[$name] = $this->container->get($name);
        }

        return $resources;
    }

    /**
     * Parameters emitted for a method: the route params merged with SDK-only
     * additions. A method may declare an explicit `parameters` list to
     * override route params by name — set fields replace the route's, and
     * `hide: true` drops the param from the spec while the route keeps
     * accepting it at runtime.
     *
     * @return array<string, array<string, mixed>>
     */
    protected function getMethodParameters(Route $route, Method $method): array
    {
        $parameters = \array_merge($route->getParams(), $method->getAdditionalParameters());

        foreach ($method->getParameters() as $parameter) {
            $name = $parameter->getName();

            if ($parameter->getHide()) {
                unset($parameters[$name]);
                continue;
            }

            $overrides = \array_filter([
                'description' => $parameter->getDescription() ?: null,
                'validator' => $parameter->getValidator(),
            ], fn (mixed $value) => $value !== null);

            if ($parameter->hasDefault()) {
                $overrides['default'] = $parameter->getDefault();
            }

            if ($parameter->hasOptional()) {
                $overrides['optional'] = $parameter->getOptional();
            }

            $parameters[$name] = \array_merge(
                $parameters[$name] ?? ['optional' => $parameter->getOptional(), 'injections' => []],
                $overrides,
            );
        }

        return $parameters;
    }

    protected function getValidator(array $param): mixed
    {
        return \is_callable($param['validator'])
            ? ($param['validator'])(...$this->getResources($param['injections'] ?? []))
            : $param['validator'];
    }

    protected function getDescriptionContents(?string $description): string
    {
        if ($description === null || $description === '') {
            return '';
        }

        if (!\str_ends_with($description, '.md')) {
            return $description;
        }

        $contents = @\file_get_contents($description);

        if ($contents === false) {
            throw new \RuntimeException('Documentation file not found or unreadable: ' . $description);
        }

        return $contents;
    }

    /**
     * @param array<Model> $models
     * @return array<string, mixed>|null
     */
    protected function getDiscriminator(array $models, string $refPrefix): ?array
    {
        if (\count($models) < 2) {
            return null;
        }

        $candidateKeys = \array_keys($models[0]->conditions);

        foreach (\array_slice($models, 1) as $model) {
            $candidateKeys = \array_values(\array_intersect($candidateKeys, \array_keys($model->conditions)));
        }

        if (empty($candidateKeys)) {
            return null;
        }

        foreach ($candidateKeys as $key) {
            $mapping = [];
            $isValid = true;

            foreach ($models as $model) {
                $rules = $model->getRules();
                $condition = $model->conditions[$key] ?? null;

                if (!isset($rules[$key]) || ($rules[$key]['required'] ?? false) !== true) {
                    $isValid = false;
                    break;
                }

                if (!\is_array($condition)) {
                    if (!\is_scalar($condition)) {
                        $isValid = false;
                        break;
                    }

                    $values = [$condition];
                } else {
                    if ($condition === []) {
                        $isValid = false;
                        break;
                    }

                    $values = $condition;
                    $hasInvalidValue = false;

                    foreach ($values as $value) {
                        if (!\is_scalar($value)) {
                            $hasInvalidValue = true;
                            break;
                        }
                    }

                    if ($hasInvalidValue) {
                        $isValid = false;
                        break;
                    }
                }

                if (isset($rules[$key]['enum']) && \is_array($rules[$key]['enum'])) {
                    $values = \array_values(\array_filter(
                        $values,
                        fn (mixed $value) => \in_array($value, $rules[$key]['enum'], true)
                    ));
                }

                if ($values === []) {
                    $isValid = false;
                    break;
                }

                $ref = $refPrefix . $model->getType();

                foreach ($values as $value) {
                    $mappingKey = \is_bool($value) ? ($value ? 'true' : 'false') : (string) $value;

                    if (isset($mapping[$mappingKey]) && $mapping[$mappingKey] !== $ref) {
                        $isValid = false;
                        break;
                    }

                    $mapping[$mappingKey] = $ref;
                }

                if (!$isValid) {
                    break;
                }
            }

            if (!$isValid || $mapping === []) {
                continue;
            }

            return [
                'propertyName' => $key,
                'mapping' => $mapping,
            ];
        }

        return null;
    }

    /**
     * @param array<Model> $models
     * @return array<string, mixed>
     */
    protected function getUnion(array $models, string $refPrefix, Composition $composition = Composition::ONE_OF): array
    {
        $discriminator = $this->getDiscriminator($models, $refPrefix);
        if ($discriminator === null) {
            $compound = $this->getCompoundSchema($models, $refPrefix);
            if ($compound !== null) {
                return $compound;
            }
        }

        return \array_filter([
            $composition->value => \array_map(fn (Model $model) => ['$ref' => $refPrefix . $model->getType()], $models),
            'discriminator' => $discriminator,
        ]);
    }

    /**
     * @param array<Model> $models
     * @return array<string, mixed>|null
     */
    private function getCompoundSchema(array $models, string $refPrefix): ?array
    {
        if (\count($models) < 2 || \array_intersect(...\array_map(fn (Model $model) => \array_keys($model->conditions), $models)) === []) {
            return null;
        }

        $allKeys = [];
        foreach ($models as $model) {
            foreach (\array_keys($model->conditions) as $key) {
                if (!\in_array($key, $allKeys, true)) {
                    $allKeys[] = $key;
                }
            }
        }

        if (\count($allKeys) < 2) {
            return null;
        }

        $branches = [];
        $seen = [];

        foreach ($models as $model) {
            $rules = $model->getRules();
            $conditions = [];

            foreach ($model->conditions as $key => $condition) {
                if (!isset($rules[$key]) || ($rules[$key]['required'] ?? false) !== true) {
                    return null;
                }

                if (!\is_scalar($condition)) {
                    return null;
                }

                $conditions[$key] = $condition;
            }

            if (empty($conditions)) {
                return null;
            }

            $signature = $conditions;
            \ksort($signature);
            $signature = \json_encode($signature, JSON_THROW_ON_ERROR);
            if (isset($seen[$signature])) {
                return null;
            }
            $seen[$signature] = true;

            $branches[] = [Composition::ALL_OF->value => [
                ['$ref' => $refPrefix . $model->getType()],
                [
                    'type' => 'object',
                    'required' => \array_keys($conditions),
                    'properties' => \array_map(fn (mixed $value) => ['enum' => [$value]], $conditions),
                ],
            ]];
        }

        // Broad String overlaps Email/Enum/Url/Ip, so these alternatives are
        // inclusive. SDK consumers retain their most-specific-first selection.
        return [Composition::ANY_OF->value => $branches];
    }

    protected function shouldEmitDefaultForSchema(mixed $default, array $schema): bool
    {
        if (isset($schema['enum']) && !\in_array($default, $schema['enum'], true)) {
            return false;
        }

        // Named enums use titled oneOf branches; open enums additionally
        // accept a free-string branch through anyOf.
        foreach ([Composition::ONE_OF, Composition::ANY_OF] as $composition) {
            if (!isset($schema[$composition->value])) {
                continue;
            }
            $matches = 0;
            foreach ($schema[$composition->value] as $branch) {
                if ($this->shouldEmitDefaultForSchema($default, $branch)) {
                    $matches++;
                }
            }
            if ($composition === Composition::ONE_OF ? $matches !== 1 : $matches === 0) {
                return false;
            }
        }

        if (\is_array($schema['items'] ?? null)) {
            if (!\is_array($default)) {
                return false;
            }
            foreach ($default as $item) {
                if (!$this->shouldEmitDefaultForSchema($item, $schema['items'])) {
                    return false;
                }
            }
        }

        return true;
    }

    /**
     * Whether SDKs receive the param as required. SDK signatures list required
     * params first, so this also decides where the param sits positionally.
     */
    public static function isRequired(bool $optional, string $methodName, string $paramName): bool
    {
        if (
            $paramName === 'hostname'
            && \in_array($methodName, ['project.createWebPlatform', 'project.updateWebPlatform'], true)
        ) {
            return true;
        }

        // The server names a new account when userId is omitted, but SDKs keep it required so positional calls keep their order
        if (
            $paramName === 'userId'
            && \in_array($methodName, ['account.createEmailToken', 'account.createPhoneToken', 'account.createMagicURLToken'], true)
        ) {
            return true;
        }

        // The server still accepts the deprecated userId in its place, so tokenId is optional there but required in SDKs
        if (
            $paramName === 'tokenId'
            && \in_array($methodName, ['account.createSession', 'account.updateRecoveryOTP'], true)
        ) {
            return true;
        }

        return !$optional;
    }

    protected function getRequestParameterConfig(bool $optional, bool $nullable, mixed $default, string $methodName = '', string $paramName = '')
    {
        $config = [
            'required' => static::isRequired($optional, $methodName, $paramName),
            'nullable' => $nullable,
        ];

        $config['emitDefault'] = !$config['required'] && !\is_null($default);

        return $config;
    }

    protected function getNestedModels(Model $model, array &$usedModels): void
    {
        foreach ($model->getRules() as $rule) {
            if (($rule['hidden'] ?? false) === true) {
                continue;
            }
            if (!in_array($model->getType(), $usedModels)) {
                continue;
            }
            $types = (array)$rule['type'];
            foreach ($types as $ruleType) {
                if (!in_array($ruleType, ['string', 'integer', 'boolean', 'json', 'float'])) {
                    $usedModels[] = $ruleType;
                    foreach ($this->models as $m) {
                        if ($m->getType() === $ruleType) {
                            $this->getNestedModels($m, $usedModels);
                        }
                    }
                }
            }
        }
    }

    protected function parseDescription(string $description, array $excludedValues): string
    {
        if (empty($excludedValues)) {
            return $description;
        }

        foreach ($excludedValues as $excludedValue) {
            // remove from comma-separated list
            $description = preg_replace(
                '/,\s*' . preg_quote($excludedValue, '/') . '(?=\s*[,.]|$)/',
                '',
                $description
            );
            $description = preg_replace(
                '/(?<=:\s|,\s)' . preg_quote($excludedValue, '/') . '\s*,\s*/',
                '',
                $description
            );
        }

        // clean up double commas and extra spaces
        $description = preg_replace('/,\s*,/', ',', $description);
        $description = preg_replace('/\s+/', ' ', $description);

        return trim($description);
    }
}
