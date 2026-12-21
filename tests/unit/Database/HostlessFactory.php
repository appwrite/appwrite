<?php

namespace Tests\Unit\Database;

use Appwrite\Database\Factory;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Pool as DatabasePool;

/**
 * A factory whose pool adapters are not told their host, as Cloud's are not: asking one
 * for its hostname borrows a connection from its pool.
 */
final class HostlessFactory extends Factory
{
    #[\Override]
    protected function adapter(string $name): DatabasePool
    {
        $database = Config::getParam('mongodb-databases', [])[$name] ?? '';

        return (new DatabasePool($this->pools->get($name)))->setDatabase($database !== '' ? $database : $this->database);
    }
}
