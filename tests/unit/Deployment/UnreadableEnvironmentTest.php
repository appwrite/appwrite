<?php

declare(strict_types=1);

namespace Tests\Unit\Deployment;

use Appwrite\Deployment\Deployments;
use Appwrite\Event\Publisher\Build as BuildPublisher;
use Appwrite\Extend\Exception;
use OpenRuntimes\Orchestrator\Jobs;
use PHPUnit\Framework\TestCase;
use Psr\Http\Client\ClientInterface;
use Psr\Http\Message\RequestInterface;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Psr7\Response;
use Utopia\Psr7\Stream;

final class UnreadableEnvironmentTest extends TestCase
{
    private const string KEY = '_APP_OPENSSL_KEY_V1';

    private string|false $previousKey = false;

    protected function setUp(): void
    {
        $this->previousKey = \getenv(self::KEY);
        \putenv(self::KEY . '=unit-test-key');
    }

    protected function tearDown(): void
    {
        \putenv($this->previousKey === false ? self::KEY : self::KEY . '=' . $this->previousKey);
    }

    public function testABuildWhoseEnvironmentCannotBeReadFailsWithTheReasonAndSubmitsNoJob(): void
    {
        $deployment = new Document(['$id' => 'deployment', '$sequence' => '1', 'type' => 'manual', 'activate' => true, 'environment' => false]);
        $requests = 0;

        try {
            $this->deployments($deployment, $requests)->createFromUpload($this->function(), clone $deployment, 137);
            $this->fail('A build must not run on the project variables when its environment cannot be read');
        } catch (Exception $error) {
            $this->assertSame(Exception::DEPLOYMENT_ENVIRONMENT_UNREADABLE, $error->getType());
        }

        $this->assertSame('failed', $deployment->getAttribute('status'));
        $this->assertSame("\n" . $this->description() . "\n", $deployment->getAttribute('buildLogs'));
        $this->assertSame(0, $requests, 'No build job may be submitted');
    }

    private function deployments(Document $deployment, int &$requests): Deployments
    {
        $database = $this->createStub(Database::class);
        $database->method('updateDocument')->willReturnCallback(static function (string $collection, string $id, Document $update) use ($deployment): Document {
            $deployment->setAttributes($update->getArrayCopy());
            return clone $deployment;
        });
        $database->method('updateDocuments')->willReturnCallback(static function (string $collection, Document $update) use ($deployment): int {
            $deployment->setAttributes($update->getArrayCopy());
            return 1;
        });
        $database->method('getDocument')->willReturnCallback(static fn (): Document => clone $deployment);
        $database->method('find')->willReturn([]);

        $client = $this->createStub(ClientInterface::class);
        $client->method('sendRequest')->willReturnCallback(static function (RequestInterface $request) use (&$requests): Response {
            $requests++;
            return new Response(202, body: new Stream('{"id":"build","status":"accepted"}'));
        });

        return new Deployments(new Jobs($client), $database, new Document(['$id' => 'project', 'region' => 'default']), ['apiHostname' => 'localhost'], $this->createStub(BuildPublisher::class));
    }

    private function function(): Document
    {
        return new Document([
            '$id' => 'function',
            '$collection' => 'functions',
            'runtime' => \array_key_first(Config::getParam('runtimes-v2')),
            'vars' => [new Document(['key' => 'DATABASE_URL', 'value' => 'postgres://production'])],
        ]);
    }

    private function description(): string
    {
        return Config::getParam('errors')[Exception::DEPLOYMENT_ENVIRONMENT_UNREADABLE]['description'];
    }
}
