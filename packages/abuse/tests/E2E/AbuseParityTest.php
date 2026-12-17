<?php

declare(strict_types=1);

namespace Utopia\Abuse\Tests\E2E;

use DivisionByZeroError;
use InvalidArgumentException;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\PreserveGlobalState;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use TypeError;
use Utopia\Abuse\Adapter\SlidingWindow;
use Utopia\Abuse\Challenge\Identity;
use Utopia\Abuse\Result;
use Utopia\Abuse\Tests\TimeLimit\Memory;
use Utopia\Abuse\Tests\TimeLimit\Store;
use Utopia\Abuse\Tests\TokenBucket\Fixed;
use ValueError;

final class AbuseParityTest extends TestCase
{
    private static string|false $original;

    public static function setUpBeforeClass(): void
    {
        self::$original = getenv('_APP_EXTENSION_LIBRARIES');
        $libraries = array_diff(array_map(trim(...), explode(',', (string) self::$original)), ['', 'abuse-result', 'abuse-identity']);
        if (!new ReflectionClass(Result::class)->isInternal()) {
            $libraries[] = 'abuse-result';
        }
        if (!new ReflectionClass(Identity::class)->isInternal()) {
            $libraries[] = 'abuse-identity';
        }
        self::assertTrue(putenv('_APP_EXTENSION_LIBRARIES=' . implode(',', $libraries)));
    }

    public static function tearDownAfterClass(): void
    {
        putenv(self::$original === false ? '_APP_EXTENSION_LIBRARIES' : '_APP_EXTENSION_LIBRARIES=' . self::$original);
    }

    /** @return array{bool, bool, list<string>, list<string>} */
    #[RunInSeparateProcess]
    #[PreserveGlobalState(false)]
    public function testIsolatedResults(): array
    {
        return [new ReflectionClass(Result::class)->isInternal(), new ReflectionClass(Identity::class)->isInternal(), self::results(), self::identities()];
    }

    /** @param array{bool, bool, list<string>, list<string>} $other */
    #[Depends('testIsolatedResults')]
    public function testPhpAndExtensionAgree(array $other): void
    {
        self::assertNotSame($other[0], new ReflectionClass(Result::class)->isInternal());
        self::assertNotSame($other[1], new ReflectionClass(Identity::class)->isInternal());
        self::assertSame($other[2], self::results());
        self::assertSame($other[3], self::identities());
    }

    /** @return list<string> */
    private static function identities(): array
    {
        $class = new ReflectionClass(Identity::class);
        self::assertTrue($class->isFinal());
        self::assertTrue($class->isReadOnly());
        foreach ($class->getProperties() as $property) {
            self::assertTrue($property->isPromoted());
            self::assertTrue($property->isPrivate());
            self::assertTrue($property->isReadOnly());
        }

        $results = [];
        foreach ([new Identity(), new Identity(ipv6Bits: 36), new Identity(20, 128), new Identity(0, 0)] as $identity) {
            $results[] = serialize($identity);
            foreach ([' 203.0.113.45 ', '2001:db8:abcd::1', '::ffff:192.0.2.1', '::1.2.3.4', '', "bad\xff"] as $ip) {
                $results[] = $identity->ipPrefix($ip);
            }
            $results[] = $identity->userAgentHash("agent\x00\xff");
            try {
                $prefix = $identity->ipPrefix("a\0b");
                self::fail('Expected ValueError for an embedded zero, got ' . bin2hex($prefix));
            } catch (ValueError $error) {
                $results[] = $error->getMessage();
            }
        }
        foreach ([[-1, 48], [24, 129]] as [$v4, $v6]) {
            try {
                new Identity($v4, $v6);
                self::fail('Invalid prefix lengths must throw');
            } catch (InvalidArgumentException $error) {
                $results[] = $error->getMessage();
            }
        }

        return $results;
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

        $slow = new Fixed(2, 1.0e-20, 0.5, 1000.0)->check();
        self::assertTrue($slow->limited);
        self::assertSame(PHP_INT_MAX, $slow->reset);
        $results[] = $slow;

        $full = new Fixed(PHP_INT_MAX, 1.0, (float) PHP_INT_MAX, 1000.0)->peek();
        self::assertFalse($full->limited);
        self::assertSame(PHP_INT_MAX - 1, $full->remaining);
        $results[] = $full;

        return array_map(serialize(...), $results);
    }
}
