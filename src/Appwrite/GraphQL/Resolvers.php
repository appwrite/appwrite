<?php

namespace Appwrite\GraphQL;

use Appwrite\GraphQL\Exception as GQLException;
use Appwrite\Promises\Swoole;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Exception;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\System\System;
use Utopia\Validator\Assoc;
use Utopia\Validator\JSON\ObjectValidator;
use Utopia\Validator\Nullable;

class Resolvers
{
    /**
     * Preserve response side effects that callers depend on, such as session
     * cookies created by account auth routes.
     */
    private static function mergeResponseSideEffects(Response $from, Response $to): void
    {
        foreach ($from->getCookies() as $cookie) {
            $to->removeCookie($cookie['name']);
            $to->addCookie(
                $cookie['name'],
                $cookie['value'],
                $cookie['expire'],
                $cookie['path'],
                $cookie['domain'],
                $cookie['secure'],
                $cookie['httponly'],
                $cookie['samesite']
            );
        }

        // Response headers follow PSR-7: keys are lowercased and values are lists.
        $headers = $from->getHeaders();
        $fallbackCookies = $headers['x-fallback-cookies'] ?? null;
        if ($fallbackCookies === null) {
            return;
        }

        $to->removeHeader('X-Fallback-Cookies');
        foreach ((array) $fallbackCookies as $value) {
            $to->addHeader('X-Fallback-Cookies', $value);
        }
    }

    /**
     * The names of a route's parameters that hold a JSON object, which Rust expects as `{}` and
     * not `[]` when they are empty.
     *
     * @return list<string>
     */
    private static function objectParams(Route $route): array
    {
        $names = [];
        foreach ($route->getParams() as $name => $parameter) {
            $validator = $parameter['validator'];
            if ($validator instanceof Nullable) {
                $validator = $validator->getValidator();
            }
            if ($validator instanceof Assoc || $validator instanceof ObjectValidator) {
                $names[] = $name;
            }
        }

        return $names;
    }

    private static function isRawRoute(Route $route): bool
    {
        $sdk = $route->getLabel('sdk', false);
        foreach (\is_array($sdk) ? $sdk : ($sdk instanceof Method ? [$sdk] : []) as $method) {
            if ($method->getType() === MethodType::LOCATION) {
                return true;
            }
        }

        return false;
    }

    private static function isMultipartRoute(Route $route): bool
    {
        $sdk = $route->getLabel('sdk', false);
        foreach (\is_array($sdk) ? $sdk : ($sdk instanceof Method ? [$sdk] : []) as $method) {
            if ($method->getRequestType() === ContentType::MULTIPART) {
                return true;
            }
        }

        return false;
    }

    /**
     * Create a resolver for a given API {@see Route}.
     *
     * @param Http $utopia
     * @param ?Route $route
     * @param string $method
     * @return callable
     */
    public static function api(
        Http $utopia,
        ?Route $route,
        string $method,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $route, $method, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            $rustModule = $route?->getLabel('graphql.rust', false);
            if ($rustModule) {
                $endpoint = \in_array($rustModule, ['storage', 'avatars', 'videos', 'tokens'], true)
                    ? (System::getEnv('_APP_RUST_STORAGE_ENDPOINT', '') ?: System::getEnv('_APP_RUST_GRAPHQL_ENDPOINT', ''))
                    : System::getEnv('_APP_RUST_GRAPHQL_ENDPOINT', '');
                if ($endpoint !== '') {
                    /** @var ResolverLock $lock */
                    $lock = $utopia->context()->get('resolverLock');
                    $lock->acquire();
                    try {
                        $resolver = new RustResolver($endpoint);
                        if (self::isRawRoute($route)) {
                            $resolver->resolveRaw($request, $response, $method, $route->getPath(), $args);
                            $resolve(null);
                            return;
                        }
                        $payload = $resolver->resolve(
                            $request,
                            $method,
                            $route->getPath(),
                            $args,
                            self::objectParams($route),
                            self::isMultipartRoute($route),
                            $response,
                        );
                    } catch (\Throwable $e) {
                        $reject($e);
                        return;
                    } finally {
                        $lock->release();
                    }

                    if ($payload === null) {
                        // An in-process route sends its own 204; for Rust's, this is the send.
                        $response->noContent();

                        $resolve(null);
                        return;
                    }

                    $resolve(self::escapePayload($payload, 1, escapeObjects: true));
                    return;
                }
            }

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                prepareRequest: static function (Request $request) use ($route, $method, $args): void {
                    $path = $route->getPath();
                    foreach ($args as $key => $value) {
                        if (\str_contains($path, '/:' . $key)) {
                            $path = \str_replace(':' . $key, $value, $path);
                        }
                    }

                    $request->setMethod($method);
                    $request->setURI($path);

                    switch ($method) {
                        case 'GET':
                            $request->setQueryString($args);
                            break;
                        default:
                            $request->setPayload($args);
                            break;
                    }
                }
            );
        });
    }

    /**
     * Create a resolver for a document in a specified database and collection with a specific method type.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param string $methodType
     * @return callable
     */
    public static function document(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        string $methodType,
    ): callable {
        return [self::class, 'document' . \ucfirst($methodType)](
            $utopia,
            $databaseId,
            $collectionId
        );
    }

    /**
     * Create a resolver for getting a document in a specified database and collection.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param callable $url
     * @return callable
     */
    public static function documentGet(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        callable $url,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $databaseId, $collectionId, $url, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                prepareRequest: static function (Request $request) use ($databaseId, $collectionId, $url, $args): void {
                    $request->setMethod('GET');
                    $request->setURI($url($databaseId, $collectionId, $args));
                }
            );
        });
    }

    /**
     * Create a resolver for listing documents in a specified database and collection.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param callable $url
     * @param callable $params
     * @return callable
     */
    public static function documentList(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        callable $url,
        callable $params,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $databaseId, $collectionId, $url, $params, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            $beforeResolve = function ($payload) {
                return $payload['documents'];
            };

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                beforeResolve: $beforeResolve,
                prepareRequest: static function (Request $request) use ($databaseId, $collectionId, $url, $params, $args): void {
                    $request->setMethod('GET');
                    $request->setURI($url($databaseId, $collectionId, $args));
                    $request->setQueryString($params($databaseId, $collectionId, $args));
                }
            );
        });
    }

    /**
     * Create a resolver for creating a document in a specified database and collection.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param callable $url
     * @param callable $params
     * @return callable
     */
    public static function documentCreate(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        callable $url,
        callable $params,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $databaseId, $collectionId, $url, $params, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                prepareRequest: static function (Request $request) use ($databaseId, $collectionId, $url, $params, $args): void {
                    $request->setMethod('POST');
                    $request->setURI($url($databaseId, $collectionId, $args));
                    $request->setPayload($params($databaseId, $collectionId, $args));
                }
            );
        });
    }

    /**
     * Create a resolver for updating a document in a specified database and collection.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param callable $url
     * @param callable $params
     * @return callable
     */
    public static function documentUpdate(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        callable $url,
        callable $params,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $databaseId, $collectionId, $url, $params, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                prepareRequest: static function (Request $request) use ($databaseId, $collectionId, $url, $params, $args): void {
                    $request->setMethod('PATCH');
                    $request->setURI($url($databaseId, $collectionId, $args));
                    $request->setPayload($params($databaseId, $collectionId, $args));
                }
            );
        });
    }

    /**
     * Create a resolver for deleting a document in a specified database and collection.
     *
     * @param Http $utopia
     * @param string $databaseId
     * @param string $collectionId
     * @param callable $url
     * @return callable
     */
    public static function documentDelete(
        Http $utopia,
        string $databaseId,
        string $collectionId,
        callable $url,
    ): callable {
        return static fn ($type, $args, $context, $info) => new Swoole(function (callable $resolve, callable $reject) use ($utopia, $databaseId, $collectionId, $url, $args) {
            $utopia = $utopia->context()->get('utopia:graphql');
            $request = $utopia->context()->get('request');
            $response = $utopia->context()->get('response');

            self::resolve(
                $utopia,
                $request,
                $response,
                $resolve,
                $reject,
                prepareRequest: static function (Request $request) use ($databaseId, $collectionId, $url, $args): void {
                    $request->setMethod('DELETE');
                    $request->setURI($url($databaseId, $collectionId, $args));
                }
            );
        });
    }

    /**
     * @param Http $utopia
     * @param Request $request
     * @param Response $response
     * @param callable $resolve
     * @param callable $reject
     * @param callable|null $beforeResolve
     * @param callable|null $prepareRequest
     * @return void
     * @throws Exception
     */
    private static function resolve(
        Http $utopia,
        Request $request,
        Response $response,
        callable $resolve,
        callable $reject,
        ?callable $beforeResolve = null,
        ?callable $prepareRequest = null,
    ): void {
        /** @var ResolverLock $lock */
        $lock = $utopia->context()->get('resolverLock');
        /** @var Authorization $authorization */
        $authorization = $utopia->context()->get('authorization');

        $lock->acquire();

        try {
            $request = clone $request;
            $request->addHeader('x-appwrite-source', 'graphql');

            // Drop json content type so post args are used directly.
            if (\str_starts_with($request->getHeaderLine('content-type'), 'application/json')) {
                $request->removeHeader('content-type');
            }

            if ($prepareRequest) {
                $prepareRequest($request);
            }

            /** @var Response $resolverResponse */
            $resolverResponse = clone $utopia->context()->get('response');
            $utopia->context()->set('request', static fn () => $request);
            $utopia->context()->set('response', static fn () => $resolverResponse);
            // The organization comes from the matched route, so resolve it, and the key and
            // anything else built from it, for this field's route rather than /v1/graphql.
            $utopia->context()->scope('team');
            $resolverResponse->setContentType(Response::CONTENT_TYPE_NULL);
            $resolverResponse->setSent(false);

            $request->setRoute($utopia->match($request)?->route);

            // Roles a field grants itself end with that field, and so does the
            // authorization status: a field's hooks may disable authorization for
            // its own route, which must not carry over to the fields after it.
            $status = $authorization->getStatus();
            try {
                $authorization->withRoles(
                    $authorization->getRoles(),
                    fn () => $utopia->execute($request, $resolverResponse)
                );
            } finally {
                $authorization->setStatus($status);
            }

            self::mergeResponseSideEffects($resolverResponse, $response);

            if ($resolverResponse->isSent()) {
                $response
                    ->setStatusCode($resolverResponse->getStatusCode())
                    ->setSent(true);

                $resolve(null);
                return;
            }

            $payload = $resolverResponse->getPayload();
            $statusCode = $resolverResponse->getStatusCode();
        } catch (\Throwable $e) {
            $reject($e);
            return;
        } finally {
            $lock->release();
        }

        if ($statusCode < 200 || $statusCode >= 400) {
            $reject(new GQLException(
                message: $payload['message'],
                code: $statusCode
            ));
            return;
        }

        $payload = self::escapePayload($payload, 1);

        if ($beforeResolve) {
            $payload = $beforeResolve($payload);
        }

        $resolve($payload);
    }

    private static function escapePayload(array|\stdClass $payload, int $depth, bool $escapeObjects = false): array|\stdClass
    {
        if ($depth > System::getEnv('_APP_GRAPHQL_MAX_DEPTH', 3)) {
            return $payload;
        }

        $object = $payload instanceof \stdClass;
        $payload = (array)$payload;
        foreach ($payload as $key => $value) {
            // Escape after recursing, so an array held under a $-prefixed key
            // is written once, to the escaped key, rather than resurrecting the
            // original key the escape had just removed.
            if (\is_array($value) || ($escapeObjects && $value instanceof \stdClass)) {
                $value = self::escapePayload($value, $depth + 1, $escapeObjects);
                $payload[$key] = $value;
            }

            if (\str_starts_with($key, '$')) {
                $escapedKey = \str_replace('$', '_', $key);
                $payload[$escapedKey] = $value;
                unset($payload[$key]);
            }
        }

        return $object ? (object)$payload : $payload;
    }
}
