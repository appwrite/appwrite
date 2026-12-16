<?php

declare(strict_types=1);

namespace Utopia\Abuse\Tests\E2E;

use DivisionByZeroError;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\PreserveGlobalState;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use TypeError;
use Utopia\Abuse\Adapter\SlidingWindow;
use Utopia\Abuse\Result;
use Utopia\Abuse\Tests\TimeLimit\Memory;
use Utopia\Abuse\Tests\TimeLimit\Store;
use Utopia\Abuse\Tests\TokenBucket\Fixed;

final class ResultTest extends TestCase
{
    private static string|false $original;

    public static function setUpBeforeClass(): void
    {
        self::$original = getenv('_APP_EXTENSION_LIBRARIES');
        $libraries = array_diff(array_map(trim(...), explode(',', (string) self::$original)), ['', 'abuse-result']);
        if (!(new ReflectionClass(Result::class))->isInternal()) {
            $libraries[] = 'abuse-result';
        }
        self::assertTrue(putenv('_APP_EXTENSION_LIBRARIES=' . implode(',', $libraries)));
    }

    public static function tearDownAfterClass(): void
    {
        putenv(self::$original === false ? '_APP_EXTENSION_LIBRARIES' : '_APP_EXTENSION_LIBRARIES=' . self::$original);
    }

    /** @return array{bool, list<string>} */
    #[RunInSeparateProcess]
    #[PreserveGlobalState(false)]
    public function testIsolatedResults(): array
    {
        return [(new ReflectionClass(Result::class))->isInternal(), self::results()];
    }

    /** @param array{bool, list<string>} $other */
    #[Depends('testIsolatedResults')]
    public function testPhpAndExtensionAgree(array $other): void
    {
        self::assertNotSame($other[0], (new ReflectionClass(Result::class))->isInternal());
        self::assertSame($other[1], self::results());
    }

    /** @return list<string> */
    private static function results(): array
    {
        $class = new ReflectionClass(Result::class);
        self::assertTrue($class->isFinal());
        self::assertTrue($class->isReadOnly());
        foreach ($class->getProperties() as $property) {
            self::assertTrue($property->isPromoted());
            self::assertTrue($property->isPublic());
            self::assertTrue($property->isReadOnly());
        }

        try {
            Result::window(1, 0, PHP_INT_MAX, 1);
            self::fail('An out-of-range reset time must not wrap');
        } catch (TypeError $error) {
            self::assertStringContainsString('$reset', $error->getMessage());
        }
        try {
            Result::bucket(1, 0.0, 0.5, 1000.0, false);
            self::fail('A bucket without a refill rate has no reset time');
        } catch (DivisionByZeroError $error) {
            self::assertSame('Division by zero', $error->getMessage());
        }

        $fixed = new Memory('key', 2, 60, new Store(1000));
        $results = [
            new Result(reset: 1020, limited: false, remaining: 1, limit: 2),
            $fixed->peek(), $fixed->check(), $fixed->check(), $fixed->check(),
        ];
        $fixed->release();
        $results[] = $fixed->check();
        $results[] = new Memory('key', 0, 60, new Store(1000))->check();
        // A single window spanning both PHP processes, without an external clock.
        $sliding = new SlidingWindow\None('key', 3, PHP_INT_MAX);
        $results[] = $sliding->peek();
        $results[] = $sliding->check();
        foreach ([0.0, 0.5, 1.0, 1.5, 2.0] as $available) {
            $bucket = new Fixed(2, 0.1, $available, 1000.25);
            $results[] = $bucket->peek();
            $results[] = $bucket->check();
        }

        return array_map(serialize(...), $results);
    }
}
