<?php

declare(strict_types=1);

namespace Tests\Unit\Database\Migration;

use Appwrite\Database\Migration\Verbatim;
use PHPUnit\Framework\Attributes\Group;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Attribute;
use Utopia\Database\Collection;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Permission;
use Utopia\Database\Role;

#[Group('relocation')]
final class VerbatimTest extends TestCase
{
    private const string COLLECTION = 'orders';

    private const string DEFAULT = 'typed';

    private Fixture $fixture;

    private Database $source;

    private Verbatim $destination;

    protected function setUp(): void
    {
        $this->fixture = new Fixture();
        $this->fixture->shared(system: false);

        $project = $this->fixture->project('7');
        $this->source = $this->fixture->legacy($project, system: false);
        $this->destination = $this->fixture->destination($project);

        foreach ([$this->source, $this->destination] as $database) {
            $database->createCollection(Collection::create(
                id: self::COLLECTION,
                attributes: [Attribute::string('item', 64)],
                permissions: [Permission::create(Role::any()), Permission::read(Role::any())],
            ));
        }

        $this->fixture->create($this->source, self::COLLECTION, ['$id' => 'old', 'item' => 'old']);

        foreach ([$this->source, $this->destination] as $database) {
            $database->createAttribute(self::COLLECTION, Attribute::string('note', 64, default: self::DEFAULT));
        }

        $this->fixture->create($this->source, self::COLLECTION, ['$id' => 'new', 'item' => 'new']);
    }

    public function testAVerbatimCopyKeepsTheNullOfARowThatPredatesItsDefaultedColumn(): void
    {
        $this->assertNull($this->fixture->read($this->source, self::COLLECTION, 'old')->getAttribute('note'), 'The fixture must hold a row that predates its defaulted column');

        foreach ($this->fixture->find($this->source, self::COLLECTION) as $row) {
            $this->destination->verbatim(fn (): Document => $this->fixture->create(
                $this->destination,
                self::COLLECTION,
                $row->except([Document::SEQUENCE, Document::TENANT, Document::COLLECTION]),
            ));
        }

        $this->assertNull($this->fixture->read($this->destination, self::COLLECTION, 'old')->getAttribute('note'), 'A row the source holds as null must not gain the default on the copy');
        $this->assertSame(self::DEFAULT, $this->fixture->read($this->destination, self::COLLECTION, 'new')->getAttribute('note'));
    }

    public function testAnOrdinaryCreateStillTakesTheDefault(): void
    {
        $created = $this->fixture->create($this->destination, self::COLLECTION, ['$id' => 'later', 'item' => 'later']);

        $this->assertSame(self::DEFAULT, $created->getAttribute('note'));
    }

    public function testAFailingVerbatimCallbackRethrowsItsError(): void
    {
        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage('copy failed');

        $this->destination->verbatim(static fn (): never => throw new \RuntimeException('copy failed'));
    }

    public function testDefaultsReturnOnceTheVerbatimCallbackFails(): void
    {
        try {
            $this->destination->verbatim(static fn (): never => throw new \RuntimeException('copy failed'));
        } catch (\RuntimeException) {
            // Rethrowing is pinned by testAFailingVerbatimCallbackRethrowsItsError
        }

        $created = $this->fixture->create($this->destination, self::COLLECTION, ['$id' => 'after', 'item' => 'after']);

        $this->assertSame(self::DEFAULT, $created->getAttribute('note'), 'A create after a failed verbatim copy takes the default again');
    }

    public function testVerbatimReturnsWhatItsCallbackReturns(): void
    {
        $this->assertSame('copied', $this->destination->verbatim(static fn (): string => 'copied'));
    }
}
