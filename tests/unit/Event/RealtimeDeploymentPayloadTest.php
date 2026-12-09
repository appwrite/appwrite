<?php

declare(strict_types=1);

namespace Tests\Unit\Event;

use Appwrite\Event\Realtime;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class RealtimeDeploymentPayloadTest extends TestCase
{
    public function testDeploymentEventDropsTheEnvironment(): void
    {
        $realtime = new Realtime();
        $realtime
            ->setEvent('sites.[siteId].deployments.[deploymentId].update')
            ->setParam('siteId', 'site1')
            ->setParam('deploymentId', 'deployment1')
            ->setPayload($this->deployment()->getArrayCopy());

        $payload = $realtime->getRealtimePayload();

        $this->assertArrayNotHasKey('environment', $payload, 'The preview database credentials must never reach a realtime subscriber');
        $this->assertArrayNotHasKey('runtimeDropPending', $payload, 'Internal activation state must never reach a realtime subscriber');
        $this->assertSame('deployment1', $payload['$id']);
        $this->assertSame('building', $payload['status']);
    }

    public function testFunctionDeploymentEventDropsTheEnvironment(): void
    {
        $payload = (new Realtime())
            ->setEvent('functions.[functionId].deployments.[deploymentId].update')
            ->setPayload($this->deployment()->getArrayCopy())
            ->getRealtimePayload();

        $this->assertArrayNotHasKey('environment', $payload);
        $this->assertArrayNotHasKey('runtimeDropPending', $payload);
        $this->assertSame('deployment1', $payload['$id']);
    }

    public function testDeploymentDocumentDropsTheEnvironmentWhateverTheEvent(): void
    {
        $payload = (new Realtime())
            ->setPayload($this->deployment()->getArrayCopy())
            ->getRealtimePayload();

        $this->assertArrayNotHasKey('environment', $payload);
        $this->assertArrayNotHasKey('runtimeDropPending', $payload);
        $this->assertSame('deployment1', $payload['$id']);
    }

    public function testOtherPayloadsKeepTheirFields(): void
    {
        $payload = (new Realtime())
            ->setEvent('functions.[functionId].executions.[executionId].update')
            ->setPayload(['$id' => 'execution1', '$collection' => 'executions', 'environment' => 'kept'])
            ->getRealtimePayload();

        $this->assertSame('kept', $payload['environment']);
    }

    private function deployment(): Document
    {
        return new Document([
            '$id' => 'deployment1',
            '$collection' => 'deployments',
            'status' => 'building',
            'runtimeDropPending' => true,
            'environment' => [
                'DATABASE_URL' => 'postgres://user:secret@branch.internal:5432/app',
                'APPWRITE_DATABASE_PASSWORD' => 'secret',
            ],
        ]);
    }
}
