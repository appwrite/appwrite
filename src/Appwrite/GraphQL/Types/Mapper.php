<?php

namespace Appwrite\GraphQL\Types;

use Appwrite\GraphQL\Resolvers;
use Appwrite\GraphQL\Types;
use Appwrite\SDK\Method;
use Exception;
use GraphQL\Type\Definition\ObjectType;
use GraphQL\Type\Definition\Type;
use GraphQL\Type\Definition\UnionType;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\Validator\Nullable;
use Utopia\Validator\Validator;

class Mapper
{
    private static array $models = [];
    private static array $args = [];
    private static array $blacklist = [
        '/v1/mock',
        '/v1/graphql',
        '/v1/account/sessions/oauth2',
    ];

    public static function init(array $models): void
    {
        self::$models = $models;

        self::$args = [
            'id' => [
                'id' => [
                    'type' => Type::nonNull(Type::string()),
                ],
            ],
            'list' => [
                'queries' => [
                    'type' => Type::listOf(Type::nonNull(Type::string())),
                    'defaultValue' => [],
                ],
            ],
            'mutate' => [
                'permissions' => [
                    'type' => Type::listOf(Type::nonNull(Type::string())),
                    'defaultValue' => [],
                ]
            ],
        ];

        $defaults = [
            'boolean' => Type::boolean(),
            'string' => Type::string(),
            'payload' => Type::string(),
            'integer' => Type::int(),
            'double' => Type::float(),
            'datetime' => Type::string(),
            'json' => Types::json(),
            'none' => Types::json(),
            'any' => Types::json(),
            'array' => Types::json(),
            'enum' => Type::string(),
            'id' => Type::string()
        ];

        foreach ($defaults as $type => $default) {
            Registry::set($type, $default);
        }
    }

    /**
     * Get the registered default arguments for a given key.
     *
     * @param string $key
     * @return array
     */
    public static function args(string $key): array
    {
        return self::$args[$key] ?? [];
    }

    public static function route(
        Http $utopia,
        Route $route,
        Method $method,
        string $httpMethod,
        callable $complexity
    ): iterable {
        foreach (self::$blacklist as $blacklist) {
            if (\str_starts_with($route->getPath(), $blacklist)) {
                return;
            }
        }

        $responses = $method->getResponses();

        // Map each response to its model
        $models = [];
        foreach ($responses as $response) {
            $modelName = $response->getModel();

            if (\is_array($modelName)) {
                foreach ($modelName as $name) {
                    $models[] = self::$models[$name];
                }
            } else {
                $models[] = self::$models[$modelName];
            }
        }

        $hidden = [];
        $overrides = [];
        foreach ($method->getParameters() as $sdkParameter) {
            if ($sdkParameter->getHide()) {
                $hidden[$sdkParameter->getName()] = true;
                continue;
            }
            $overrides[$sdkParameter->getName()] = $sdkParameter;
        }

        foreach ($models as $model) {
            $type = Mapper::model(\ucfirst($model->getType()));
            $description = $route->getDesc();
            $params = [];
            $list = false;

            foreach ($route->getParams() as $name => $parameter) {
                if (isset($hidden[$name])) {
                    continue;
                }

                $override = $overrides[$name] ?? null;

                if (!empty($overrides) && $override === null) {
                    continue;
                }

                if ($name === 'queries') {
                    $list = true;
                }

                $optional = $override !== null && $override->hasOptional()
                    ? $override->getOptional()
                    : $parameter['optional'];

                $parameterType = Mapper::param(
                    $utopia,
                    $override?->getValidator() ?? $parameter['validator'],
                    !$optional,
                    $parameter['injections']
                );
                $params[$name] = [
                    'type' => $parameterType,
                    'description' => $override?->getDescription() ?: $parameter['description'],
                ];
            }

            $field = [
                'type' => $type,
                'description' => $description,
                'args' => $params,
                'resolve' => Resolvers::api($utopia, $route, $httpMethod)
            ];

            if ($list) {
                $field['complexity'] = $complexity;
            }

            yield $field;
        }
    }

    /**
     * Get a type from the registry, creating it if it does not already exist.
     *
     * @param string $name
     * @return Type
     */
    public static function model(string $name): Type
    {
        if (Registry::has($name)) {
            return Registry::get($name);
        }

        $fields = [];
        $model = self::$models[\lcfirst($name)];

        // If model has additional properties, explicitly add a 'data' field
        if ($model->isAny()) {
            $fields['data'] = [
                'type' => Type::string(),
                'description' => 'Additional data',
                'resolve' => static function ($object, $args, $context, $info) {
                    $data = \array_filter(
                        (array)$object,
                        fn ($key) => !\str_starts_with($key, '_'),
                        ARRAY_FILTER_USE_KEY
                    );

                    return \json_encode((object)$data);
                }
            ];
        }

        // If model has no properties, explicitly add a 'status' field
        // because GraphQL requires at least 1 field per type.
        if (!$model->isAny() && empty($model->getRules())) {
            $fields['status'] = [
                'type' => Type::string(),
                'description' => 'Status',
                'resolve' => static fn ($object, $args, $context, $info) => 'OK',
            ];
        }

        foreach ($model->getRules() as $key => $rule) {
            $escapedKey = str_replace('$', '_', $key);

            if (\is_array($rule['type'])) {
                $type = self::getUnionType($escapedKey, $rule);
            } else {
                $type = self::getObjectType($rule);
            }

            if ($rule['array']) {
                $type = Type::listOf($type);
            }

            $fields[$escapedKey] = [
                'type' => $type,
                'description' => $rule['description'],
            ];

            if (!$rule['required']) {
                $fields[$escapedKey]['defaultValue'] = $rule['default'] ?? null;
            }
        }

        $type = new ObjectType([
            'name' => $name,
            'fields' => $fields,
        ]);

        Registry::set($name, $type);

        return $type;
    }

    /**
     * Map a {@see Route} parameter to a GraphQL Type
     *
     * @param Http $utopia
     * @param Validator|callable $validator
     * @param bool $required
     * @param array $injections
     * @return Type
     * @throws Exception
     */
    public static function param(
        Http $utopia,
        Validator|callable $validator,
        bool $required,
        array $injections
    ): Type {
        $validator = \is_callable($validator)
            ? \call_user_func_array($validator, \array_map($utopia->context()->get(...), $injections))
            : $validator;

        $isNullable = $validator instanceof Nullable;

        if ($isNullable) {
            $validator = $validator->getValidator();
        }

        switch ((!empty($validator)) ? $validator::class : '') {
            case \Appwrite\Auth\Validator\Password::class:
            case \Appwrite\Event\Validator\Event::class:
            case \Appwrite\Event\Validator\FunctionEvent::class:
            case \Utopia\Emails\Validator\Email::class:
            case \Appwrite\Network\Validator\Redirect::class:
            case \Appwrite\Network\Validator\DNS::class:
            case \Appwrite\Task\Validator\Cron::class:
            case \Appwrite\Utopia\Database\Validator\CustomId::class:
            case \Utopia\Database\Validator\Key::class:
            case \Utopia\Database\Validator\UID::class:
            case \Utopia\Validator\Domain::class:
            case \Utopia\Validator\HexColor::class:
            case \Utopia\Validator\Host::class:
            case \Utopia\Validator\IP::class:
            case \Appwrite\Network\Validator\Origin::class:
            case \Utopia\Validator\Text::class:
            case \Utopia\Validator\URL::class:
            case \Utopia\Validator\WhiteList::class:
            default:
                $type = Type::string();
                break;
            case \Appwrite\Utopia\Database\Validator\Queries\Attributes::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Base::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Buckets::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Tables::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Collections::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Columns::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Databases::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Deployments::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionApps::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionArtifacts::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionBuilds::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionConnections::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionListings::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionLogs::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionReleases::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionSigningIdentities::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionSubmissions::class:
            case \Appwrite\Utopia\Database\Validator\Queries\DistributionTargets::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Executions::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Files::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Functions::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Indexes::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Installations::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Memberships::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Projects::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Rules::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Teams::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Users::class:
            case \Appwrite\Utopia\Database\Validator\Queries\Variables::class:
            case \Utopia\Database\Validator\Authorization::class:
            case \Utopia\Database\Validator\Permissions::class:
            case \Utopia\Database\Validator\Queries\Base::class:
            case \Utopia\Database\Validator\Queries\Documents::class:
            case \Utopia\Database\Validator\Roles::class:
                // utopia-php/waf is not a dependency here, so the class is named rather than referenced.
            case 'Utopia\WAF\Validator\Conditions':
                $type = Type::listOf(Type::string());
                break;
            case \Utopia\Validator\Multiple::class:
                $type = $validator->getType() === Validator::TYPE_ARRAY
                    ? Type::listOf(Type::string())
                    : Type::string();
                break;
            case \Utopia\Validator\Boolean::class:
                $type = Type::boolean();
                break;
            case \Utopia\Validator\ArrayList::class:
                $type = Type::listOf(self::param(
                    $utopia,
                    $validator->getValidator(),
                    $required,
                    $injections
                ));
                break;
            case \Utopia\Validator\Integer::class:
            case \Utopia\Validator\Numeric::class:
                $type = Type::int();
                break;
            case \Utopia\Validator\Range::class:
                // Check if the Range validator is for float or integer
                if ($validator instanceof \Utopia\Validator\Range && $validator->getType() === \Utopia\Validator\Range::TYPE_FLOAT) {
                    $type = Type::float();
                } else {
                    $type = Type::int();
                }
                break;
            case \Utopia\Validator\FloatValidator::class:
                $type = Type::float();
                break;
            case \Utopia\Validator\Assoc::class:
                $type = Types::assoc();
                break;
            case \Utopia\Validator\JSON::class:
            case \Utopia\Validator\JSON\FCM::class:
            case \Utopia\Validator\JSON\ObjectValidator::class:
                $type = Types::json();
                break;
            case \Utopia\Validator\JSON\ArrayValidator::class:
                $type = Type::listOf(Types::json());
                break;
            case \Appwrite\Utopia\Request\Validator\File::class:
                $type = Types::inputFile();
                break;
        }

        if ($required && !$isNullable) {
            $type = Type::nonNull($type);
        }

        return $type;
    }

    /**
     * Map an {@see Attribute} to a GraphQL Type
     *
     * @param string $type
     * @param bool $array
     * @param bool $required
     * @return Type
     * @throws Exception
     */
    public static function attribute(string $type, bool $array, bool $required): Type
    {
        if ($array) {
            return Type::listOf(self::attribute(
                $type,
                false,
                $required
            ));
        }

        $type = match ($type) {
            'boolean' => Type::boolean(),
            'integer' => Type::int(),
            'double' => Type::float(),
            default => Type::string(),
        };

        if ($required) {
            $type = Type::nonNull($type);
        }

        return $type;
    }

    private static function getObjectType(array $rule): Type
    {
        $type = $rule['type'];

        if (Registry::has($type)) {
            return Registry::get($type);
        }

        $complexModel = self::$models[$type];
        return self::model(\ucfirst($complexModel->getType()));
    }

    private static function getUnionType(string $name, array $rule): Type
    {
        $unionName = \ucfirst($name);

        if (Registry::has($unionName)) {
            return Registry::get($unionName);
        }

        $types = [];
        foreach ($rule['type'] as $type) {
            $types[] = self::model(\ucfirst($type));
        }

        $unionType = new UnionType([
            'name' => $unionName,
            'types' => $types,
            'resolveType' => static function ($object) use ($unionName) {
                return self::getUnionImplementation($unionName, (array)$object);
            },
        ]);

        Registry::set($unionName, $unionType);

        return $unionType;
    }

    private static function getUnionImplementation(string $name, array $object): Type
    {
        // TODO: Find a better way to do this

        switch ($name) {
            case 'Attributes':
                return self::getColumnImplementation($object);
            case 'Columns':
                return self::getColumnImplementation($object, true);
            case 'HashOptions':
                return self::getHashOptionsImplementation($object);
        }

        throw new Exception('Unknown union type: ' . $name);
    }

    private static function getColumnImplementation(array $object, bool $isColumns = false): Type
    {
        $prefix = $isColumns ? 'Column' : 'Attribute';

        return match ($object['type']) {
            'string' => match ($object['format'] ?? '') {
                'email' => static::model("{$prefix}Email"),
                'url' => static::model("{$prefix}Url"),
                'ip' => static::model("{$prefix}Ip"),
                default => static::model("{$prefix}String"),
            },
            'enum' => static::model("{$prefix}String"), // TODO: Add enum type (breaking change if added)
            'integer' => static::model("{$prefix}Integer"),
            'double' => static::model("{$prefix}Float"),
            'boolean' => static::model("{$prefix}Boolean"),
            'datetime' => static::model("{$prefix}Datetime"),
            'relationship' => static::model("{$prefix}Relationship"),
            'point' => static::model("{$prefix}Point"),
            'linestring' => static::model("{$prefix}Line"),
            'polygon' => static::model("{$prefix}Polygon"),
            default => throw new Exception('Unknown ' . strtolower($prefix) . ' implementation'),
        };
    }

    private static function getHashOptionsImplementation(array $object): Type
    {
        switch ($object['type']) {
            case 'argon2':
                return static::model('AlgoArgon2');
            case 'bcrypt':
                return static::model('AlgoBcrypt');
            case 'md5':
                return static::model('AlgoMd5');
            case 'phpass':
                return static::model('AlgoPhpass');
            case 'scrypt':
                return static::model('AlgoScrypt');
            case 'scryptMod':
                return static::model('AlgoScryptModified');
            case 'sha':
                return static::model('AlgoSha');
        }

        throw new Exception('Unknown hash options implementation');
    }
}
