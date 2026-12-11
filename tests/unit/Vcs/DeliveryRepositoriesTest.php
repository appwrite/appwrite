<?php

declare(strict_types=1);

namespace Tests\Unit\Vcs;

use Appwrite\Vcs\DeliveryRepositories;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\Method;

final class DeliveryRepositoriesTest extends TestCase
{
    private const string REPOSITORY = 'provider-repository';

    private const string CONNECTED = 'connected-installation';

    private const string OTHER = 'other-installation';

    /** @var array<string, array<string, Document>> */
    private array $documents = [];

    protected function setUp(): void
    {
        $this->documents = [
            'repositories' => [
                'repository' => new Document([
                    '$id' => 'repository',
                    'installationId' => 'connected',
                    'projectInternalId' => '1',
                    'providerRepositoryId' => self::REPOSITORY,
                ]),
            ],
            'installations' => [
                'connected' => $this->installation('connected', 'entire', self::CONNECTED),
            ],
        ];
    }

    public function testADeliveryFromTheConnectedInstallationFindsTheRepository(): void
    {
        $found = $this->repositories()->connected(self::REPOSITORY, self::CONNECTED);

        $this->assertSame(['repository'], $this->ids($found));
    }

    public function testADeliveryFromAnotherInstallationFindsNothing(): void
    {
        $this->documents['installations']['other'] = $this->installation('other', 'entire', self::OTHER);

        $found = $this->repositories()->connected(self::REPOSITORY, self::OTHER);

        $this->assertSame([], $found, 'A repository connected through one installation must not deploy a delivery from another');
    }

    public function testADeliveryWithoutAnInstallationFindsNothing(): void
    {
        $this->assertSame([], $this->repositories()->connected(self::REPOSITORY, ''));
        $this->assertSame([], $this->repositories()->movable(self::REPOSITORY, ''));
    }

    public function testARepositoryConnectedThroughAnotherProviderIsNotFound(): void
    {
        $found = $this->repositories('origin')->connected(self::REPOSITORY, self::CONNECTED);

        $this->assertSame([], $found);
    }

    public function testADeliveryFromAnInstallationTheProjectDoesNotHaveFindsNothingToMove(): void
    {
        $found = $this->repositories()->movable(self::REPOSITORY, self::OTHER);

        $this->assertSame([], $found, 'A repository whose project lacks the delivering installation must not deploy its delivery');
    }

    public function testADeliveryFromAnInstallationTheProjectHasFindsTheRepositoryToMove(): void
    {
        $this->documents['installations']['other'] = $this->installation('other', 'entire', self::OTHER);

        $found = $this->repositories()->movable(self::REPOSITORY, self::OTHER);

        $this->assertSame(['repository'], $this->ids($found));
    }

    public function testADeliveryFromTheConnectedInstallationFindsTheRepositoryToMove(): void
    {
        $found = $this->repositories()->movable(self::REPOSITORY, self::CONNECTED);

        $this->assertSame(['repository'], $this->ids($found));
    }

    public function testARepositoryReceivesThroughTheInstallationItIsConnectedThrough(): void
    {
        $installation = $this->repositories()->receiving($this->documents['repositories']['repository'], $this->project(), self::CONNECTED);

        $this->assertSame('connected', $installation->getId());
    }

    public function testARepositoryReceivesThroughTheDeliveringInstallationOfItsProject(): void
    {
        $this->documents['installations']['other'] = $this->installation('other', 'entire', self::OTHER);

        $installation = $this->repositories()->receiving($this->documents['repositories']['repository'], $this->project(), self::OTHER);

        $this->assertSame('other', $installation->getId());
    }

    public function testARepositoryWhoseProjectLacksTheDeliveringInstallationReceivesNothing(): void
    {
        $installation = $this->repositories()->receiving($this->documents['repositories']['repository'], $this->project(), self::OTHER);

        $this->assertTrue($installation->isEmpty(), 'A repository whose project lacks the delivering installation must deploy nothing');
    }

    public function testARepositoryDoesNotReceiveThroughAnotherProjectsInstallation(): void
    {
        $this->documents['installations']['other'] = new Document([
            ...$this->installation('other', 'entire', self::OTHER)->getArrayCopy(),
            'projectInternalId' => '2',
        ]);

        $installation = $this->repositories()->receiving($this->documents['repositories']['repository'], $this->project(), self::OTHER);

        $this->assertTrue($installation->isEmpty());
    }

    private function repositories(string $provider = 'entire'): DeliveryRepositories
    {
        $find = fn (string $collection, array $queries = []): array => \array_values(\array_filter(
            $this->documents[$collection] ?? [],
            fn (Document $document): bool => $this->satisfies($document, $queries),
        ));

        $database = $this->createStub(Database::class);
        $database->method('find')->willReturnCallback($find);
        $database->method('findOne')->willReturnCallback(fn (string $collection, array $queries = []): Document => $find($collection, $queries)[0] ?? new Document());
        $database->method('getDocument')->willReturnCallback(fn (string $collection, string $id): Document => $this->documents[$collection][$id] ?? new Document());

        return new DeliveryRepositories($database, new Authorization(), $provider);
    }

    private function project(): Document
    {
        return new Document(['$id' => 'project', '$sequence' => '1']);
    }

    private function installation(string $id, string $provider, string $providerInstallationId): Document
    {
        return new Document([
            '$id' => $id,
            'provider' => $provider,
            'providerInstallationId' => $providerInstallationId,
            'projectInternalId' => '1',
        ]);
    }

    /**
     * @param array<Document> $documents
     * @return array<string>
     */
    private function ids(array $documents): array
    {
        return \array_map(fn (Document $document): string => $document->getId(), $documents);
    }

    /**
     * @param array<Query> $queries
     */
    private function satisfies(Document $document, array $queries): bool
    {
        foreach ($queries as $query) {
            if ($query->getMethod() === Method::Equal && !\in_array($document->getAttribute($query->getAttribute()), $query->getValues(), true)) {
                return false;
            }
        }

        return true;
    }
}
