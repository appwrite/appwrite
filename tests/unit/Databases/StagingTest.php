<?php

declare(strict_types=1);

namespace Tests\Unit\Databases;

use Appwrite\Platform\Modules\Databases\Http\Databases\Action;
use PDO;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Database\Adapter\SQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception as DatabaseException;
use Utopia\Database\Permission;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

final class StagingTest extends TestCase
{
    public function testAFailedPurgeAfterStagingIsNotThrown(): void
    {
        $adapter = new SQLite(new PDO('sqlite::memory:', options: [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION]));
        $database = new class ($adapter, new Cache(new None())) extends Database {
            public int $purges = 0;

            #[\Override]
            public function purgeCachedDocument(string $collection, string $id): void
            {
                $this->purges++;

                throw new DatabaseException('The cache refused the purge');
            }
        };
        $authorization = new Authorization();
        $authorization->addRole(Role::any()->toString());
        $database
            ->setAuthorization($authorization)
            ->setDatabase('staging')
            ->setNamespace('staging_' . \uniqid());
        $database->create();
        $any = [Permission::create(Role::any()), Permission::read(Role::any()), Permission::update(Role::any())];
        $database->createCollection(Collection::create(
            id: 'transactions',
            attributes: [Attribute::string('status', size: 16), Attribute::integer('operations'), Attribute::datetime('expiresAt')],
            permissions: $any,
        ));
        $database->createCollection(Collection::create(
            id: 'transactionLogs',
            attributes: [Attribute::string('action', size: 32)],
            permissions: $any,
        ));
        $database->createDocument('transactions', new Document([
            '$id' => 'open',
            'status' => 'pending',
            'operations' => 0,
            'expiresAt' => DateTime::addSeconds(new \DateTime(), 60),
        ]));

        $action = new class () extends Action {
            /**
             * @param array<Document> $logs
             */
            public function add(Database $database, string $transactionId, array $logs): Document
            {
                return $this->stage($database, $transactionId, $logs, [], 10);
            }
        };
        $transaction = $action->add($database, 'open', [new Document(['action' => 'create'])]);

        $this->assertSame(1, $database->purges);
        $this->assertSame(1, $transaction->getAttribute('operations'));
        $this->assertSame(1, $database->count('transactionLogs'));
    }
}
