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
use Utopia\Abuse\Challenge\ProofOfWork\Result as ProofResult;
use Utopia\Abuse\Challenge\ProofOfWork\Token as ProofToken;
use Utopia\Abuse\Challenge\Result as ChallengeResult;
use Utopia\Abuse\Challenge\Status;
use Utopia\Abuse\Challenge\Token;
use Utopia\Abuse\Result;
use Utopia\Abuse\Tests\TimeLimit\Memory;
use Utopia\Abuse\Tests\TimeLimit\Store;
use Utopia\Abuse\Tests\TokenBucket\Fixed;
use ValueError;

final class AbuseParityTest extends TestCase
{
    private const array LIBRARIES = [
        Result::class => 'abuse-result',
        Identity::class => 'abuse-identity',
        Status::class => 'abuse-challenge-types',
        Token::class => 'abuse-challenge-types',
        ProofToken::class => 'abuse-challenge-types',
        ChallengeResult::class => 'abuse-challenge-types',
        ProofResult::class => 'abuse-challenge-types',
    ];

    private static string|false $original;

    /** @return array<class-string, bool> */
    private static function backends(): array
    {
        $backends = [];
        foreach (self::LIBRARIES as $class => $library) {
            $backends[$class] = new ReflectionClass($class)->isInternal();
        }

        return $backends;
    }

    public static function setUpBeforeClass(): void
    {
        self::$original = getenv('_APP_EXTENSION_LIBRARIES');
        $libraries = array_diff(array_map(trim(...), explode(',', (string) self::$original)), [''], self::LIBRARIES);
        foreach (self::backends() as $class => $internal) {
            if (!$internal) {
                $libraries[] = self::LIBRARIES[$class];
            }
        }
        $libraries = array_unique($libraries);
        self::assertTrue(putenv('_APP_EXTENSION_LIBRARIES=' . implode(',', $libraries)));
    }

    public static function tearDownAfterClass(): void
    {
        putenv(self::$original === false ? '_APP_EXTENSION_LIBRARIES' : '_APP_EXTENSION_LIBRARIES=' . self::$original);
    }

    /** @return array{array<class-string, bool>, list<string>, list<string>, list<string>} */
    #[RunInSeparateProcess]
    #[PreserveGlobalState(false)]
    public function testIsolatedResults(): array
    {
        return [self::backends(), self::results(), self::identities(), self::challengeTypes()];
    }

    /** @param array{array<class-string, bool>, list<string>, list<string>, list<string>} $other */
    #[Depends('testIsolatedResults')]
    public function testPhpAndExtensionAgree(array $other): void
    {
        foreach (self::backends() as $class => $internal) {
            self::assertNotSame($other[0][$class], $internal, $class);
        }
        self::assertSame($other[1], self::results());
        self::assertSame($other[2], self::identities());
        self::assertSame($other[3], self::challengeTypes());
    }

    /** @return list<string> */
    private static function challengeTypes(): array
    {
        $results = [];
        $status = new ReflectionClass(Status::class);
        self::assertTrue($status->isEnum());
        self::assertTrue($status->isFinal());
        $results[] = serialize($status->getModifiers());
        foreach (Status::cases() as $case) {
            self::assertSame($case, Status::from($case->value));
            self::assertSame($case, Status::tryFrom($case->value));
            $result = new ChallengeResult($case);
            self::assertSame($case === Status::Valid, $result->isValid());
            $results[] = serialize($result);
            $results[] = serialize(new ProofResult($case));
            $results[] = serialize([$case->name, $case->value, $case]);
        }
        $results[] = serialize(Status::tryFrom('unknown'));

        $custom = new readonly class (Status::Valid) extends ChallengeResult {
        };
        self::assertTrue($custom->isValid());
        $results[] = serialize(get_object_vars($custom));

        $error = new InvalidArgumentException('synthetic');
        $claims = ['nested' => [0, false, "a\0b"], 7 => null];
        $failed = new ProofResult(Status::Unavailable, error: $error);
        self::assertSame($error, $failed->error);
        self::assertFalse($failed->isValid());
        $results[] = serialize([$failed->claims, $failed->difficulty, $failed->elapsedMs]);
        $passed = new ProofResult(Status::Valid, $claims, elapsedMs: 42, difficulty: 8);
        $claims['nested'][0] = 5;
        self::assertTrue($passed->isValid());
        $results[] = serialize(clone $passed);
        $results[] = serialize(get_object_vars($passed));

        $base = new Token(value: "a\0b");
        $subclass = new readonly class ($base->value) extends Token {
        };
        $results[] = $subclass->value;
        $proof = new ProofToken(difficulty: 9, nonce: "n\xff", value: $base->value);
        foreach ([$base, $proof] as $token) {
            $results[] = serialize($token);
            $results[] = serialize(clone $token);
            $results[] = serialize(get_object_vars($token));
        }
        foreach ([Token::class, ProofToken::class, ChallengeResult::class, ProofResult::class] as $class) {
            $reflection = new ReflectionClass($class);
            self::assertTrue($reflection->isReadOnly());
            foreach ($reflection->getMethod('__construct')->getParameters() as $param) {
                $results[] = serialize([
                    $param->getName(), $param->isPromoted(), (string) $param->getType(),
                    $param->isDefaultValueAvailable(), $param->isDefaultValueAvailable() ? $param->getDefaultValue() : null,
                ]);
            }
            foreach ($reflection->getProperties() as $property) {
                self::assertTrue($property->isPromoted());
                self::assertTrue($property->isReadOnly());
            }
        }

        return $results;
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
        foreach (['window', 'bucket'] as $factory) {
            self::assertSame(Result::class, (string) $class->getMethod($factory)->getReturnType(), $factory);
        }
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
