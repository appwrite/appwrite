<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Bootstrap;
use Appwrite\Database\Factory;
use Appwrite\Database\Migration\Drop;
use Appwrite\Database\Migration\Relocation;
use Appwrite\Database\Migration\Unverified;
use PHPUnit\Framework\TestCase;
use Utopia\Config\Config;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Relationship;
use Utopia\Database\Role;

final class RelocationTest extends TestCase
{
    private const string SEVEN = 'Seven';

    private const string EIGHT = 'Eight';

    private const string EXPIRES = '2030-01-01 00:00:00.000';

    private const string STALE = '999';

    private const string LIVE = '_9';

    private const array ENVIRONMENT = [
        '_APP_DATABASE_SHARED_NAMESPACE' => Fixture::NAMESPACE,
        '_APP_OPENSSL_KEY_CURRENT' => '1',
        '_APP_OPENSSL_KEY_V1' => 'relocation-test-key',
    ];

    private const array PLATFORM = ['schedules', 'rules', 'repositories', 'insights', 'monitors'];

    private Fixture $fixture;

    private Relocation $relocation;

    private Document $seven;

    private Document $eight;

    private Document $neighbour;

    /**
     * @var array<string, string|false>
     */
    private array $environment = [];

    protected function setUp(): void
    {
        foreach (self::ENVIRONMENT as $variable => $value) {
            $this->environment[$variable] = \getenv($variable);
            \putenv($variable . '=' . $value);
        }

        $this->fixture = new Fixture();
        $this->fixture->shared();

        $platform = $this->fixture->platform();
        $platform->setValidation(false);

        $console = Config::getParam('collections', [])['console'];
        foreach (self::PLATFORM as $collection) {
            $platform->createCollection(Collection::create(id: $collection, attributes: $console[$collection]['attributes']));
        }

        $this->relocation = $this->relocation();

        $this->neighbour = $this->fixture->project('3', Factory::projectDsn(Fixture::MAIN));
        $this->occupy($this->neighbour);

        $this->seven = $this->fixture->project('7');
        $this->eight = $this->fixture->project('8');
        $this->seed($this->seven, self::SEVEN);
        $this->seed($this->eight, self::EIGHT);
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $variable => $value) {
            \putenv($value === false ? $variable : $variable . '=' . $value);
        }
    }

    public function testRelocatesEveryDedicatedProjectOntoItsOwnTenant(): void
    {
        $this->relocation->move($this->seven);
        $this->relocation->move($this->eight);

        $this->assertRelocated($this->seven, self::SEVEN);
        $this->assertRelocated($this->eight, self::EIGHT);

        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->seven->getAttribute('database'), 'The flip sets the new DSN on the project it was given');
        $this->assertNotSame($this->sequence($this->seven, 'databases', 'main'), $this->sequence($this->eight, 'databases', 'main'));
        $this->assertNotSame('1', $this->sequence($this->seven, 'users', 'john'), 'The neighbour holds the first destination sequence');

        $neighbour = $this->fixture->destination($this->neighbour);
        $this->assertSame(1, $this->total($neighbour, 'users'));
        $this->assertSame('Neighbour', $this->fixture->read($neighbour, 'users', 'john')->getAttribute('name'));
        $this->assertSame('3', (string) $this->fixture->read($neighbour, 'users', 'john')->getTenant());
    }

    public function testARepeatedRunChangesNothing(): void
    {
        $this->relocation->move($this->seven);
        $this->relocation->move($this->eight);
        $before = $this->snapshot();

        $this->relocation->move($this->reload($this->seven));
        $this->relocation->move($this->reload($this->eight));
        $this->relocation()->move($this->reload($this->seven));

        $this->assertSame($before, $this->snapshot());
        $this->assertRelocated($this->seven, self::SEVEN);
        $this->assertRelocated($this->eight, self::EIGHT);
    }

    public function testAFailureAfterTheCopyIsRecoveredByTheNextRun(): void
    {
        $pool = $this->fixture->pools->get(Fixture::VECTORS);
        $this->fixture->pools->remove(Fixture::VECTORS);

        $failure = null;

        try {
            $this->relocation->move($this->seven);
        } catch (\Throwable $error) {
            $failure = $error;
        } finally {
            $this->fixture->pools->add($pool);
        }

        $this->assertInstanceOf(\Throwable::class, $failure, 'The move must fail while its product host is unreachable');
        $this->assertStringContainsString(Fixture::VECTORS, $failure->getMessage());
        $this->assertSame(Fixture::MAIN, $this->reload($this->seven)->getAttribute('database'), 'A project whose move failed is not flipped');
        $this->assertTrue($this->fixture->source($this->seven)->collectionExists(Database::METADATA), 'A project whose move failed keeps its dedicated tables');
        $this->assertSame(1, $this->total($this->fixture->destination($this->seven), 'users'), 'The main host was copied before the failure');

        $this->relocation->move($this->seven);

        $this->assertRelocated($this->seven, self::SEVEN);
        $this->assertSame(2, $this->total($this->fixture->destination($this->seven), 'databases'), 'The next run purges the earlier copy rather than adding to it');
    }

    public function testAFlippedProjectWithALeftoverIsOnlyRepointedAndDropped(): void
    {
        $project = $this->fixture->project('9', Factory::projectDsn(Fixture::MAIN));
        $destination = $this->fixture->destination($project);
        $function = $this->fixture->create($destination, 'functions', ['$id' => 'fn', 'name' => 'Moved']);
        $this->fixture->create($destination, 'databases', [
            '$id' => 'vectors',
            'name' => 'Vectors',
            'type' => DATABASE_TYPE_VECTORSDB,
            'database' => Factory::projectDsn(Fixture::VECTORS),
        ]);
        $this->schedule($project, self::STALE);

        $leftover = $this->fixture->legacy($project);
        $this->fixture->create($leftover, 'users', ['$id' => 'stale', 'name' => 'Stale']);
        Drop::table($leftover, 'functions');

        $product = $this->fixture->legacy($project, Fixture::VECTORS, system: false);
        $product->createCollection(Collection::create(id: 'database_1_collection_1', attributes: [Attribute::string('label', 64)]));

        $before = $this->fixture->read($this->fixture->platform(), Fixture::PROJECTS, $project->getId());

        $this->relocation->move($project);

        $this->assertSame((string) $function->getSequence(), $this->schedule($project), 'A platform row naming the dedicated sequence is repointed');
        $this->assertFalse($this->fixture->source($project)->collectionExists(Database::METADATA));
        $this->assertFalse($this->fixture->source($project, Fixture::VECTORS)->collectionExists(Database::METADATA));
        $this->assertTrue($this->fixture->read($destination, 'users', 'stale')->isEmpty(), 'Nothing is copied from a leftover');
        $this->assertSame((string) $function->getSequence(), $this->sequence($project, 'functions', 'fn'));

        $after = $this->fixture->read($this->fixture->platform(), Fixture::PROJECTS, $project->getId());
        $this->assertSame($before->getAttribute('database'), $after->getAttribute('database'));
        $this->assertSame($before->getUpdatedAt(), $after->getUpdatedAt(), 'A flipped project is not flipped again');
    }

    public function testTheConsoleAndAProjectWithoutADsnAreSkipped(): void
    {
        $console = new Document(['$id' => 'console', '$sequence' => '7', 'database' => Fixture::MAIN]);
        $empty = new Document(['$id' => 'empty', '$sequence' => '8', 'database' => '']);

        $this->assertFalse(Relocation::dedicated($console));
        $this->assertFalse(Relocation::dedicated($empty));
        $this->assertFalse(Relocation::dedicated($this->neighbour));
        $this->assertTrue(Relocation::dedicated($this->seven));
        $this->assertTrue(Relocation::dedicated(new Document(['$id' => 'dsn', 'database' => 'mysql://' . Fixture::MAIN . '?database=appwrite'])));

        $this->relocation->move($console);
        $this->relocation->move($empty);

        $this->assertSame(Fixture::MAIN, $console->getAttribute('database'));
        $this->assertSame('', $empty->getAttribute('database'));
        $this->assertTrue($this->fixture->source($this->seven)->collectionExists(Database::METADATA));
        $this->assertTrue($this->fixture->source($this->eight)->collectionExists(Database::METADATA));
        $this->assertSame(0, $this->total($this->fixture->destination($this->seven), 'users'));
        $this->assertSame(0, $this->total($this->fixture->destination($this->eight), 'users'));
    }

    public function testACopyThatDoesNotVerifyLeavesTheProjectUnflipped(): void
    {
        $source = $this->fixture->source($this->seven);
        $bucket = $this->fixture->read($source, 'buckets', 'bucket');
        $source->createAttribute('bucket_' . $bucket->getSequence(), Attribute::string('previewInternalId', 64));

        try {
            $this->relocation->move($this->seven);
            $this->fail('A copy holding an internal id no classification covers must not verify');
        } catch (Unverified $error) {
            $this->assertSame($this->seven->getId(), $error->project);
            $this->assertStringContainsString('previewInternalId', \implode('; ', $error->issues));
        }

        $this->assertSame(Fixture::MAIN, $this->reload($this->seven)->getAttribute('database'), 'A project whose copy did not verify is not flipped');
        $this->assertSame(Fixture::MAIN, $this->seven->getAttribute('database'));
        $this->assertTrue($this->fixture->source($this->seven)->collectionExists(Database::METADATA), 'A project whose copy did not verify keeps its dedicated tables');
        $this->assertTrue($this->fixture->source($this->seven, Fixture::VECTORS)->collectionExists(Database::METADATA), 'A project whose copy did not verify keeps its dedicated product tables');
    }

    public function testAPlatformPointerLeftUnrepointedKeepsTheDedicatedTables(): void
    {
        $platform = $this->fixture->platform();
        $this->fixture->create($platform, 'schedules', [
            '$id' => 'unclassified',
            'projectId' => $this->seven->getId(),
            'resourceType' => 'unclassified',
            'resourceId' => 'fn',
            'resourceInternalId' => self::STALE,
        ]);

        try {
            $this->relocation->move($this->seven);
            $this->fail('A platform pointer the repoint cannot resolve must stop the drop');
        } catch (Unverified $error) {
            $this->assertStringContainsString("'unclassified'", \implode('; ', $error->issues));
        }

        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->reload($this->seven)->getAttribute('database'), 'The verified copy is flipped before the drop is attempted');
        $this->assertTrue($this->fixture->source($this->seven)->collectionExists(Database::METADATA), 'The dedicated tables stay as the marker of an unfinished drop');
        $this->assertTrue($this->fixture->source($this->seven, Fixture::VECTORS)->collectionExists(Database::METADATA), 'The dedicated product tables stay until the pointers are repointed');

        $platform->getAuthorization()->skip(static fn (): bool => $platform->deleteDocument('schedules', 'unclassified'));

        $this->relocation->move($this->reload($this->seven));

        $this->assertRelocated($this->seven, self::SEVEN);
    }

    public function testALiveSharedNamespaceNamedLikeALegacyOneIsNeverDropped(): void
    {
        \putenv('_APP_DATABASE_SHARED_NAMESPACE=' . self::LIVE);

        $users = Fixture::collections()['users'];
        $live = $this->fixture->handles->setup(Fixture::MAIN, self::LIVE);
        $live->create();
        $live->createCollection(Collection::create(id: 'users', attributes: $users['attributes'], indexes: $users['indexes']));

        $nine = $this->fixture->project('9', Factory::projectDsn(Fixture::MAIN));
        $four = $this->fixture->project('4', Factory::projectDsn(Fixture::MAIN));
        $mine = $this->fixture->handles->destination($nine, Fixture::MAIN, self::LIVE);
        $theirs = $this->fixture->handles->destination($four, Fixture::MAIN, self::LIVE);

        $this->fixture->create($mine, 'users', ['$id' => 'nine', 'name' => 'Nine']);
        $this->fixture->create($theirs, 'users', ['$id' => 'four', 'name' => 'Four']);
        $theirs->createCollection(Collection::create(id: 'database_1', attributes: [Attribute::string('name', 64)]));
        $this->fixture->create($theirs, 'database_1', ['$id' => 'table', 'name' => 'Four']);

        $this->relocation->move($nine);

        $this->assertTrue($live->collectionExists(Database::METADATA), 'The shared namespace keeps its _metadata');
        $this->assertTrue($live->collectionExists('users'), 'The shared namespace keeps its global tables');
        $this->assertSame('Nine', $this->fixture->read($mine, 'users', 'nine')->getAttribute('name'));
        $this->assertSame('Four', $this->fixture->read($theirs, 'users', 'four')->getAttribute('name'), 'Another tenant keeps its rows');
        $this->assertSame('Four', $this->fixture->read($theirs, 'database_1', 'table')->getAttribute('name'), 'Another tenant keeps its tables');
        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->reload($nine)->getAttribute('database'));
    }

    public function testADedicatedProjectWhoseNamespaceIsTheSharedOneIsNotRelocated(): void
    {
        \putenv('_APP_DATABASE_SHARED_NAMESPACE=' . self::LIVE);

        $nine = $this->fixture->project('9');
        $legacy = $this->fixture->legacy($nine);
        $this->fixture->create($legacy, 'users', ['$id' => 'nine', 'name' => 'Nine']);

        try {
            $this->relocation->move($nine);
            $this->fail('A project cannot be copied into the namespace it is read from');
        } catch (\RuntimeException $error) {
            $this->assertNotInstanceOf(Unverified::class, $error);
            $this->assertStringContainsString(self::LIVE, $error->getMessage());
        }

        $this->assertSame(Fixture::MAIN, $this->reload($nine)->getAttribute('database'));
        $this->assertTrue($legacy->collectionExists(Database::METADATA));
        $this->assertSame('Nine', $this->fixture->read($legacy, 'users', 'nine')->getAttribute('name'));
    }

    public function testAProductDatabaseOnDedicatedTablesOfASharedProjectIsRelocated(): void
    {
        $project = $this->fixture->project('5', Factory::projectDsn(Fixture::MAIN));
        $destination = $this->fixture->destination($project);

        $vectors = $this->fixture->create($destination, 'databases', ['$id' => 'vectors', 'name' => 'Vectors', 'type' => DATABASE_TYPE_VECTORSDB, 'database' => Fixture::VECTORS]);
        $embeddings = $this->table($destination, $vectors, $this->definitions($destination, $vectors), 'embeddings', create: false);

        $product = $this->fixture->legacy($project, Fixture::VECTORS, system: false);
        $product->createCollection(Collection::create(id: $embeddings['table'], attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($product, $embeddings['table'], ['$id' => 'vector', 'label' => 'Five']);

        $this->fixture->shared(Fixture::VECTORS, system: false);
        $products = $this->fixture->destination($project, Fixture::VECTORS);
        $current = $this->fixture->create($destination, 'databases', ['$id' => 'current', 'name' => 'Current', 'type' => DATABASE_TYPE_VECTORSDB, 'database' => Factory::projectDsn(Fixture::VECTORS)]);
        $kept = $this->table($destination, $current, $this->definitions($destination, $current), 'kept', create: false);
        $products->createCollection(Collection::create(id: $kept['table'], attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($products, $kept['table'], ['$id' => 'kept', 'label' => 'Current']);

        $this->relocation->move($project);

        $dsn = Factory::projectDsn(Fixture::VECTORS);
        $this->assertSame($dsn, $this->fixture->read($destination, 'databases', 'vectors')->getAttribute('database'), 'The product database points at the shared tables');
        $this->assertSame('Five', $this->fixture->read($products, $embeddings['table'], 'vector')->getAttribute('label'), 'The product table keeps its name and rows');
        $this->assertSame('5', (string) $this->collection($products, $embeddings['table'])?->getTenant());
        $this->assertFalse($this->fixture->source($project, Fixture::VECTORS)->collectionExists(Database::METADATA), 'The dedicated product tables are dropped');
        $this->assertSame('Current', $this->fixture->read($products, $kept['table'], 'kept')->getAttribute('label'), 'A product database already on the shared tables is left alone');
        $this->assertSame($dsn, $this->fixture->read($destination, 'databases', 'current')->getAttribute('database'));
        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->reload($project)->getAttribute('database'));

        $before = [
            $this->fixture->read($destination, 'databases', 'vectors')->getUpdatedAt(),
            (string) $this->fixture->read($products, $embeddings['table'], 'vector')->getSequence(),
            $this->fixture->read($products, $embeddings['table'], 'vector')->getUpdatedAt(),
        ];

        $this->relocation()->move($this->reload($project));

        $this->assertSame($before, [
            $this->fixture->read($destination, 'databases', 'vectors')->getUpdatedAt(),
            (string) $this->fixture->read($products, $embeddings['table'], 'vector')->getSequence(),
            $this->fixture->read($products, $embeddings['table'], 'vector')->getUpdatedAt(),
        ], 'A repeated run changes nothing');
    }

    public function testALiveProductDatabaseOfADedicatedProjectSurvivesItsRelocation(): void
    {
        $project = $this->fixture->project('5');
        $this->keep($project);

        $this->relocation->move($project);

        $this->assertProductsRelocated($project);
    }

    public function testALiveProductDatabaseOfADedicatedProjectSurvivesAResumedRelocation(): void
    {
        $project = $this->fixture->project('5');
        $kept = $this->keep($project);

        $source = $this->fixture->source($project);
        $bucket = $this->fixture->create($source, 'buckets', ['$id' => 'bucket', 'name' => 'Five']);
        $files = 'bucket_' . $bucket->getSequence();
        $source->createCollection(Collection::create(id: $files, attributes: [Attribute::string('previewInternalId', 64)]));

        try {
            $this->relocation->move($project);
            $this->fail('A copy holding an internal id no classification covers must not verify');
        } catch (Unverified $error) {
            $this->assertSame($project->getId(), $error->project);
        }

        $products = $this->fixture->destination($project, Fixture::VECTORS);

        $this->assertSame(Fixture::MAIN, $this->reload($project)->getAttribute('database'), 'A project whose copy did not verify is not flipped');
        $this->assertSame('Five', $this->fixture->read($products, $this->named($project, 'vectors', 'embeddings'), 'vector')->getAttribute('label'), 'The product copy ran before the failure');
        $this->assertSame('Current', $this->fixture->read($products, $this->named($project, 'current', 'kept'), 'kept')->getAttribute('label'), 'The live database was moved before the failure');
        $this->assertSame(['kept'], $this->ids($products, $kept), 'Until the flip the live database is still served from its old tables');

        $source->getAuthorization()->skip(static function () use ($source, $files): void {
            $source->deleteCollection($files);
            $source->deleteDocument('buckets', 'bucket');
        });

        $this->relocation()->move($this->reload($project));

        $this->assertProductsRelocated($project);
    }

    public function testALegacyProductTableNamedLikeALiveOneIsNeverWrittenIntoNorDropped(): void
    {
        $project = $this->fixture->project('5');
        $source = $this->fixture->legacy($project);
        $this->vectors($project, $source);
        $live = $this->current($project, $source);
        $products = $this->fixture->destination($project, Fixture::VECTORS);

        try {
            $this->relocation->move($project);
            $this->fail('A copy onto the table of a live database of the project must not run');
        } catch (Unverified $error) {
            $this->assertStringContainsString($live, \implode('; ', $error->issues));
        }

        $this->assertSame($live, $this->named($project, 'vectors', 'embeddings'), 'The legacy table copies onto the name the live database is served from');
        $this->assertSame(Fixture::MAIN, $this->reload($project)->getAttribute('database'), 'A project whose copy collides is not flipped');
        $this->assertSame(['kept'], $this->ids($products, $live), 'Nothing is written into the live table');

        $this->relocation()->move($this->reload($project));

        $this->assertNotSame($live, $this->named($project, 'vectors', 'embeddings'), 'A resumed move names the copy after fresh sequences');
        $this->assertProductsRelocated($project);
    }

    public function testATableAnotherTenantServesUnderTheNameOfACopyIsNeverWrittenIntoNorDropped(): void
    {
        $taken = 'database_2_collection_1';

        $project = $this->fixture->project('5');
        $this->vectors($project, $this->fixture->legacy($project));

        $this->fixture->shared(Fixture::VECTORS, system: false);
        $theirs = $this->fixture->destination($this->fixture->project('6'), Fixture::VECTORS);
        $theirs->createCollection(Collection::create(id: $taken, attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($theirs, $taken, ['$id' => 'theirs', 'label' => 'Six']);

        $products = $this->fixture->destination($project, Fixture::VECTORS);

        try {
            $this->relocation->move($project);
            $this->fail('A copy onto a table another tenant already serves must not run');
        } catch (Unverified $error) {
            $this->assertStringContainsString($taken, \implode('; ', $error->issues));
        }

        $this->assertSame($taken, $this->named($project, 'vectors', 'embeddings'), 'The legacy table copies onto the name of the other tenant\'s table');
        $this->assertSame(Fixture::MAIN, $this->reload($project)->getAttribute('database'), 'A project whose copy collides is not flipped');
        $this->assertNull($this->collection($products, $taken), 'The project never claims the other tenant\'s table');
        $this->assertSame(['theirs'], $this->ids($theirs, $taken));

        $this->relocation()->move($this->reload($project));

        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->reload($project)->getAttribute('database'));
        $this->assertSame('Five', $this->fixture->read($products, $this->named($project, 'vectors', 'embeddings'), 'vector')->getAttribute('label'));
        $this->assertSame(['theirs'], $this->ids($theirs, $taken), 'A resumed move leaves the other tenant\'s table alone');
    }

    public function testOnlyASharedNamespaceIsLive(): void
    {
        $shared = Factory::projectDsn(Fixture::VECTORS);
        $nine = new Document(['$id' => 'nine', '$sequence' => '9', 'database' => Fixture::MAIN]);
        $named = new Document(['$id' => 'named', '$sequence' => '9', 'database' => 'appwrite://' . Fixture::MAIN . '?database=appwrite&namespace=' . self::LIVE]);
        $product = new Document(['database' => 'appwrite://' . Fixture::VECTORS . '?database=appwrite&namespace=' . self::LIVE]);
        $legacy = new Document(['database' => 'mysql://' . Fixture::VECTORS . '?database=appwrite&namespace=' . self::LIVE]);

        $this->assertFalse(Relocation::live($nine));
        $this->assertFalse(Relocation::live($nine, [new Document(['database' => $shared]), $legacy, new Document()]), 'A dedicated DSN names no shared namespace');
        $this->assertTrue(Relocation::live($named), 'The project DSN names its shared namespace');
        $this->assertTrue(Relocation::live($nine, [$product]), 'A product DSN names its shared namespace');

        \putenv('_APP_DATABASE_SHARED_NAMESPACE=' . self::LIVE);

        $this->assertTrue(Relocation::live($nine), 'The configured shared namespace is live');
    }

    private function relocation(): Relocation
    {
        return new Relocation(
            $this->fixture->platform(),
            $this->fixture->handles,
            new Bootstrap(Config::getParam('collections', [])['projects']),
        );
    }

    /**
     * Rows of another tenant that take the first sequences of the shared system tables.
     */
    private function occupy(Document $project): void
    {
        $destination = $this->fixture->destination($project);

        $this->fixture->create($destination, 'users', ['$id' => 'john', 'name' => 'Neighbour']);
        $this->fixture->create($destination, 'databases', ['$id' => 'main', 'name' => 'Neighbour', 'type' => DATABASE_TYPE_TABLESDB]);
        $this->fixture->create($destination, 'buckets', ['$id' => 'bucket', 'name' => 'Neighbour']);
        $this->fixture->create($destination, 'functions', ['$id' => 'fn', 'name' => 'Neighbour']);
        $this->fixture->create($destination, 'transactions', ['$id' => 'txn', 'operations' => 0, 'expiresAt' => self::EXPIRES]);
    }

    private function seed(Document $project, string $name): void
    {
        $source = $this->fixture->legacy($project);

        $john = $this->fixture->create($source, 'users', ['$id' => 'john', 'name' => $name]);
        $this->fixture->create($source, 'sessions', [
            '$id' => 'session',
            'userId' => 'john',
            'userInternalId' => (string) $john->getSequence(),
            'provider' => 'email',
            'expire' => self::EXPIRES,
        ]);

        $function = $this->fixture->create($source, 'functions', ['$id' => 'fn', 'name' => $name]);
        $this->schedule($project, (string) $function->getSequence());

        $database = $this->fixture->create($source, 'databases', ['$id' => 'main', 'name' => $name, 'type' => DATABASE_TYPE_TABLESDB, 'database' => Fixture::MAIN]);
        $definitions = $this->definitions($source, $database);
        $posts = $this->table($source, $database, $definitions, 'posts', [Attribute::string('title', 128)], [Permission::create(Role::any())]);
        $tags = $this->table($source, $database, $definitions, 'tags', [Attribute::string('label', 128)], [Permission::read(Role::any())]);
        $source->createRelationship($posts['table'], Relationship::manyToMany($tags['table'], 'tags', true, 'posts'));

        $this->fixture->create($source, $posts['table'], [
            '$id' => 'post',
            '$permissions' => [Permission::read(Role::user('john'))],
            'title' => $name . ' post',
        ]);
        $this->fixture->create($source, $tags['table'], ['$id' => 'tag', 'label' => 'news']);
        $this->fixture->create($source, $this->junction($source, $posts['table'], $tags['table']), ['$id' => 'link', 'tags' => 'tag', 'posts' => 'post']);

        $this->fixture->create($source, 'attributes', [
            '$id' => $database->getSequence() . '_' . $posts['sequence'] . '_title',
            'databaseInternalId' => (string) $database->getSequence(),
            'databaseId' => 'main',
            'collectionInternalId' => $posts['sequence'],
            'collectionId' => 'posts',
            'key' => 'title',
            'status' => 'available',
        ]);

        $transaction = $this->fixture->create($source, 'transactions', ['$id' => 'txn', 'operations' => 1, 'expiresAt' => self::EXPIRES]);
        $this->fixture->create($source, 'transactionLogs', [
            '$id' => 'log',
            'transactionInternalId' => (string) $transaction->getSequence(),
            'databaseInternalId' => (string) $database->getSequence(),
            'collectionInternalId' => $posts['sequence'],
            'action' => 'create',
            'data' => ['title' => 'Staged'],
        ]);

        $bucket = $this->fixture->create($source, 'buckets', ['$id' => 'bucket', 'name' => $name]);
        $files = 'bucket_' . $bucket->getSequence();
        $source->createCollection(Collection::create(id: $files, attributes: [
            Attribute::string('bucketId', 64),
            Attribute::string('bucketInternalId', 64),
            Attribute::string('name', 128),
        ]));
        $file = $this->fixture->create($source, $files, [
            '$id' => 'file',
            'bucketId' => 'bucket',
            'bucketInternalId' => (string) $bucket->getSequence(),
            'name' => 'File',
        ]);
        $this->fixture->create($source, 'resourceTokens', [
            '$id' => 'token',
            'resourceId' => 'bucket:file',
            'resourceInternalId' => $bucket->getSequence() . ':' . $file->getSequence(),
            'resourceType' => TOKENS_RESOURCE_TYPE_FILES,
        ]);

        $this->fixture->create($source, 'audit', [
            '$id' => 'entry',
            'userId' => 'john',
            'event' => 'users.create',
            'resource' => 'user/john',
            'userAgent' => 'test',
            'ip' => '127.0.0.1',
            'time' => self::EXPIRES,
        ]);

        $vectors = $this->fixture->create($source, 'databases', ['$id' => 'vectors', 'name' => $name, 'type' => DATABASE_TYPE_VECTORSDB, 'database' => Fixture::VECTORS]);
        $embeddings = $this->table($source, $vectors, $this->definitions($source, $vectors), 'embeddings', create: false);

        $product = $this->fixture->legacy($project, Fixture::VECTORS, system: false);
        $product->createCollection(Collection::create(id: $embeddings['table'], attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($product, $embeddings['table'], ['$id' => 'vector', 'label' => $name]);
    }

    /**
     * A dedicated project with a vectorsdb database on legacy tables and a live one already on
     * the shared tables of the same host.
     *
     * @return string the table the live database is served from before the move
     */
    private function keep(Document $project): string
    {
        $source = $this->fixture->legacy($project);
        $kept = $this->current($project, $source);
        $this->vectors($project, $source);

        return $kept;
    }

    /**
     * A vectorsdb database the dedicated project already serves from the shared tables.
     *
     * @return string the table it is served from
     */
    private function current(Document $project, Database $source): string
    {
        $current = $this->fixture->create($source, 'databases', ['$id' => 'current', 'name' => 'Current', 'type' => DATABASE_TYPE_VECTORSDB, 'database' => Factory::projectDsn(Fixture::VECTORS)]);
        $kept = $this->table($source, $current, $this->definitions($source, $current), 'kept', create: false);

        $this->fixture->shared(Fixture::VECTORS, system: false);
        $products = $this->fixture->destination($project, Fixture::VECTORS);
        $products->createCollection(Collection::create(id: $kept['table'], attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($products, $kept['table'], ['$id' => 'kept', 'label' => 'Current']);

        return $kept['table'];
    }

    private function vectors(Document $project, Database $source): void
    {
        $vectors = $this->fixture->create($source, 'databases', ['$id' => 'vectors', 'name' => 'Vectors', 'type' => DATABASE_TYPE_VECTORSDB, 'database' => Fixture::VECTORS]);
        $embeddings = $this->table($source, $vectors, $this->definitions($source, $vectors), 'embeddings', create: false);

        $product = $this->fixture->legacy($project, Fixture::VECTORS, system: false);
        $product->createCollection(Collection::create(id: $embeddings['table'], attributes: [Attribute::string('label', 64)]));
        $this->fixture->create($product, $embeddings['table'], ['$id' => 'vector', 'label' => 'Five']);
    }

    /**
     * The table a database's collection is served from, as its destination rows name it.
     */
    private function named(Document $project, string $database, string $collection): string
    {
        $sequence = $this->sequence($project, 'databases', $database);

        return 'database_' . $sequence . '_collection_' . $this->fixture->read($this->fixture->destination($project), 'database_' . $sequence, $collection)->getSequence();
    }

    private function assertProductsRelocated(Document $project): void
    {
        $products = $this->fixture->destination($project, Fixture::VECTORS);
        $kept = $this->named($project, 'current', 'kept');
        $embeddings = $this->named($project, 'vectors', 'embeddings');
        $expected = [$kept, $embeddings];
        \sort($expected);

        $this->assertSame(Factory::projectDsn(Fixture::MAIN), $this->reload($project)->getAttribute('database'));
        $this->assertSame(['kept'], $this->ids($products, $kept), 'The live database is served from the tables its shared databases row names');
        $this->assertSame('Current', $this->fixture->read($products, $kept, 'kept')->getAttribute('label'));
        $this->assertSame('Five', $this->fixture->read($products, $embeddings, 'vector')->getAttribute('label'), 'The legacy product table is relocated');
        $this->assertSame($expected, $this->owned($products, (string) $project->getSequence()), 'The tenant owns the moved live table and the relocated one, and neither the table the live database was served from before nor an earlier copy');
        $this->assertFalse($this->fixture->source($project, Fixture::VECTORS)->collectionExists(Database::METADATA), 'The dedicated product tables are dropped');
    }

    /**
     * @return list<string>
     */
    private function ids(Database $database, string $collection): array
    {
        return \array_map(static fn (Document $row): string => $row->getId(), $this->fixture->find($database, $collection));
    }

    /**
     * @return list<string>
     */
    private function owned(Database $database, string $tenant): array
    {
        $tables = $database->getAuthorization()->skip(static function () use ($database, $tenant): array {
            $tables = [];

            foreach ($database->cursor(Database::METADATA) as $row) {
                if ($row->getTenant() !== null && (string) $row->getTenant() === $tenant) {
                    $tables[] = $row->getId();
                }
            }

            return $tables;
        });

        \sort($tables);

        return $tables;
    }

    private function definitions(Database $source, Document $database): string
    {
        $definitions = 'database_' . $database->getSequence();

        $source->createCollection(Collection::create(id: $definitions, attributes: [
            Attribute::string('name', 128),
            Attribute::string('databaseInternalId', 64),
            Attribute::string('databaseId', 64),
        ]));

        return $definitions;
    }

    /**
     * @param list<Attribute> $attributes
     * @param list<string> $permissions
     * @return array{table: string, sequence: string}
     */
    private function table(Database $source, Document $database, string $definitions, string $id, array $attributes = [], array $permissions = [], bool $create = true): array
    {
        $row = $this->fixture->create($source, $definitions, [
            '$id' => $id,
            'name' => \ucfirst($id),
            'databaseInternalId' => (string) $database->getSequence(),
            'databaseId' => $database->getId(),
        ]);

        $table = $definitions . '_collection_' . $row->getSequence();

        if ($create) {
            $source->createCollection(Collection::create(id: $table, attributes: $attributes, permissions: $permissions, documentSecurity: true));
        }

        return ['table' => $table, 'sequence' => (string) $row->getSequence()];
    }

    private function junction(Database $database, string $parent, string $child): string
    {
        return '_' . $this->collection($database, $parent)?->getSequence() . '_' . $this->collection($database, $child)?->getSequence();
    }

    private function schedule(Document $project, ?string $sequence = null): string
    {
        $platform = $this->fixture->platform();
        $id = 'schedule-' . $project->getSequence();

        if ($sequence !== null) {
            $this->fixture->create($platform, 'schedules', [
                '$id' => $id,
                'projectId' => $project->getId(),
                'resourceType' => SCHEDULE_RESOURCE_TYPE_FUNCTION,
                'resourceId' => 'fn',
                'resourceInternalId' => $sequence,
            ]);
        }

        return (string) $this->fixture->read($platform, 'schedules', $id)->getAttribute('resourceInternalId');
    }

    private function assertRelocated(Document $project, string $name): void
    {
        $tenant = (string) $project->getSequence();
        $main = Factory::projectDsn(Fixture::MAIN);

        $this->assertSame($main, $this->reload($project)->getAttribute('database'));
        $this->assertSame('appwrite://' . Fixture::MAIN . '?database=appwrite&namespace=' . Fixture::NAMESPACE, $main);

        $destination = $this->fixture->destination($project);
        $products = $this->fixture->destination($project, Fixture::VECTORS);

        $john = $this->fixture->read($destination, 'users', 'john');
        $this->assertSame($name, $john->getAttribute('name'));
        $this->assertSame($tenant, (string) $john->getTenant());
        $this->assertSame(1, $this->total($destination, 'users'));
        $this->assertSame((string) $john->getSequence(), (string) $this->fixture->read($destination, 'sessions', 'session')->getAttribute('userInternalId'));
        $this->assertSame($this->sequence($project, 'functions', 'fn'), $this->schedule($project));

        $database = $this->sequence($project, 'databases', 'main');
        $vectors = $this->sequence($project, 'databases', 'vectors');
        $this->assertSame($main, $this->fixture->read($destination, 'databases', 'main')->getAttribute('database'));
        $this->assertSame('appwrite://' . Fixture::VECTORS . '?database=appwrite&namespace=' . Fixture::NAMESPACE, $this->fixture->read($destination, 'databases', 'vectors')->getAttribute('database'));

        $definitions = 'database_' . $database;
        $this->assertSame($database, (string) $this->fixture->read($destination, $definitions, 'posts')->getAttribute('databaseInternalId'));
        $posts = $definitions . '_collection_' . $this->fixture->read($destination, $definitions, 'posts')->getSequence();
        $tags = $definitions . '_collection_' . $this->fixture->read($destination, $definitions, 'tags')->getSequence();
        $junction = $this->junction($destination, $posts, $tags);

        $this->assertSame([$name . ' post'], $this->titles($destination, $posts, Role::user('john')->toString()));
        $this->assertSame([], $this->titles($destination, $posts, Role::any()->toString()), 'A row only its owner may read stays unreadable to anyone else');
        $this->assertSame(['link'], \array_map(static fn (Document $row): string => $row->getId(), $this->fixture->find($destination, $junction)));
        $this->assertSame('tag', $this->fixture->find($destination, $junction)[0]->getAttribute('tags'));

        $postsSequence = (string) $this->fixture->read($destination, $definitions, 'posts')->getSequence();
        $attribute = $this->fixture->read($destination, 'attributes', $database . '_' . $postsSequence . '_title');
        $this->assertFalse($attribute->isEmpty());
        $this->assertSame($database, (string) $attribute->getAttribute('databaseInternalId'));

        $log = $this->fixture->read($destination, 'transactionLogs', 'log');
        $this->assertSame($this->sequence($project, 'transactions', 'txn'), (string) $log->getAttribute('transactionInternalId'));
        $this->assertSame($database, (string) $log->getAttribute('databaseInternalId'));

        $bucket = $this->sequence($project, 'buckets', 'bucket');
        $file = $this->fixture->read($destination, 'bucket_' . $bucket, 'file');
        $this->assertSame($bucket, (string) $file->getAttribute('bucketInternalId'));
        $this->assertSame($bucket . ':' . $file->getSequence(), (string) $this->fixture->read($destination, 'resourceTokens', 'token')->getAttribute('resourceInternalId'));

        $this->assertSame('users.create', $this->fixture->read($destination, 'audit', 'entry')->getAttribute('event'));

        $embeddings = 'database_' . $vectors . '_collection_' . $this->fixture->read($destination, 'database_' . $vectors, 'embeddings')->getSequence();
        $this->assertSame($name, $this->fixture->read($products, $embeddings, 'vector')->getAttribute('label'));

        foreach ([$definitions, $posts, $tags, $junction, 'bucket_' . $bucket, 'database_' . $vectors] as $table) {
            $this->assertSame($tenant, (string) $this->collection($destination, $table)?->getTenant(), "{$table} must belong to its tenant alone");
        }
        $this->assertSame($tenant, (string) $this->collection($products, $embeddings)?->getTenant(), "{$embeddings} must belong to its tenant alone");

        $this->assertFalse($this->fixture->source($project)->collectionExists(Database::METADATA), 'The dedicated tables are dropped');
        $this->assertFalse($this->fixture->source($project, Fixture::VECTORS)->collectionExists(Database::METADATA), 'The dedicated product tables are dropped');
    }

    /**
     * @return list<string>
     */
    private function titles(Database $database, string $collection, string $role): array
    {
        return \array_map(
            static fn (Document $row): string => (string) $row->getAttribute('title'),
            $database->getAuthorization()->withRoles([$role], static fn (): array => $database->find($collection)),
        );
    }

    /**
     * @return array<string, mixed>
     */
    private function snapshot(): array
    {
        $snapshot = [];

        foreach ([$this->seven, $this->eight, $this->neighbour] as $project) {
            $platform = $this->reload($project);
            $snapshot[$project->getId()] = [$platform->getAttribute('database'), $platform->getUpdatedAt()];

            $destination = $this->fixture->destination($project);
            foreach (['users', 'databases', 'buckets', 'sessions', 'transactionLogs'] as $collection) {
                foreach ($this->fixture->find($destination, $collection) as $row) {
                    $snapshot[$project->getId() . '/' . $collection . '/' . $row->getId()] = [(string) $row->getSequence(), $row->getUpdatedAt()];
                }
            }
        }

        return $snapshot;
    }

    private function reload(Document $project): Document
    {
        return $this->fixture->read($this->fixture->platform(), Fixture::PROJECTS, $project->getId());
    }

    private function sequence(Document $project, string $collection, string $documentId): string
    {
        $row = $this->fixture->read($this->fixture->destination($project), $collection, $documentId);

        $this->assertFalse($row->isEmpty(), "The destination tenant holds {$collection}/{$documentId}");

        return (string) $row->getSequence();
    }

    private function total(Database $database, string $collection): int
    {
        return $database->getAuthorization()->skip(static fn (): int => $database->count($collection));
    }

    private function collection(Database $database, string $collection): ?Collection
    {
        return $database->getAuthorization()->skip(static fn (): ?Collection => $database->findCollection($collection));
    }
}
