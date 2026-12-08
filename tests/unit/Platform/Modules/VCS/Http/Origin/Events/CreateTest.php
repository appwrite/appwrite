<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\VCS\Http\Origin\Events;

use Appwrite\Platform\Modules\VCS\Http\Origin\Events\Create;
use Appwrite\Vcs\Factory as VcsFactory;
use PHPUnit\Framework\TestCase;
use Utopia\Bus\Bus;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Query\Method;
use Utopia\VCS\Adapter\Git;

final class CreateTest extends TestCase
{
    private const string REPOSITORY = 'origin-repository';

    private const string CONNECTED = 'connected-installation';

    private const string OTHER = 'other-installation';

    public function testAPushFromAnotherInstallationDeploysNothing(): void
    {
        $this->assertSame([[self::OTHER, []]], $this->handle('handlePushEvent', $this->push(self::OTHER)), 'A repository connected through one installation must not deploy a delivery from another');
    }

    public function testAPullRequestFromAnotherInstallationDeploysNothing(): void
    {
        $this->assertSame([[self::OTHER, []]], $this->handle('handlePullRequestEvent', $this->pullRequest(self::OTHER)), 'A repository connected through one installation must not deploy a delivery from another');
    }

    public function testAPushFromTheConnectedInstallationDeploys(): void
    {
        $this->assertSame([[self::CONNECTED, ['repository']]], $this->handle('handlePushEvent', $this->push(self::CONNECTED)));
    }

    public function testAPullRequestFromTheConnectedInstallationDeploys(): void
    {
        $this->assertSame([[self::CONNECTED, ['repository']]], $this->handle('handlePullRequestEvent', $this->pullRequest(self::CONNECTED)));
    }

    /**
     * @param array<string, mixed> $payload
     * @return list<array{string, list<string>}>
     */
    private function handle(string $handler, array $payload): array
    {
        $action = new RecordingCreate();

        $method = new \ReflectionMethod(Create::class, $handler);
        $method->invoke($action, $payload, $this->vcsFactory(), $this->dbForPlatform(), new Authorization(), $this->createStub(Bus::class), fn () => null, [], fn () => null);

        return $action->deployments;
    }

    /**
     * @return array<string, mixed>
     */
    private function push(string $providerInstallationId): array
    {
        return [
            'branch' => 'main',
            'repositoryId' => self::REPOSITORY,
            'repositoryName' => 'landing',
            'installationId' => $providerInstallationId,
            'commitHash' => 'abc123',
            'owner' => 'owner',
        ];
    }

    /**
     * @return array<string, mixed>
     */
    private function pullRequest(string $providerInstallationId): array
    {
        return [
            'action' => 'opened',
            'branch' => 'feature',
            'repositoryId' => self::REPOSITORY,
            'repositoryName' => 'landing',
            'installationId' => $providerInstallationId,
            'pullRequestNumber' => 1,
            'commitHash' => 'abc123',
            'owner' => 'owner',
        ];
    }

    private function vcsFactory(): VcsFactory
    {
        $vcsFactory = $this->createStub(VcsFactory::class);
        $vcsFactory->method('fromInstallation')->willReturn($this->createStub(Git::class));

        return $vcsFactory;
    }

    /**
     * A platform database holding one repository, connected through the connected installation.
     */
    private function dbForPlatform(): Database
    {
        $documents = [
            'repositories' => [new Document([
                '$id' => 'repository',
                'installationId' => 'installation',
                'providerRepositoryId' => self::REPOSITORY,
            ])],
            'installations' => [new Document([
                '$id' => 'installation',
                'provider' => 'origin',
                'providerInstallationId' => self::CONNECTED,
            ])],
        ];

        $dbForPlatform = $this->createStub(Database::class);
        $dbForPlatform->method('find')->willReturnCallback(fn (string $collection, array $queries = []): array => \array_values(\array_filter(
            $documents[$collection] ?? [],
            fn (Document $document): bool => $this->satisfies($document, $queries),
        )));

        return $dbForPlatform;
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
