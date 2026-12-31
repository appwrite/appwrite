<?php

namespace Appwrite\Utopia\Database;

use Swoole\Coroutine;
use Utopia\Database\Cache\Repeater;

final class WorkerPurges
{
    /** A sleeping retry can keep the worker's event loop alive. WorkerExit can run repeatedly. */
    public static function drain(): void
    {
        static $draining = false;
        if ($draining || Repeater::count() === 0) {
            return;
        }

        $draining = true;
        $finish = static function () use (&$draining): void {
            try {
                Repeater::finish();
            } finally {
                $draining = false;
            }
        };

        if (Coroutine::getCid() > 0) {
            $finish();
        } elseif (Coroutine::create($finish) === false) {
            $draining = false;
        }
    }

    /** WorkerStop runs outside the event loop, after the last request or close handler. */
    public static function stop(): void
    {
        if (Repeater::count() > 0) {
            Coroutine\run(Repeater::finish(...));
        }
    }
}
