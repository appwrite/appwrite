<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Tasks;

use Appwrite\Database\Provisioner;
use Appwrite\Platform\Tasks\Encryption;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory as MemoryCache;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Database\Adapter\Memory;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;

/**
 * `bin/encryption --to=project-keys`: values without a project `key` move onto their project's key.
 */
final class EncryptionProjectKeysTest extends TestCase
{
    private const array VARIABLES = ['_APP_OPENSSL_KEY_CURRENT', '_APP_OPENSSL_KEY_V2', '_APP_OPENSSL_KEY_V3', '_APP_REGION'];

    private const string GLOBAL_KEY = 'global-key';

    /** @var array<string, string|false> */
    private array $environment = [];

    private Database $dbForPlatform;

    private Database $dbForProject;

    private Document $project;

    /** @var list<int> */
    private array $pauses = [];

    protected function setUp(): void
    {
        foreach (self::VARIABLES as $name) {
            $this->environment[$name] = \getenv($name);
        }
        \putenv('_APP_OPENSSL_KEY_CURRENT=2');
        \putenv('_APP_OPENSSL_KEY_V2=' . self::GLOBAL_KEY);
        \putenv('_APP_OPENSSL_KEY_V3=' . \base64_encode(\random_bytes(32)));
        \putenv('_APP_REGION=default');

        $this->dbForPlatform = $this->database('appwrite');
        $this->collection($this->dbForPlatform, 'projects', [
            Attribute::string(key: 'region', size: 128),
            Attribute::integer(key: 'encryptionKeyVersion', default: 0, signed: false),
            Attribute::string(key: 'smtp', size: 16384, filters: ['encrypt']),
        ]);
        $this->collection($this->dbForPlatform, 'webhooks', [
            Attribute::string(key: 'projectInternalId', size: 128),
            Attribute::string(key: 'httpPass', size: 16384, filters: ['encrypt']),
        ]);
        $schema = Config::getParam('collections', [])['console']['projectKeys'];
        $this->dbForPlatform->createCollection(Collection::create(id: 'projectKeys', attributes: $schema['attributes'], indexes: $schema['indexes']));

        $this->project = $this->raw($this->dbForPlatform, 'projects', ['$id' => 'project', 'region' => 'default', 'encryptionKeyVersion' => 0, 'smtp' => null]);

        // A project with tables of its own is in namespace `_<project internal id>`, which is how its values find their project
        $this->dbForProject = $this->database('_' . $this->project->getSequence());
        $this->collection($this->dbForProject, 'databases', [Attribute::string(key: 'type', size: 128)]);
        $this->collection($this->dbForProject, 'variables', [Attribute::string(key: 'value', size: 8192, filters: ['encrypt'])]);
        $this->collection($this->dbForProject, 'tokens', [
            Attribute::string(key: 'secret', size: 512, filters: ['encrypt']),
            Attribute::datetime(key: 'expire'),
        ]);
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testDryRunCountsValuesWithoutAProjectKeyAndWritesNothing(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => 'one']);
        $this->raw($this->dbForProject, 'variables', ['$id' => 'second', 'value' => 'two']);
        $this->unencoded($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $this->keyed()]);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => 'pass']);
        $before = $this->stored();

        $found = $this->move(commit: false);

        $this->assertSame(3, $found);
        $this->assertSame($before, $this->stored());
        $this->assertTrue($this->keyRow()->isEmpty());
        $this->assertSame(0, $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('encryptionKeyVersion'));
    }

    public function testLegacyValuesMoveOntoAKeyCreatedForTheProject(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => 'one']);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => 'pass']);

        $moved = $this->move(commit: true);

        $this->assertSame(2, $moved);
        $this->assertFalse($this->keyRow()->isEmpty());
        $this->assertSame(1, $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('encryptionKeyVersion'));
        $this->assertSame($this->project->getSequence() . ':1', $this->envelope($this->dbForProject, 'variables', 'first', 'value')['key'] ?? null);
        $this->assertSame($this->project->getSequence() . ':1', $this->envelope($this->dbForPlatform, 'webhooks', 'hook', 'httpPass')['key'] ?? null);
        $this->assertSame('one', $this->dbForProject->getDocument('variables', 'first')->getAttribute('value'));
        $this->assertSame('pass', $this->dbForPlatform->getDocument('webhooks', 'hook')->getAttribute('httpPass'));
    }

    public function testValuesThatAlreadyNameAKeyAreNotRewritten(): void
    {
        $keyed = $this->keyed();
        $this->unencoded($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $keyed]);

        $moved = $this->move(commit: true);

        $this->assertSame(0, $moved);
        $this->assertSame($keyed, $this->dbForProject->skipFilters(fn () => $this->dbForProject->getDocument('variables', 'keyed'))->getAttribute('value'));
    }

    public function testRotatingTheGlobalKeyLeavesValuesUnderAProjectKeyAlone(): void
    {
        $keyed = $this->keyed();
        $this->unencoded($this->dbForProject, 'variables', ['$id' => 'keyed', 'value' => $keyed]);

        $found = new Encryption()->action('false', '', 100, 'documents', Encryption::TO_CURRENT_VERSION, 0, $this->dbForPlatform, fn () => $this->dbForProject, $this->createStub(Provisioner::class));

        // A value under a project key records the master key version, which is not a global key version to rotate
        $this->assertSame(0, $found);
        $this->assertSame($keyed, $this->dbForProject->skipFilters(fn () => $this->dbForProject->getDocument('variables', 'keyed'))->getAttribute('value'));
    }

    public function testASecondRunHasNothingLeftToMove(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => 'one']);
        $this->raw($this->dbForPlatform, 'webhooks', ['$id' => 'hook', 'projectInternalId' => $this->project->getSequence(), 'httpPass' => 'pass']);
        $this->move(commit: true);
        $after = $this->stored();

        $this->assertSame(0, $this->move(commit: true));
        $this->assertSame(0, $this->move(commit: false));
        $this->assertSame($after, $this->stored());
    }

    public function testMovingAValueKeepsTheRowsUpdatedAt(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => 'one', '$updatedAt' => '2020-01-01T00:00:00.000+00:00']);

        $this->move(commit: true);

        $this->assertSame('2020-01-01T00:00:00.000+00:00', $this->dbForProject->getDocument('variables', 'first')->getUpdatedAt());
    }

    public function testPausesOnceAfterEachBatchThatWrote(): void
    {
        foreach (['a', 'b', 'c', 'd', 'e'] as $id) {
            $this->raw($this->dbForProject, 'variables', ['$id' => $id, 'value' => $id]);
        }

        $this->move(commit: true, batch: 2, pause: 250);

        // Five rows in batches of two are three batches, each of which wrote
        $this->assertSame([250, 250, 250], $this->pauses);

        $this->pauses = [];
        $this->move(commit: true, batch: 2, pause: 250);

        $this->assertSame([], $this->pauses);
    }

    public function testTokensThatExpireOnTheirOwnAreLeftOnTheGlobalKey(): void
    {
        $expiring = 'short';
        $this->raw($this->dbForProject, 'tokens', ['$id' => 'expiring', 'secret' => 'short', 'expire' => '2099-01-01T00:00:00.000+00:00']);
        $this->raw($this->dbForProject, 'tokens', ['$id' => 'lasting', 'secret' => 'long', 'expire' => null]);
        $expiring = $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret');

        $moved = $this->move(commit: true);

        $this->assertSame(1, $moved);
        $this->assertArrayNotHasKey('key', $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret'));
        $this->assertSame($expiring, $this->envelope($this->dbForProject, 'tokens', 'expiring', 'secret'));
        $this->assertArrayHasKey('key', $this->envelope($this->dbForProject, 'tokens', 'lasting', 'secret'));
    }

    public function testAKeyLeftByAnInterruptedRunIsUsedRatherThanReplaced(): void
    {
        $this->raw($this->dbForProject, 'variables', ['$id' => 'first', 'value' => 'one']);
        // A run that stopped after creating the key row and before recording the project's key version
        $this->move(commit: true);
        $wrapped = $this->keyRow()->getAttribute('wrappedKey');
        $this->dbForPlatform->updateDocument('projects', 'project', new Document(['encryptionKeyVersion' => 0]));
        $this->raw($this->dbForProject, 'variables', ['$id' => 'second', 'value' => 'two']);

        $moved = $this->move(commit: true);

        $this->assertSame(1, $moved);
        $this->assertSame($wrapped, $this->keyRow()->getAttribute('wrappedKey'));
        $this->assertSame(1, $this->dbForPlatform->getDocument('projects', 'project')->getAttribute('encryptionKeyVersion'));
        $this->assertSame('two', $this->dbForProject->getDocument('variables', 'second')->getAttribute('value'));
    }

    private function move(bool $commit, int $batch = 100, int $pause = 0): int
    {
        return new Encryption()->action(
            $commit ? 'true' : 'false',
            '',
            $batch,
            'documents',
            Encryption::TO_PROJECT_KEYS,
            $pause,
            $this->dbForPlatform,
            fn () => $this->dbForProject,
            $this->createStub(Provisioner::class),
            sleep: function (int $milliseconds): void {
                $this->pauses[] = $milliseconds;
            },
        );
    }

    private function database(string $namespace): Database
    {
        $database = new Database(new Memory(), new Cache(new MemoryCache()))
            ->setDatabase('appwrite')
            ->setNamespace($namespace)
            // Tasks run with authorization disabled, as app/cli.php sets it up
            ->setAuthorization(new Authorization()->disable());
        $database->create();

        return $database;
    }

    /**
     * @param list<Attribute> $attributes
     */
    private function collection(Database $database, string $id, array $attributes): void
    {
        $database->createCollection(Collection::create(id: $id, attributes: $attributes, permissions: [], documentSecurity: false));
    }

    /**
     * Create a row through the encrypt filter, which stores values as rows written before project keys hold them:
     * under the global key, without `key`.
     *
     * @param array<string, mixed> $attributes
     */
    private function raw(Database $database, string $collection, array $attributes): Document
    {
        return $database->withPreserveDates(true, fn () => $database->createDocument($collection, new Document($attributes)));
    }

    /**
     * Store a row's values exactly as given, past the encrypt filter, for a value that already names a project key.
     *
     * @param array<string, mixed> $attributes
     */
    private function unencoded(Database $database, string $collection, array $attributes): void
    {
        $now = '2020-01-01T00:00:00.000+00:00';
        $database->getAdapter()->createDocument($database->getCollection($collection), new Document([
            '$createdAt' => $now,
            '$updatedAt' => $now,
            '$permissions' => [],
            ...$attributes,
        ]));
    }

    /**
     * A value that already names a project key. Its bytes are never decrypted by the move.
     */
    private function keyed(): string
    {
        return (string) \json_encode([
            'data' => \base64_encode(\random_bytes(16)),
            'method' => 'aes-256-gcm',
            'iv' => \bin2hex(\random_bytes(12)),
            'tag' => \bin2hex(\random_bytes(16)),
            'version' => '3',
            'key' => $this->project->getSequence() . ':1',
        ], JSON_UNESCAPED_SLASHES);
    }

    /**
     * @return array<string, mixed>
     */
    private function envelope(Database $database, string $collection, string $id, string $attribute): array
    {
        $raw = $database->getAuthorization()->skip(fn () => $database->skipFilters(fn () => $database->getDocument($collection, $id)));

        return (array) \json_decode((string) $raw->getAttribute($attribute), true);
    }

    private function keyRow(): Document
    {
        return $this->dbForPlatform->getAuthorization()->skip(fn () => $this->dbForPlatform->getDocument('projectKeys', $this->project->getSequence() . '-1'));
    }

    /**
     * Every stored row of the fixture, raw, to tell whether a run wrote anything.
     *
     * @return array<string, mixed>
     */
    private function stored(): array
    {
        $rows = [];
        foreach ([[$this->dbForPlatform, 'projects'], [$this->dbForPlatform, 'webhooks'], [$this->dbForProject, 'variables'], [$this->dbForProject, 'tokens']] as [$database, $collection]) {
            $rows[$collection] = \array_map(
                fn (Document $row) => $row->getArrayCopy(),
                $database->getAuthorization()->skip(fn () => $database->skipFilters(fn () => $database->find($collection))),
            );
        }

        return $rows;
    }
}
