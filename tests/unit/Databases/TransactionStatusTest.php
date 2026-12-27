<?php

declare(strict_types=1);

namespace Tests\Unit\Databases;

use Appwrite\Databases\TransactionState;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Delete as DeletePublisher;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Functions\EventProcessor;
use Appwrite\Platform\Modules\Databases\Http\Databases\Transactions\Update;
use Appwrite\Usage\Context;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Swoole\Coroutine;
use Swoole\Runtime;
use Tests\Unit\Database\UnconfirmedSQLite;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Exception\Unconfirmed as UnconfirmedException;
use Utopia\Database\Permission;
use Utopia\Database\Role;

use function Swoole\Coroutine\run;

require_once __DIR__ . '/../../../src/Appwrite/Platform/Modules/Databases/Constants.php';

/**
 * The status a transaction keeps when its commit fails.
 */
final class TransactionStatusTest extends TestCase
{
    private UnconfirmedSQLite $project;

    private Database $dbForProject;

    private UnconfirmedSQLite $adapter;

    private Database $dbForDatabases;

    protected function setUp(): void
    {
        $permissions = [Permission::create(Role::any()), Permission::read(Role::any()), Permission::update(Role::any()), Permission::delete(Role::any())];

        $this->project = UnconfirmedSQLite::memory();
        $this->dbForProject = $this->project->database('project');
        $this->dbForProject->createCollection(Collection::create(
            id: 'transactions',
            attributes: [Attribute::string('status', size: 16), Attribute::integer('operations'), Attribute::datetime('expiresAt')],
            permissions: $permissions,
        ));
        $this->dbForProject->createCollection(Collection::create(
            id: 'transactionLogs',
            attributes: [
                Attribute::string('transactionInternalId', size: 64),
                Attribute::string('databaseInternalId', size: 64),
                Attribute::string('collectionInternalId', size: 64),
                Attribute::string('documentId', size: 64),
                Attribute::string('action', size: 32),
                Attribute::string('data', size: 1024),
            ],
            permissions: $permissions,
        ));
        $this->dbForProject->createCollection(Collection::create(
            id: 'databases',
            attributes: [Attribute::string('database', size: 64)],
            permissions: $permissions,
        ));
        $database = $this->dbForProject->createDocument('databases', new Document(['$id' => 'main', 'database' => 'dsn']));
        $transaction = $this->dbForProject->createDocument('transactions', new Document([
            '$id' => 'open',
            'status' => 'pending',
            'operations' => 1,
            'expiresAt' => DateTime::addSeconds(new \DateTime(), 60),
        ]));

        $this->adapter = UnconfirmedSQLite::memory();
        $this->dbForDatabases = $this->adapter->database('databases');
        $collection = "database_{$database->getSequence()}_collection_1";
        $this->dbForDatabases->createCollection(Collection::create(id: $collection, attributes: [Attribute::string('title', size: 64)], permissions: $permissions));
        $this->dbForDatabases->createDocument($collection, new Document(['$id' => 'post', 'title' => 'Post']));

        $this->dbForProject->createDocument('transactionLogs', new Document([
            'transactionInternalId' => (string) $transaction->getSequence(),
            'databaseInternalId' => (string) $database->getSequence(),
            'collectionInternalId' => '1',
            'documentId' => 'post',
            'action' => 'delete',
        ]));
    }

    public function testATransactionWhoseCommitResultIsUnknownKeepsTheStatusCommitting(): void
    {
        $this->adapter->planCommits(true);

        try {
            $this->commit(fn (): Database => $this->dbForDatabases);
            $this->fail('The unknown commit result is reported');
        } catch (UnconfirmedException) {
        }

        $this->assertSame('committing', $this->storedStatus());
    }

    public function testAnUnknownCommitResultReportedAsACauseKeepsTheStatusCommitting(): void
    {
        $this->adapter->planCommits(true);
        $this->adapter->wrapUnconfirmed();

        try {
            $this->commit(fn (): Database => $this->dbForDatabases);
            $this->fail('The unknown commit result is reported');
        } catch (\RuntimeException $error) {
            $this->assertInstanceOf(UnconfirmedException::class, $error->getPrevious());
        }

        $this->assertSame('committing', $this->storedStatus());
    }

    public function testATransactionWhoseCommitFailsIsMarkedFailed(): void
    {
        try {
            $this->commit(static fn (): never => throw new \RuntimeException('No database'));
            $this->fail('The failure is reported');
        } catch (\RuntimeException $error) {
            $this->assertSame('No database', $error->getMessage());
        }

        $this->assertSame('failed', $this->storedStatus());
    }

    #[DataProvider('laterTries')]
    public function testAStatusThatCannotBeStoredIsTriedAgainAfterTheAnswer(int $lost, string $status): void
    {
        // The claim is stored, the next tries to store `failed` are not.
        $this->project->planCommits(null, ...\array_fill(0, $lost, false));

        $reported = $answered = null;
        $seconds = 0.0;
        // run() leaves every runtime hook on, which breaks the later tests that start a process. A
        // failed assertion inside it would end PHP, so the assertions follow it.
        $hooks = Runtime::getHookFlags();
        try {
            run(function () use (&$reported, &$answered, &$seconds): void {
                $started = \hrtime(true);
                try {
                    $this->commit(static fn (): never => throw new \RuntimeException('No database'));
                } catch (\Throwable $error) {
                    $reported = $error;
                }
                $seconds = (\hrtime(true) - $started) / 1e9;
                $answered = $this->storedStatus();

                // End each pause between the tries early.
                $this->endPauses();
            });
        } finally {
            Runtime::setHookFlags($hooks);
        }

        $this->assertInstanceOf(\RuntimeException::class, $reported);
        $this->assertSame('No database', $reported->getMessage());
        $this->assertLessThan(0.5, $seconds, 'The answer waits for no further try');
        $this->assertSame('committing', $answered);
        $this->assertSame($status, $this->storedStatus());
    }

    /**
     * @return array<string, array{int, string}>
     */
    public static function laterTries(): array
    {
        return [
            'the second try is stored' => [1, 'failed'],
            'the last try is stored' => [5, 'failed'],
            'no try is stored' => [6, 'committing'],
        ];
    }

    private function endPauses(): void
    {
        for ($pause = 0; $pause < 5; $pause++) {
            foreach (Coroutine::listCoroutines() as $coroutine) {
                if ($coroutine !== Coroutine::getCid()) {
                    Coroutine::cancel($coroutine);
                }
            }
            Coroutine::sleep(0.01);
        }
    }

    private function storedStatus(): string
    {
        return $this->dbForProject->getDocument('transactions', 'open')->getAttribute('status');
    }

    private function commit(callable $getDatabasesDB): void
    {
        $authorization = $this->dbForProject->getAuthorization();
        $this->dbForDatabases->setAuthorization($authorization);

        (new Update())->action(
            'open',
            true,
            false,
            new Document(['$id' => 'project', '$sequence' => '1', 'database' => 'dsn']),
            $this->createStub(Response::class),
            $this->dbForProject,
            $getDatabasesDB,
            new User(),
            $this->createStub(TransactionState::class),
            $this->createStub(DeletePublisher::class),
            $this->createStub(Event::class),
            $this->createStub(Context::class),
            $this->createStub(Event::class),
            $this->createStub(FunctionPublisher::class),
            $this->createStub(Event::class),
            $authorization,
            $this->createStub(EventProcessor::class),
        );
    }
}
