<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\VCS\Http\Entire\Events;

use Appwrite\Platform\Modules\VCS\Http\Entire\Events\Create;
use Appwrite\Vcs\Factory as VcsFactory;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Platform\Modules\VCS\Http\AdapterBuilt;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\Method;

final class CreateTest extends TestCase
{
    private const string REPOSITORY = 'entire-repository';

    private const string CONNECTED = 'connected-installation';

    private const string OTHER = 'other-installation';

    /** @var list<string> The installations a VCS adapter was built for, in order */
    private array $adapters = [];

    /** @var array<string, array<string, Document>> */
    private array $platform = [];

    /** @var array<string, array<string, Document>> */
    private array $project = [];

    protected function setUp(): void
    {
        $this->platform = [
            'repositories' => [
                'repository' => new Document([
                    '$id' => 'repository',
                    'installationId' => 'connected',
                    'installationInternalId' => '10',
                    'projectId' => 'project',
                    'projectInternalId' => '1',
                    'providerRepositoryId' => self::REPOSITORY,
                    'resourceId' => 'landing',
                    'resourceType' => 'site',
                ]),
            ],
            'installations' => [
                'connected' => $this->installation('connected', '10', self::CONNECTED),
            ],
        ];

        $this->project = [
            'sites' => [
                'landing' => new Document([
                    '$id' => 'landing',
                    'repositoryId' => 'repository',
                    'installationId' => 'connected',
                ]),
            ],
        ];
    }

    public function testAPushFromAnotherInstallationDeploysNothing(): void
    {
        $this->push(self::OTHER);

        $this->assertSame([], $this->adapters, 'A repository connected through one installation must not deploy a delivery from another');
    }

    public function testAPushFromTheConnectedInstallationDeploys(): void
    {
        try {
            $this->push(self::CONNECTED);
            $this->fail('The push should have reached the deployment');
        } catch (AdapterBuilt) {
        }

        $this->assertSame([self::CONNECTED], $this->adapters);
    }

    public function testAPushFromAnInstallationTheProjectAlsoHasDeploys(): void
    {
        $this->platform['installations']['other'] = $this->installation('other', '20', self::OTHER);

        try {
            $this->push(self::OTHER);
            $this->fail('The push should have reached the deployment');
        } catch (AdapterBuilt) {
        }

        $this->assertSame([self::OTHER], $this->adapters);
    }

    public function testARepositoryDoesNotMoveToAnInstallationItsProjectDoesNotHave(): void
    {
        $moved = $this->move(self::OTHER);

        $this->assertNull($moved, 'A repository whose project lacks the delivering installation must deploy nothing');
        $this->assertSame('connected', $this->platform['repositories']['repository']->getAttribute('installationId'));
        $this->assertSame('connected', $this->project['sites']['landing']->getAttribute('installationId'));
    }

    public function testARepositoryMovesToAnInstallationItsProjectHas(): void
    {
        $this->platform['installations']['other'] = $this->installation('other', '20', self::OTHER);

        $moved = $this->move(self::OTHER);

        $this->assertNotNull($moved);
        $this->assertSame('other', $moved->getAttribute('installationId'));
        $this->assertSame('other', $this->platform['repositories']['repository']->getAttribute('installationId'));
        $this->assertSame('other', $this->project['sites']['landing']->getAttribute('installationId'));
    }

    public function testARepositoryConnectedThroughTheDeliveringInstallationStays(): void
    {
        $moved = $this->move(self::CONNECTED);

        $this->assertNotNull($moved);
        $this->assertSame('connected', $moved->getAttribute('installationId'));
    }

    private function push(string $providerInstallationId): void
    {
        $method = new \ReflectionMethod(Create::class, 'handlePushEvent');
        $method->invoke(new Create(), [
            'branch' => 'main',
            'repositoryId' => self::REPOSITORY,
            'repositoryName' => 'landing',
            'installationId' => $providerInstallationId,
            'commitHash' => 'abc123',
            'previousCommitHash' => 'def456',
            'owner' => 'owner',
        ], $this->vcsFactory(), $this->database($this->platform), new Authorization(), $this->createStub(Bus::class), fn () => $this->database($this->project), [], fn () => null);
    }

    private function move(string $providerInstallationId): ?Document
    {
        $method = new \ReflectionMethod(Create::class, 'moveRepository');

        $moved = $method->invoke(new Create(), $this->platform['repositories']['repository'], new Document(['$id' => 'project', '$sequence' => '1']), $providerInstallationId, $this->database($this->platform), new Authorization(), fn () => $this->database($this->project));

        return $moved instanceof Document ? $moved : null;
    }

    private function installation(string $id, string $sequence, string $providerInstallationId): Document
    {
        return new Document([
            '$id' => $id,
            '$sequence' => $sequence,
            'provider' => 'entire',
            'providerInstallationId' => $providerInstallationId,
            'projectId' => 'project',
            'projectInternalId' => '1',
        ]);
    }

    /**
     * Builds no adapter, so a delivery that reaches the deployment stops there.
     */
    private function vcsFactory(): VcsFactory
    {
        $vcsFactory = $this->createStub(VcsFactory::class);
        $vcsFactory->method('fromInstallation')->willReturnCallback(function (Document $installation): never {
            $this->adapters[] = \strval($installation->getAttribute('providerInstallationId'));

            throw new AdapterBuilt();
        });

        return $vcsFactory;
    }

    /**
     * A database over the given documents, which it updates in place.
     *
     * @param array<string, array<string, Document>> $documents
     */
    private function database(array &$documents): Database
    {
        $find = function (string $collection, array $queries = []) use (&$documents): array {
            return \array_values(\array_filter(
                $documents[$collection] ?? [],
                fn (Document $document): bool => $this->satisfies($document, $queries),
            ));
        };

        $database = $this->createStub(Database::class);
        $database->method('find')->willReturnCallback($find);
        $database->method('findOne')->willReturnCallback(fn (string $collection, array $queries = []): Document => $find($collection, $queries)[0] ?? new Document());
        $database->method('getDocument')->willReturnCallback(function (string $collection, string $id) use (&$documents): Document {
            return $documents[$collection][$id] ?? new Document();
        });
        $database->method('updateDocument')->willReturnCallback(function (string $collection, string $id, Document $changes) use (&$documents): Document {
            $documents[$collection][$id] = new Document([...$documents[$collection][$id]->getArrayCopy(), ...$changes->getArrayCopy()]);

            return $documents[$collection][$id];
        });

        return $database;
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
