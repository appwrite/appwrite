<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption\Project;

use Appwrite\Encryption\Project\Keys;
use Appwrite\Encryption\Wrapper\Env;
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

    /** Master key versions a later one replaces in the re-wrap tests; 4 is the one new wraps use there */
    private const array OTHER_VERSIONS = ['_APP_OPENSSL_KEY_V4', '_APP_OPENSSL_KEY_V5'];

    private const string WRAP_CURRENT = '_APP_OPENSSL_KEY_WRAP_CURRENT';

    private string|false $wrapCurrent = false;

    private string|false $environment = false;

    /** @var array<string, string|false> */
    private array $otherEnvironment = [];

    private RecordingMemory $storage;

    private Database $dbForPlatform;

    private Keys $projectKeys;

    protected function setUp(): void
    {
        $this->environment = \getenv(self::VARIABLE);
        \putenv(self::VARIABLE . '=' . \base64_encode(\random_bytes(32)));
        foreach (self::OTHER_VERSIONS as $name) {
            $this->otherEnvironment[$name] = \getenv($name);
            \putenv($name . '=' . \base64_encode(\random_bytes(32)));
        }
        $this->wrapCurrent = \getenv(self::WRAP_CURRENT);
        \putenv(self::WRAP_CURRENT);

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
        foreach ($this->otherEnvironment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
        \putenv($this->wrapCurrent === false ? self::WRAP_CURRENT : self::WRAP_CURRENT . '=' . $this->wrapCurrent);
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

    public function testRewrapAllMovesKeysOffAnOlderMasterKeyVersion(): void
    {
        $old = new Keys($this->dbForPlatform, new Env('3'));
        $current = new Keys($this->dbForPlatform, new Env('4'));
        $old->create($this->project('7'), 1);
        $old->create($this->project('8'), 1);
        $current->create($this->project('7'), 2);
        $keys = [$old->get($this->project('7'), 1), $old->get($this->project('8'), 1), $current->get($this->project('7'), 2)];
        $before = $this->rows();

        $this->assertSame([], $current->rewrapAll());
        \putenv(self::VARIABLE);

        $after = $this->rows();
        // Read through the cache that held the rows before the re-wrap, with the old master key removed
        $this->assertSame($keys, [$current->get($this->project('7'), 1), $current->get($this->project('8'), 1), $current->get($this->project('7'), 2)]);
        $this->assertSame(['7-1' => '4', '7-2' => '4', '8-1' => '4'], \array_map(fn (array $row) => $row['wrapperVersion'], $after));
        $this->assertSame($before['7-2'], $after['7-2']);
        foreach (['7-1', '8-1'] as $id) {
            $this->assertNotSame($before[$id]['wrappedKey'], $after[$id]['wrappedKey']);
            $this->assertSame(
                \array_diff_key($before[$id], ['wrappedKey' => true, 'wrapperVersion' => true]),
                \array_diff_key($after[$id], ['wrappedKey' => true, 'wrapperVersion' => true]),
            );
        }
    }

    public function testRewrapAllMovesKeysToTheVersionTheSettingNames(): void
    {
        $this->projectKeys->create($this->project('7'), 1);
        $key = $this->projectKeys->get($this->project('7'), 1);
        // A V3 to V4 rotation: only the setting changes, every caller still builds new Env()
        \putenv(self::WRAP_CURRENT . '=4');
        $current = new Keys($this->dbForPlatform, new Env());

        $this->assertSame([], $current->rewrapAll());

        \putenv(self::VARIABLE);
        $this->assertSame('4', $this->rows()['7-1']['wrapperVersion']);
        $this->assertSame($key, $current->get($this->project('7'), 1));
        $this->assertSame([], $current->pendingRewraps());
    }

    public function testASecondRewrapAllChangesNoRow(): void
    {
        $this->projectKeys->create($this->project('7'), 1);
        $current = new Keys($this->dbForPlatform, new Env('4'));
        $current->rewrapAll();
        $first = $this->rows();

        $current->rewrapAll();

        // Each wrap draws a new IV, so a key wrapped again would show a different wrappedKey
        $this->assertSame($first, $this->rows());
    }

    public function testPendingRewrapsCountsRowsPerOlderMasterKeyVersion(): void
    {
        $this->projectKeys->create($this->project('7'), 1);
        $this->projectKeys->create($this->project('8'), 1);
        new Keys($this->dbForPlatform, new Env('5'))->create($this->project('9'), 1);
        new Keys($this->dbForPlatform, new Env('4'))->create($this->project('9'), 2);

        $this->assertSame(['3' => 2, '5' => 1], new Keys($this->dbForPlatform, new Env('4'))->pendingRewraps());
    }

    public function testARowWhoseMasterKeyIsGoneIsLeftAsItIsAndReported(): void
    {
        $this->projectKeys->create($this->project('7'), 1);
        new Keys($this->dbForPlatform, new Env('5'))->create($this->project('8'), 1);
        $key = $this->projectKeys->get($this->project('7'), 1);
        $master = (string) \getenv(self::VARIABLE);
        $before = $this->rows();
        \putenv(self::VARIABLE);
        $current = new Keys($this->dbForPlatform, new Env('4'));

        $skipped = $current->rewrapAll();

        $after = $this->rows();
        $this->assertSame(['7-1'], \array_keys($skipped));
        $this->assertSame($before['7-1'], $after['7-1']);
        // The rows after it are still moved
        $this->assertSame('4', $after['8-1']['wrapperVersion']);
        $this->assertSame(['3' => 1], $current->pendingRewraps());
        \putenv(self::VARIABLE . '=' . $master);
        $this->assertSame($key, $this->projectKeys->get($this->project('7'), 1));
    }

    /**
     * @return array<string, array<string, mixed>> Each stored row by id, read from storage
     */
    private function rows(): array
    {
        $rows = [];
        foreach ($this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->find('projectKeys')) as $row) {
            $rows[$row->getId()] = $row->getArrayCopy();
        }
        \ksort($rows);

        return $rows;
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
