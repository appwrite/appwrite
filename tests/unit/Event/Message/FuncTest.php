<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Event\Message\Func as FunctionMessage;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class FuncTest extends TestCase
{
    public function testRoundTripsEmbeddedDeploymentWithoutBuildOutput(): void
    {
        $deployment = new Document([
            '$id' => 'dep-1',
            '$sequence' => '17',
            'resourceId' => 'fn-1',
            'status' => 'ready',
            'buildPath' => '/builds/p1/dep-1.tar.gz',
            'entrypoint' => 'src/main.js',
            'startCommand' => 'node src/main.js',
            'type' => 'manual',
            'buildOutput' => str_repeat('x', 4096),
            'providerBranch' => 'main',
        ]);

        $message = new FunctionMessage(
            project: new Document(['$id' => 'proj-1', '$sequence' => '42']),
            functionId: 'fn-1',
            deployment: $deployment,
            type: 'http',
            path: '/hello',
            method: 'POST',
        );

        $serialized = $message->toArray();
        $this->assertIsArray($serialized['deployment']);
        $this->assertSame('dep-1', $serialized['deployment']['$id']);
        $this->assertSame('17', (string) $serialized['deployment']['$sequence']);
        $this->assertSame('ready', $serialized['deployment']['status']);
        $this->assertSame('main', $serialized['deployment']['providerBranch']);
        $this->assertArrayNotHasKey('buildOutput', $serialized['deployment']);

        $restored = FunctionMessage::fromArray($serialized);
        $this->assertInstanceOf(Document::class, $restored->deployment);
        $this->assertSame('dep-1', $restored->deployment->getId());
        $this->assertSame('/builds/p1/dep-1.tar.gz', $restored->deployment->getAttribute('buildPath'));
    }

    public function testParsesLegacyMessageWithoutDeployment(): void
    {
        $restored = FunctionMessage::fromArray([
            'project' => ['$id' => 'proj-1'],
            'functionId' => 'fn-1',
            'type' => 'http',
        ]);

        $this->assertNull($restored->deployment);
        $this->assertSame('fn-1', $restored->functionId);
    }
}
