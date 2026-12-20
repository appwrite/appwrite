<?php

declare(strict_types=1);

namespace Tests\Unit\SDK;

use Appwrite\SDK\AuthType;
use Appwrite\SDK\Method;
use PHPUnit\Framework\TestCase;
use Utopia\Http\Http;
use Utopia\Http\Route;
use Utopia\System\System;

/**
 * Distribution ships behind the SDK preview until it is generally available. Its SDK methods
 * serve only the console and server SDKs, and its runner, lease, event and webhook routes
 * never reach a spec.
 */
final class DistributionMethodsTest extends TestCase
{
    private const string PATH = '/v1/distribution';

    private const string NAMESPACE = 'distribution';

    /**
     * @var array<string, Route> Route id (`METHOD /path`) to its route.
     */
    private static array $routes = [];

    public static function setUpBeforeClass(): void
    {
        require_once __DIR__ . '/../../../app/controllers/general.php';

        foreach (Http::getRoutes() as $verb => $routes) {
            foreach ($routes as $route) {
                if (self::belongs($route)) {
                    self::$routes[$verb . ' ' . $route->getPath()] = $route;
                }
            }
        }

        \ksort(self::$routes);
    }

    public function testMethodsServeConsoleAndServer(): void
    {
        $methods = $this->methods();
        $this->assertNotEmpty($methods, 'No Distribution SDK methods were registered.');

        foreach ($methods as $id => $method) {
            $this->assertSame(self::NAMESPACE, $method->getNamespace(), $id . ' must be in the distribution namespace.');
            $this->assertSame([AuthType::ADMIN, AuthType::KEY], $method->getAuth(), $id . ' must serve only the console (ADMIN) and server (KEY) SDKs.');
        }
    }

    public function testMethodsAreHiddenUntilPreview(): void
    {
        $hidden = System::getEnv('_APP_SDK_PREVIEW', 'disabled') !== 'enabled';
        $methods = $this->methods();
        $this->assertNotEmpty($methods, 'No Distribution SDK methods were registered.');

        foreach ($methods as $id => $method) {
            $this->assertSame($hidden, $method->isHidden(), $id . ' must set hide: System::getEnv(\'_APP_SDK_PREVIEW\', \'disabled\') !== \'enabled\'.');
        }
    }

    public function testRoutesWithoutMethodsAreUndocumented(): void
    {
        $routes = \array_filter(self::$routes, fn (Route $route): bool => $this->methodsOf($route) === []);
        $this->assertNotEmpty($routes, 'No Distribution routes without an SDK method were registered.');

        foreach ($routes as $id => $route) {
            $this->assertFalse($route->getLabel('docs', true), $id . ' has no SDK method, so it must set docs to false to stay out of every spec.');
        }
    }

    private static function belongs(Route $route): bool
    {
        $path = $route->getPath();
        if ($path === self::PATH || \str_starts_with($path, self::PATH . '/')) {
            return true;
        }

        $sdk = $route->getLabel('sdk', false);
        foreach (\is_array($sdk) ? $sdk : [$sdk] as $method) {
            if ($method instanceof Method && $method->getNamespace() === self::NAMESPACE) {
                return true;
            }
        }

        return false;
    }

    /**
     * @return array<string, Method> Route id and SDK method name to the method.
     */
    private function methods(): array
    {
        $methods = [];

        foreach (self::$routes as $id => $route) {
            foreach ($this->methodsOf($route) as $method) {
                $methods[$id . ' (' . $method->getMethodName() . ')'] = $method;
            }
        }

        return $methods;
    }

    /**
     * @return list<Method>
     */
    private function methodsOf(Route $route): array
    {
        $sdk = $route->getLabel('sdk', false);

        return \array_values(\array_filter(\is_array($sdk) ? $sdk : [$sdk], fn (mixed $method): bool => $method instanceof Method));
    }
}
