<?php

declare(strict_types=1);

namespace Tests\Unit\Database;

use PDO;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Database;
use Utopia\Database\Exception\Unconfirmed as UnconfirmedException;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

/**
 * SQLite whose next outermost commit ends with an unknown result.
 */
final class UnconfirmedSQLite extends SQLite
{
    private bool $unconfirmed = false;

    private bool $stored = true;

    private bool $wrapped = false;

    public static function memory(): self
    {
        return new self(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));
    }

    public function database(string $name): Database
    {
        $authorization = new Authorization();
        $authorization->addRole(Role::any()->toString());
        $database = new Database($this, new Cache(new None()));
        $database->setAuthorization($authorization)->setDatabase($name)->setNamespace($name . '_' . \uniqid());
        $database->create();

        return $database;
    }

    /**
     * @param bool $stored Whether the commit took place on the server
     * @param bool $wrapped Whether the adapter reports it as the cause of its own error
     */
    public function leaveNextCommitUnconfirmed(bool $stored, bool $wrapped = false): void
    {
        $this->unconfirmed = true;
        $this->stored = $stored;
        $this->wrapped = $wrapped;
    }

    #[\Override]
    public function withTransaction(callable $callback): mixed
    {
        try {
            return parent::withTransaction($callback);
        } catch (UnconfirmedException $error) {
            throw $this->wrapped ? new \RuntimeException('The adapter could not confirm the commit', previous: $error) : $error;
        }
    }

    #[\Override]
    public function commitTransaction(): bool
    {
        if (!$this->unconfirmed || $this->inTransaction !== 1) {
            return parent::commitTransaction();
        }

        $this->unconfirmed = false;
        if ($this->stored) {
            parent::commitTransaction();
            // The caller still counts its transaction as open and rolls it back
            $this->startTransaction();
        }

        throw new UnconfirmedException('Failed to commit transaction: the commit could not be confirmed');
    }
}
