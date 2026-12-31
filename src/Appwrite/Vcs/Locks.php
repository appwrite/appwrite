<?php

namespace Appwrite\Vcs;

use Appwrite\Extend\Exception;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Query;

/**
 * Locks on work with a Git provider that only one process may do at a time,
 * such as rewriting a pull request comment or exchanging a refresh token.
 *
 * A lock is a document in the platform database's vcsCommentLocks collection,
 * which every region shares. Its sequence proves who holds it: a holder that
 * was taken over cannot release the lock of the one after it.
 */
readonly class Locks
{
    /**
     * Seconds after which a lock that was not released is taken over. A holder makes at most three
     * provider calls of 30 seconds each.
     */
    public const int ABANDONED_AFTER = 180;

    /** Attempts to take a lock, a second apart */
    private const int ATTEMPTS = 9;

    private const string COLLECTION = 'vcsCommentLocks';

    public function __construct(
        private Database $dbForPlatform,
    ) {
    }

    /**
     * Takes a lock, or takes over one left behind, and returns the sequence that proves who holds
     * it. Null when another holder outlasts the wait.
     */
    public function acquire(string $id, bool $throwOnError = false): ?string
    {
        for ($attempt = 1; $attempt <= self::ATTEMPTS; $attempt++) {
            try {
                return $this->take($id);
            } catch (\Throwable $error) {
                if ($attempt === self::ATTEMPTS) {
                    if ($throwOnError && !$error instanceof Duplicate) {
                        throw $error;
                    }
                    Console::warning('Failed to take vcs lock ' . $id . ': ' . $error->getMessage());
                }
            }

            if ($attempt < self::ATTEMPTS) {
                \sleep(1);
            }
        }

        return null;
    }

    public function isHeld(string $id, string $holder): bool
    {
        return !$this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->findOne(self::COLLECTION, [
            Query::equal('$id', [$id]),
            Query::equal('$sequence', [$holder]),
        ]))->isEmpty();
    }

    public function assertHeld(string $id, string $holder): void
    {
        if (!$this->dbForPlatform->withTransaction(fn () => $this->isHeld($id, $holder))) {
            throw new Exception(Exception::GENERAL_RESOURCE_LOCKED);
        }
    }

    /**
     * Releases a lock that is still the holder's own. A failure leaves it to be taken over, and
     * does not replace the outcome of the work.
     */
    public function release(string $id, string $holder): void
    {
        try {
            $this->dbForPlatform->getAuthorization()->skip(fn () => $this->remove($holder));
        } catch (\Throwable $error) {
            Console::warning('Failed to release vcs lock ' . $id . ': ' . $error->getMessage());
        }
    }

    private function take(string $id): string
    {
        return $this->dbForPlatform->getAuthorization()->skip(function () use ($id): string {
            try {
                return $this->create($id);
            } catch (Duplicate $error) {
                $current = $this->dbForPlatform->findOne(self::COLLECTION, [Query::equal('$id', [$id])]);

                if ($current->isEmpty() || new \DateTime($current->getCreatedAt()) >= new \DateTime('-' . self::ABANDONED_AFTER . ' seconds')) {
                    throw $error;
                }

                // Only the row read above is removed, so of several takers one creates the next.
                $this->remove((string) $current->getSequence());

                return $this->create($id);
            }
        });
    }

    private function create(string $id): string
    {
        return (string) $this->dbForPlatform->createDocument(self::COLLECTION, new Document(['$id' => $id]))->getSequence();
    }

    private function remove(string $holder): void
    {
        $this->dbForPlatform->deleteDocuments(self::COLLECTION, [Query::equal('$sequence', [$holder])]);
    }
}
