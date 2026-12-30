<?php

declare(strict_types=1);

namespace Tests\Unit\Databases;

use Appwrite\Databases\StagedData;
use Appwrite\Encryption\Envelope;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class StagedDataTest extends TestCase
{
    /** @var array<string, string|false> */
    private array $env = [];

    protected function setUp(): void
    {
        foreach (['_APP_OPENSSL_KEY_CURRENT' => '1', '_APP_OPENSSL_KEY_V1' => 'server-key'] as $name => $value) {
            $this->env[$name] = \getenv($name);
            \putenv($name . '=' . $value);
        }
    }

    protected function tearDown(): void
    {
        foreach ($this->env as $name => $value) {
            \putenv($value === false ? $name : $name . '=' . $value);
        }
    }

    public function testSealedDataIsOpened(): void
    {
        foreach ([['title' => 'Dune', 'tags' => ['a', 'b']], []] as $data) {
            $this->assertSame($data, $this->open($this->sealed(['transaction' => '7', 'data' => $data])));
        }
    }

    public function testSealedDocumentsAreOpenedAsDocuments(): void
    {
        $one = $this->open($this->sealed(['transaction' => '7', 'data' => ['$id' => 'one', 'title' => 'Dune']]));
        $this->assertInstanceOf(Document::class, $one);
        $this->assertSame('Dune', $one->getAttribute('title'));

        $bulk = $this->open($this->sealed(['transaction' => '7', 'data' => [['$id' => 'one'], ['title' => 'Dune']]]));
        $this->assertInstanceOf(Document::class, $bulk[0]);
        $this->assertSame(['title' => 'Dune'], $bulk[1]);
    }

    public function testOnlyOperationsOfACollectionWithSecretsAreSealed(): void
    {
        $collection = static fn (string $sequence, array $attribute): Document => new Document(['$sequence' => $sequence, 'attributes' => [new Document(['type' => 'string', 'filters' => [], ...$attribute])]]);
        $collections = [$collection('1', []), $collection('2', ['filters' => ['encrypt']]), $collection('3', ['type' => 'relationship'])];
        $operation = static fn (string $collection, mixed $data): Document => new Document(['transactionInternalId' => '7', 'collectionInternalId' => $collection, 'data' => $data]);

        $data = new Document(['$id' => 'one', 'title' => 'Dune']);
        $operations = [$operation('1', $data), $operation('2', $data), $operation('3', $data), $operation('2', [$data]), $operation('2', [])];
        $sealed = StagedData::seal($operations, $collections);

        $this->assertSame([false, true, true, true, false], \array_map(static fn (Document $operation): bool => \is_array($operation->getAttribute('data')) && isset($operation->getAttribute('data')[StagedData::KEY]), $sealed));
        $this->assertStringNotContainsString('Dune', (string) \json_encode([$sealed[1], $sealed[2], $sealed[3]]));
        $this->assertSame($data, $operations[1]->getAttribute('data'), 'the operations given stay as they are');

        $opened = StagedData::open($sealed);
        $this->assertSame('Dune', $opened[1]->getAttribute('data')->getAttribute('title'));
        $this->assertSame('Dune', $opened[3]->getAttribute('data')[0]->getAttribute('title'));
    }

    public function testOtherDataIsLeftAsItIs(): void
    {
        $sealed = $this->sealed(['transaction' => '7', 'data' => ['title' => 'Dune']]);

        foreach ([['title' => 'Dune'], [], null, [StagedData::KEY => 'text'], [StagedData::KEY => 1], [...$sealed, 'title' => 'Dune']] as $data) {
            $this->assertSame($data, $this->open($data));
        }
    }

    public function testAValueSealedForAnythingElseIsNotOpened(): void
    {
        foreach ([['transaction' => '8', 'data' => ['title' => 'Dune']], ['data' => ['title' => 'Dune']], ['password' => 'secret']] as $value) {
            $sealed = $this->sealed($value);

            $this->assertSame($sealed, $this->open($sealed));
        }
    }

    /**
     * @param array<string, mixed> $value
     * @return array<string, string>
     */
    private function sealed(array $value): array
    {
        return [StagedData::KEY => Envelope::seal(\json_encode($value, JSON_THROW_ON_ERROR))];
    }

    private function open(mixed $data): mixed
    {
        return StagedData::open([new Document(['transactionInternalId' => '7', 'data' => $data])])[0]->getAttribute('data');
    }
}
