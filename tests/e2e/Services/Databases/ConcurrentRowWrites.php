<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Databases;

use PDO;

trait ConcurrentRowWrites
{
    private function race(PDO $db, string $table, string $id, array $requests): array
    {
        // Hold the row until both servers reach the locking read.
        // PROCESSLIST shows this database user's own sessions without global privileges.
        $lock = $db->prepare("SELECT _id FROM $table WHERE _uid = ? FOR UPDATE");
        $waiting = $db->prepare("SELECT COUNT(*) FROM information_schema.PROCESSLIST
            WHERE ID <> CONNECTION_ID() AND LOCATE(?, INFO) > 0 AND INFO LIKE '%FOR UPDATE%'");
        $db->beginTransaction();
        try {
            $lock->execute([$id]);
            $this->assertIsInt($lock->fetchColumn());
            $deadline = microtime(true) + 10;
            $responses = $this->client->callConcurrently($requests, onProgress: function () use ($db, $waiting, $table, $deadline): void {
                if (!$db->inTransaction()) {
                    return;
                }
                $waiting->execute([$table]);
                if ($waiting->fetchColumn() === 2) {
                    $db->commit();
                } elseif (microtime(true) >= $deadline) {
                    $this->fail('Both requests must reach the row lock together');
                }
            });
            $this->assertFalse($db->inTransaction(), 'Requests finished without contending for the row');
            return $responses;
        } finally {
            if ($db->inTransaction()) {
                $db->rollBack();
            }
        }
    }
}
