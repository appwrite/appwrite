<?php

declare(strict_types=1);

namespace Tests\Unit\Promises;

use Appwrite\Promises\Swoole;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Swoole\Coroutine;

use function Swoole\Coroutine\run;

final class SwooleTest extends TestCase
{
    /**
     * A GraphQL batch returns its results in this order, so it must be the order of the
     * promises, not the order they complete in.
     */
    #[RunInSeparateProcess]
    public function testAllResolvesInTheOrderOfThePromises(): void
    {
        $values = null;

        run(function () use (&$values): void {
            $slow = new Swoole(function (callable $resolve): void {
                Coroutine::sleep(0.05);
                $resolve('first');
            });
            $fast = new Swoole(function (callable $resolve): void {
                $resolve('second');
            });

            Swoole::all([$slow, $fast])->then(function (array $result) use (&$values): void {
                $values = $result;
            });
        });

        // Identical arrays have the same keys in the same order, so this is a JSON list
        $this->assertSame(['first', 'second'], $values);
    }

    /**
     * Each GraphQL field and root mutation waits on a continuation, so it must run as soon
     * as the promise settles rather than on a polling interval.
     */
    #[RunInSeparateProcess]
    public function testThenRunsWhenThePromiseSettles(): void
    {
        $value = null;
        $elapsed = null;

        run(function () use (&$value, &$elapsed): void {
            $start = \microtime(true);
            $promise = new Swoole(function (callable $resolve): void {
                Coroutine::sleep(0.001);
                $resolve(0);
            });

            for ($i = 0; $i < 10; $i++) {
                $promise = $promise->then(function (int $value): int {
                    Coroutine::sleep(0.001);
                    return $value + 1;
                });
            }

            $promise->then(function (int $result) use (&$value, &$elapsed, $start): void {
                $value = $result;
                $elapsed = \microtime(true) - $start;
            });
        });

        $this->assertSame(10, $value);
        $this->assertLessThan(0.1, $elapsed);
    }

    #[RunInSeparateProcess]
    public function testResolveAdoptsAPendingPromise(): void
    {
        $fulfilled = null;
        $rejected = null;

        run(function () use (&$fulfilled, &$rejected): void {
            $inner = new Swoole(function (callable $resolve): void {
                Coroutine::sleep(0.01);
                $resolve('value');
            });
            (new Swoole(fn (callable $resolve) => $resolve($inner)))
                ->then(function (string $value) use (&$fulfilled): void {
                    $fulfilled = $value;
                });

            $error = new \Exception('error');
            $failing = new Swoole(function (callable $resolve, callable $reject) use ($error): void {
                Coroutine::sleep(0.01);
                $reject($error);
            });
            (new Swoole(fn (callable $resolve) => $resolve($failing)))
                ->then(null, function (\Throwable $reason) use (&$rejected): void {
                    $rejected = $reason;
                });
        });

        $this->assertSame('value', $fulfilled);
        $this->assertInstanceOf(\Exception::class, $rejected);
        $this->assertSame('error', $rejected->getMessage());
    }
}
