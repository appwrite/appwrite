<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Encryption\Fakes\RecordingMemory;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Exception\Duplicate;
use Utopia\Database\Validator\Authorization;

final class KeysTest extends TestCase
{
    private const string VARIABLE = '_APP_OPENSSL_KEY_V3';

    private string|false $environment = false;

    private RecordingMemory $storage;

    private Database $dbForPlatform;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        $this->environment = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . \base64_encode(\random_bytes(32)));

        // Platform reads and writes in production run with authorization on, so the store must skip it itself
        $authorization = new Authorization();

        $this->storage = new RecordingMemory();
        $this->dbForPlatform = (new Database($this->storage, new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('keys')
            ->setAuthorization($authorization);
        $this->dbForPlatform->create();

        // CE's own schema, not the merged Config an extending image adds to

        $schema = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projectKeys',
            attributes: $schema['attributes'],
            indexes: $schema['indexes'],
        ));

        $this->projectKeys = new Keys($this->dbForPlatform, new Env());
    }

    protected function tearDown(): void
    {
        \putenv($this->environment === false ? self::VARIABLE : self::VARIABLE . '=' . $this->environment);
    }

    public function testCreateStoresOnlyTheWrappedKey(): void
    {
        $project = $this->project('7');

        $this->projectKeys->create($project, 1);

        $row = $this->row('7-1');
        $key = $this->projectKeys->get($project, 1);

        $this->assertSame(32, \strlen($key));
        $this->assertSame('7', $row->getAttribute('projectInternalId'));
        $this->assertSame('project7', $row->getAttribute('projectId'));
        $this->assertSame(1, $row->getAttribute('version'));
        $this->assertSame('env', $row->getAttribute('wrapper'));
        $this->assertSame('3', $row->getAttribute('wrapperVersion'));
        $this->assertSame('aes-256-gcm', $row->getAttribute('algorithm'));
        $this->assertSame('active', $row->getAttribute('status'));
        $this->assertNull($row->getAttribute('retiredAt'));

        foreach ($row->getArrayCopy() as $attribute => $value) {
            $this->assertStringNotContainsString($key, \is_scalar($value) ? (string) $value : (string) \json_encode($value), "{$attribute} holds the plain key");
        }
        $this->assertStringNotContainsString($key, (string) \base64_decode($row->getAttribute('wrappedKey'), true));
    }

    public function testEachProjectAndVersionGetsItsOwnRandomKey(): void
    {
        $first = $this->project('7');
        $second = $this->project('8');

        $this->projectKeys->create($first, 1);
        $this->projectKeys->create($first, 2);
        $this->projectKeys->create($second, 1);

        $keys = [
            $this->projectKeys->get($first, 1),
            $this->projectKeys->get($first, 2),
            $this->projectKeys->get($second, 1),
        ];

        $this->assertCount(3, \array_unique($keys));
    }

    public function testGetReadsTheRowByItsIdOnceThenFromTheCache(): void
    {
        $project = $this->project('7');
        $this->projectKeys->create($project, 1);
        $this->dbForPlatform->purgeCachedDocument('projectKeys', '7-1');
        $this->storage->reads = [];

        $first = $this->projectKeys->get($project, 1);
        $second = $this->projectKeys->get($project, 1);

        $this->assertSame($first, $second);
        $this->assertSame(['projectKeys/7-1'], \array_values(\array_filter(
            $this->storage->reads,
            fn (string $read) => \str_starts_with($read, 'projectKeys/'),
        )));
    }

    public function testCreateRefusesWithoutMasterKey(): void
    {
        \putenv(self::VARIABLE);
        $project = $this->project('7');

        try {
            $this->projectKeys->create($project, 1);
            $this->fail('A key was created without a master key');
        } catch (\RuntimeException $error) {
            $this->assertSame('_APP_OPENSSL_KEY_V3 must be 32 random bytes in base64.', $error->getMessage());
        }

        $this->assertTrue($this->row('7-1')->isEmpty(), 'No row is stored');
    }

    public function testCreateRefusesVersionZero(): void
    {
        $project = $this->project('7');

        try {
            $this->projectKeys->create($project, 0);
            $this->fail('Version 0 was created, which projects.encryptionKeyVersion reserves for no key');
        } catch (\InvalidArgumentException $error) {
            $this->assertSame('Project key versions start at 1.', $error->getMessage());
        }

        $this->assertTrue($this->row('7-0')->isEmpty(), 'No row is stored');
    }

    public function testAnExistingVersionIsNeverReplaced(): void
    {
        $project = $this->project('7');
        $this->projectKeys->create($project, 1);
        $key = $this->projectKeys->get($project, 1);

        try {
            $this->projectKeys->create($project, 1);
            $this->fail('An existing version was created again');
        } catch (Duplicate) {
        }

        $this->dbForPlatform->purgeCachedDocument('projectKeys', '7-1');
        $this->assertSame($key, $this->projectKeys->get($project, 1));
    }

    public function testRowCopiedToAnotherProjectDoesNotUnwrap(): void
    {
        $this->projectKeys->create($this->project('7'), 1);
        $copy = $this->row('7-1')->getArrayCopy();
        $copy['$id'] = '8-1';
        $copy['projectInternalId'] = '8';
        $copy['projectId'] = 'project8';
        unset($copy['$sequence']);
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projectKeys', new Document($copy)));

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Wrapped key does not open with master key version 3.');

        $this->projectKeys->get($this->project('8'), 1);
    }

    public function testAKeyForAnAlgorithmThisServerDoesNotKnowIsRefused(): void
    {
        $project = $this->project('7');
        $this->projectKeys->create($project, 1);
        $key = $this->projectKeys->get($project, 1);

        $this->setAlgorithm('7-1', 'chacha20-poly1305');
        $error = null;
        try {
            $this->projectKeys->get($project, 1);
        } catch (\RuntimeException $caught) {
            $error = $caught;
        }

        $this->assertInstanceOf(\RuntimeException::class, $error, 'A key for an unknown algorithm was returned');
        $this->assertSame('Project key 7-1 is for chacha20-poly1305, which this server does not support.', $error->getMessage());

        // The algorithm alone refused it: the same row back on the known algorithm gives the same key
        $this->setAlgorithm('7-1', Keys::ALGORITHM);
        $this->assertSame($key, $this->projectKeys->get($project, 1));
    }

    public function testMissingVersionIsAnError(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('Project key 7-1 not found.');

        $this->projectKeys->get($this->project('7'), 1);
    }

    public function testBackfillCreatesKeyVersionOneAndSetsTheVersion(): void
    {
        $project = $this->addProject('old', 0);

        $this->assertTrue($this->projectKeys->backfill($project));

        $this->assertSame(32, \strlen($this->projectKeys->get($project, 1)));
        $this->assertSame(1, $this->version('old'));
    }

    public function testBackfillKeepsAKeyThatOpensAndFinishesAnInterruptedRun(): void
    {
        // A run stopped after the key and before the version
        $project = $this->addProject('old', 0);
        $this->projectKeys->create($project, 1);
        $key = $this->projectKeys->get($project, 1);

        $this->assertTrue($this->projectKeys->backfill($project));
        $this->assertTrue($this->projectKeys->backfill($project));

        $this->assertSame(1, $this->version('old'));
        $this->assertSame($key, $this->projectKeys->get($project, 1));
        $this->assertSame(1, $this->keyRows());
    }

    public function testBackfillSkipsAProjectThatIsGone(): void
    {
        $this->projects();

        $this->assertFalse($this->projectKeys->backfill(new Document(['$id' => 'gone', '$sequence' => '9'])));

        $this->assertSame(0, $this->keyRows());
    }

    public function testBackfillWritesTheKeyAndTheVersionTogether(): void
    {
        // Without the attribute the version write fails, and the key must roll back with it
        $this->projects(withVersion: false);
        $project = $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => 'old'])));

        try {
            $this->projectKeys->backfill($project);
            $this->fail('The version write must fail the backfill');
        } catch (\Throwable $error) {
            $this->assertNotInstanceOf(\UnexpectedValueException::class, $error);
        }

        $this->assertSame(0, $this->keyRows());
    }

    public function testBackfillRefusesAKeyThatDoesNotOpenAndKeepsIt(): void
    {
        $project = $this->addProject('old', 0);
        $this->projectKeys->create($project, 1);
        $wrapped = $this->row($project->getSequence() . '-1')->getAttribute('wrappedKey');
        $master = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . \base64_encode(\random_bytes(32)));

        try {
            $this->projectKeys->backfill($project);
            $this->fail('A key that does not open must fail the backfill');
        } catch (\UnexpectedValueException $error) {
            $this->assertSame('Key version 1 of project old exists and does not open.', $error->getMessage());
        }

        \putenv(self::VARIABLE . '=' . $master);
        $this->assertSame(0, $this->version('old'));
        $this->assertSame($wrapped, $this->row($project->getSequence() . '-1')->getAttribute('wrappedKey'));
    }

    public function testBackfillGivesTheConsoleItsKey(): void
    {
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);

        $this->assertTrue($this->projectKeys->backfill($console));
        $this->assertTrue($this->projectKeys->backfill($console));

        $this->assertSame(32, \strlen($this->projectKeys->get($console, 1)));
        $this->assertSame(1, $this->keyRows());
    }

    public function testBackfillOfAConsoleKeyAnotherServerJustCreatedKeepsIt(): void
    {
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);
        // Another server read no key, then this one created it: that server's insert is a duplicate
        $other = (new LateReadDatabase($this->storage, new Cache(new MemoryCache())))
            ->setDatabase('appwrite')
            ->setNamespace('keys')
            ->setAuthorization($this->dbForPlatform->getAuthorization());
        $this->assertTrue($this->projectKeys->backfill($console));
        $key = $this->projectKeys->get($console, 1);

        $this->assertTrue((new Keys($other, new Env()))->backfill($console));

        $this->assertSame($key, $this->projectKeys->get($console, 1));
        $this->assertSame(1, $this->keyRows());
    }

    public function testBackfillDryRunWritesNothing(): void
    {
        $project = $this->addProject('old', 0);
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);

        $this->assertTrue($this->projectKeys->backfill($project, commit: false));
        $this->assertTrue($this->projectKeys->backfill($console, commit: false));
        $this->assertFalse($this->projectKeys->backfill(new Document(['$id' => 'gone', '$sequence' => '9']), commit: false));

        $this->assertSame(0, $this->keyRows());
        $this->assertSame(0, $this->version('old'));
    }

    public static function unusableMasterKeys(): \Iterator
    {
        yield 'unset' => [null];
        yield 'not 32 bytes' => ['short'];
    }

    #[DataProvider('unusableMasterKeys')]
    public function testBackfillDryRunFailsAsTheCommitWouldWithoutAUsableMasterKey(?string $master): void
    {
        $project = $this->addProject('old', 0);
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);
        \putenv($master === null ? self::VARIABLE : self::VARIABLE . '=' . $master);

        foreach ([$project, $console] as $document) {
            $committed = $this->backfillError($document, true);
            $this->assertNotNull($committed, 'A commit cannot create a key without a usable master key');
            $this->assertEquals($committed, $this->backfillError($document, false), 'A dry run must fail as the commit does');
        }

        $this->assertSame(0, $this->keyRows());
        $this->assertSame(0, $this->version('old'));
    }

    public function testBackfillDryRunRefusesAKeyThatDoesNotOpen(): void
    {
        $project = $this->addProject('old', 0);
        $this->projectKeys->create($project, 1);
        $console = new Document(['$id' => 'console', '$sequence' => 'console']);
        $this->projectKeys->create($console, 1);
        \putenv(self::VARIABLE . '=' . \base64_encode(\random_bytes(32)));

        foreach ([$project, $console] as $document) {
            try {
                $this->projectKeys->backfill($document, commit: false);
                $this->fail('A dry run must refuse a key that does not open, as the commit does');
            } catch (\UnexpectedValueException $error) {
                $this->assertSame('Key version 1 of project ' . $document->getId() . ' exists and does not open.', $error->getMessage());
            }
        }

        $this->assertSame(0, $this->version('old'));
    }

    /**
     * The `projects` collection, with only the attribute the backfill writes.
     */
    private function projects(bool $withVersion = true): void
    {
        $attributes = (include __DIR__ . '/../../../../app/config/collections.php')['console']['projects']['attributes'];
        $this->dbForPlatform->createCollection(Collection::create(
            id: 'projects',
            attributes: $withVersion ? \array_values(\array_filter($attributes, fn ($attribute) => $attribute->key === 'encryptionKeyVersion')) : [],
        ));
    }

    /**
     * The class and message a backfill fails with, or null when it does not.
     *
     * @return array{0: class-string, 1: string}|null
     */
    private function backfillError(Document $project, bool $commit): ?array
    {
        try {
            $this->projectKeys->backfill($project, $commit);
        } catch (\Throwable $error) {
            return [$error::class, $error->getMessage()];
        }

        return null;
    }

    private function addProject(string $id, int $version): Document
    {
        $this->projects();

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->createDocument('projects', new Document(['$id' => $id, 'encryptionKeyVersion' => $version])));
    }

    private function version(string $id): int
    {
        $this->dbForPlatform->purgeCachedDocument('projects', $id);

        return (int) $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projects', $id))->getAttribute('encryptionKeyVersion');
    }

    private function keyRows(): int
    {
        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->count('projectKeys'));
    }

    private function project(string $sequence): Document
    {
        return new Document(['$id' => 'project' . $sequence, '$sequence' => $sequence]);
    }

    private function setAlgorithm(string $id, string $algorithm): void
    {
        $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->updateDocument('projectKeys', $id, new Document(['algorithm' => $algorithm])));
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);
    }

    private function row(string $id): Document
    {
        $this->dbForPlatform->purgeCachedDocument('projectKeys', $id);

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $id));
    }

    /**
     * A key that cannot be created rolls back the transaction it is created in, so the project create
     * endpoints leave no project without its key. E2E cannot make key creation fail without a test-only
     * switch in production, so this drives the endpoints' transaction on the real Keys with the master
     * key unset; E2E (ProjectKeysTest, Organization ProjectsBase) covers the endpoints themselves.
     */
    public function testAProjectWhoseKeyCannotBeCreatedIsNotCreated(): void
    {
        \putenv(self::VARIABLE);

        try {
            $this->createProject('keyless');
            $this->fail('A project was created without its key');
        } catch (\RuntimeException $error) {
            $this->assertStringContainsString(self::VARIABLE, $error->getMessage());
        }

        $this->dbForPlatform->purgeCachedDocument('projects', 'keyless');
        $this->assertTrue($this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projects', 'keyless'))->isEmpty());
        $this->assertSame(0, $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->count('projectKeys')));
    }

    /**
     * The transaction shape of the project create endpoints: the project, then its first key.
     */
    private function createProject(string $id): Document
    {
        $collections = (include __DIR__ . '/../../../../app/config/collections.php')['console'];
        foreach (['projects', 'platforms', 'webhooks', 'keys'] as $collection) {
            $this->dbForPlatform->createCollection(Collection::create(id: $collection, attributes: $collections[$collection]['attributes'], indexes: $collections[$collection]['indexes']));
        }

        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->withTransaction(function () use ($id) {
            $project = $this->dbForPlatform->createDocument('projects', new Document([
                '$id' => $id,
                'name' => 'Project',
                'teamId' => 'team',
                'teamInternalId' => '1',
                'region' => 'default',
                'database' => 'database_db_main',
                'oAuthProviders' => [],
                'encryptionKeyVersion' => 1,
            ]));
            $this->projectKeys->create($project, 1);

            return $project;
        }));
    }
}

/**
 * A server that read its project keys before another server's insert landed.
 */
final class LateReadDatabase extends Database
{
    private bool $read = false;

    public function getDocument(string $collection, string $id, array $queries = [], bool $forUpdate = false): Document
    {
        if ($collection === 'projectKeys' && !$this->read) {
            $this->read = true;

            return new Document();
        }

        return parent::getDocument($collection, $id, $queries, $forUpdate);
    }
}
