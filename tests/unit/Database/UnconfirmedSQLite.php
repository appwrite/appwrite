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
 * SQLite whose next outermost commits can end with an unknown result.
 */
final class UnconfirmedSQLite extends SQLite
{
    /**
     * @var list<?bool>
     */
    private array $commits = [];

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
     * Decide the next outermost commits in order: null is confirmed, a bool is an unknown result
     * and says whether the commit was stored.
     */
    public function planCommits(?bool ...$commits): void
    {
        $this->commits = \array_values($commits);
    }

    /**
     * Report an unknown result as the cause of the adapter's own error.
     */
    public function wrapUnconfirmed(): void
    {
        $this->wrapped = true;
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
        $stored = $this->inTransaction === 1 ? \array_shift($this->commits) : null;
        if ($stored === null) {
            return parent::commitTransaction();
        }

        if ($stored) {
            parent::commitTransaction();
            // The caller still counts its transaction as open and rolls it back
            $this->startTransaction();
        }

        throw new UnconfirmedException('Failed to commit transaction: the commit could not be confirmed');
    }
}
