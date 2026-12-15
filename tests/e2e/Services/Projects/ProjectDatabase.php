<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Projects;

use Swoole\Coroutine;
use Utopia\Database\Validator\Authorization;

use function Swoole\Coroutine\run;

trait ProjectDatabase
{
    /**
     * @param callable(mixed): mixed $callback receives the server's database factory, untyped as an edition may register its own
     */
    private function withFactory(callable $callback): mixed
    {
        $read = function () use ($callback): mixed {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            return $authorization->skip(fn () => $callback($factory));
        };

        if (Coroutine::getCid() >= 0) {
            return $read();
        }

        // Report assertion failures to PHPUnit outside the coroutine.
        $error = null;
        $result = null;
        run(function () use ($read, &$result, &$error): void {
            try {
                $result = $read();
            } catch (\Throwable $th) {
                $error = $th;
            }
        });
        if ($error !== null) {
            throw $error;
        }
        return $result;
    }
}
