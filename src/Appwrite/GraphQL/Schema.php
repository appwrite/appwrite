<?php

namespace Appwrite\GraphQL;

use Appwrite\GraphQL\Types\Mapper;
use GraphQL\Type\Definition\ObjectType;
use GraphQL\Type\Definition\Type;
use GraphQL\Type\Schema as GQLSchema;
use Utopia\Http\Exception;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\System\System;

class Schema
{
    protected static ?GQLSchema $schema = null;
    protected static array $dirty = [];

    /**
     *
     * @param Http $utopia
     * @param callable $complexity  Function to calculate complexity
     * @param callable $attributes  Function to get attributes
     * @param array $urls           Array of functions to get urls for specific method types
     * @param array $params         Array of functions to build parameters for specific method types
     * @return GQLSchema
     * @throws Exception
     */
    public static function build(
        Http $utopia,
        callable $complexity,
        callable $attributes,
        array $urls,
        array $params,
    ): GQLSchema {
        if (!empty(self::$schema)) {
            return self::$schema;
        }

        $api = static::api(
            $utopia,
            $complexity
        );
        //$collections = static::collections(
        //    $utopia,
        //    $complexity,
        //    $attributes,
        //    $urls,
        //    $params,
        //);

        $queries = \array_merge_recursive(
            $api['query'],
            //$collections['query']
        );
        $mutations = \array_merge_recursive(
            $api['mutation'],
            //$collections['mutation']
        );

        \ksort($queries);
        \ksort($mutations);

        return static::$schema = new GQLSchema([
            'query' => new ObjectType([
                'name' => 'Query',
                'fields' => $queries
            ]),
            'mutation' => new ObjectType([
                'name' => 'Mutation',
                'fields' => $mutations
            ])
        ]);
    }

    /**
     * This function iterates all API routes and builds a GraphQL
     * schema defining types and resolvers for all response models.
     *
     * @param Http $utopia
     * @param callable $complexity
     * @return array
     * @throws Exception
     */
    protected static function api(Http $utopia, callable $complexity): array
    {
        Mapper::init($utopia
            ->context()->get('response')
            ->getModels());

        $queries = [];
        $mutations = [];

        $registered = $utopia->getRoutes();

        // With a Rust endpoint set, retired modules' fields come from the Rust declarations, and
        // any PHP registrations of the same routes add nothing.
        $rustGraphql = System::getEnv('_APP_RUST_GRAPHQL_ENDPOINT', '');
        $rustStorage = System::getEnv('_APP_RUST_STORAGE_ENDPOINT', '') ?: $rustGraphql;
        $declared = [];
        if ($rustGraphql !== '') {
            foreach ([...RustRoutes::users(), ...RustRoutes::module('teams'), ...RustRoutes::module('locale'), ...RustRoutes::module('messaging'), ...RustRoutes::module('presences'), ...RustRoutes::module('notifications'), ...RustRoutes::retired(), ...RustRoutes::edition()] as $route) {
                $declared[$route->getMethod() . ' ' . $route->getPath()] = $route;
            }
        }
        if ($rustStorage !== '') {
            foreach ([...RustRoutes::storage(), ...RustRoutes::module('avatars'), ...RustRoutes::module('videos'), ...RustRoutes::module('tokens')] as $route) {
                $declared[$route->getMethod() . ' ' . $route->getPath()] = $route;
            }
        }
        if ($declared !== []) {
            foreach ($registered as $httpMethod => $routes) {
                $registered[$httpMethod] = \array_filter(
                    $routes,
                    static fn (Route $route) => !isset($declared[$httpMethod . ' ' . $route->getPath()])
                );
            }

            foreach ($declared as $route) {
                $registered[$route->getMethod()][] = $route;
            }
        }

        foreach ($registered as $httpMethod => $routes) {
            foreach ($routes as $route) {
                /** @var Route $route */

                $sdk = $route->getLabel('sdk', false);

                if ($sdk === false) {
                    continue;
                }

                if (!\is_array($sdk)) {
                    $sdk = [$sdk];
                }

                foreach ($sdk as $method) {
                    $namespace = $method->getNamespace();
                    $methodName = $method->getMethodName();
                    $name = $namespace . \ucfirst($methodName);

                    foreach (Mapper::route($utopia, $route, $method, $httpMethod, $complexity) as $field) {
                        switch ($httpMethod) {
                            case 'GET':
                                $queries[$name] = $field;
                                break;
                            case 'POST':
                            case 'PUT':
                            case 'PATCH':
                            case 'DELETE':
                                $mutations[$name] = $field;
                                break;
                            default:
                                throw new \Exception("Unsupported method: {$httpMethod}");
                        }
                    }
                }
            }
        }

        return [
            'query' => $queries,
            'mutation' => $mutations
        ];
    }

    /**
     * Iterates all of a projects attributes and builds GraphQL
     * queries and mutations for the collections they make up.
     *
     * @param Http $utopia
     * @param callable $complexity
     * @param callable $attributes
     * @param array $urls
     * @param array $params
     * @return array
     * @throws \Exception
     */
    protected static function collections(
        Http $utopia,
        callable $complexity,
        callable $attributes,
        array $urls,
        array $params,
    ): array {
        $collections = [];
        $queryFields = [];
        $mutationFields = [];
        $limit = 1000;
        $offset = 0;

        while (!empty($attrs = $attributes($limit, $offset))) {
            foreach ($attrs as $attr) {
                if ($attr['status'] !== 'available') {
                    continue;
                }
                $databaseId = $attr['databaseId'];
                $collectionId = $attr['collectionId'];
                $key = $attr['key'];
                $type = $attr['type'];
                $array = $attr['array'];
                $required = $attr['required'];
                $default = $attr['default'];
                $escapedKey = str_replace('$', '', $key);
                $collections[$databaseId][$collectionId][$escapedKey] = [
                    'type' => Mapper::attribute(
                        $type,
                        $array,
                        $required
                    ),
                    'defaultValue' => $default,
                ];
            }

            foreach ($collections as $databaseId => $databaseCollections) {
                foreach ($databaseCollections as $collectionId => $attributes) {
                    $objectType = new ObjectType([
                        'name' => $collectionId,
                        'fields' => \array_merge(
                            ["_id" => ['type' => Type::string()]],
                            $attributes
                        ),
                    ]);
                    $attributes = \array_merge(
                        $attributes,
                        Mapper::args('mutate')
                    );

                    $queryFields[$collectionId . 'Get'] = [
                        'type' => $objectType,
                        'args' => Mapper::args('id'),
                        'resolve' => Resolvers::documentGet(
                            $utopia,
                            $databaseId,
                            $collectionId,
                            $urls['get'],
                        )
                    ];
                    $queryFields[$collectionId . 'List'] = [
                        'type' => Type::listOf($objectType),
                        'args' => Mapper::args('list'),
                        'resolve' => Resolvers::documentList(
                            $utopia,
                            $databaseId,
                            $collectionId,
                            $urls['list'],
                            $params['list'],
                        ),
                        'complexity' => $complexity,
                    ];

                    $mutationFields[$collectionId . 'Create'] = [
                        'type' => $objectType,
                        'args' => $attributes,
                        'resolve' => Resolvers::documentCreate(
                            $utopia,
                            $databaseId,
                            $collectionId,
                            $urls['create'],
                            $params['create'],
                        )
                    ];
                    $mutationFields[$collectionId . 'Update'] = [
                        'type' => $objectType,
                        'args' => \array_merge(
                            Mapper::args('id'),
                            \array_map(
                                fn ($attr) => $attr['type'] = Type::getNullableType($attr['type']),
                                $attributes
                            )
                        ),
                        'resolve' => Resolvers::documentUpdate(
                            $utopia,
                            $databaseId,
                            $collectionId,
                            $urls['update'],
                            $params['update'],
                        )
                    ];
                    $mutationFields[$collectionId . 'Delete'] = [
                        'type' => Mapper::model('none'),
                        'args' => Mapper::args('id'),
                        'resolve' => Resolvers::documentDelete(
                            $utopia,
                            $databaseId,
                            $collectionId,
                            $urls['delete'],
                        )
                    ];
                }
            }
            $offset += $limit;
        }

        return [
            'query' => $queryFields,
            'mutation' => $mutationFields
        ];
    }

    public static function setDirty(string $projectId): void
    {
        self::$dirty[$projectId] = true;
    }
}
