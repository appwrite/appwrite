<?php

declare(strict_types=1);

namespace Tests\Unit\Event;

use Appwrite\Event\Realtime;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class RealtimeDeploymentPayloadTest extends TestCase
{
    public function testDeploymentEventDropsTheOverrides(): void
    {
        $realtime = new Realtime();
        $realtime
            ->setEvent('sites.[siteId].deployments.[deploymentId].update')
            ->setParam('siteId', 'site1')
            ->setParam('deploymentId', 'deployment1')
            ->setPayload($this->deployment()->getArrayCopy());

        $payload = $realtime->getRealtimePayload();

        $this->assertArrayNotHasKey('overrides', $payload, 'The preview database credentials must never reach a realtime subscriber');
        $this->assertArrayNotHasKey('runtimeDropPending', $payload, 'Internal activation state must never reach a realtime subscriber');
        $this->assertSame('deployment1', $payload['$id']);
        $this->assertSame('building', $payload['status']);
    }

    public function testFunctionDeploymentEventDropsTheOverrides(): void
    {
        $payload = (new Realtime())
            ->setEvent('functions.[functionId].deployments.[deploymentId].update')
            ->setPayload($this->deployment()->getArrayCopy())
            ->getRealtimePayload();

        $this->assertArrayNotHasKey('overrides', $payload);
        $this->assertArrayNotHasKey('runtimeDropPending', $payload);
        $this->assertSame('deployment1', $payload['$id']);
    }

    public function testDeploymentDocumentDropsTheOverridesWhateverTheEvent(): void
    {
        $payload = (new Realtime())
            ->setPayload($this->deployment()->getArrayCopy())
            ->getRealtimePayload();

        $this->assertArrayNotHasKey('overrides', $payload);
        $this->assertArrayNotHasKey('runtimeDropPending', $payload);
        $this->assertSame('deployment1', $payload['$id']);
    }

    public function testOtherPayloadsKeepTheirFields(): void
    {
        $payload = (new Realtime())
            ->setEvent('functions.[functionId].executions.[executionId].update')
            ->setPayload(['$id' => 'execution1', '$collection' => 'executions', 'overrides' => 'kept'])
            ->getRealtimePayload();

        $this->assertSame('kept', $payload['overrides']);
    }

    private function deployment(): Document
    {
        return new Document([
            '$id' => 'deployment1',
            '$collection' => 'deployments',
            'status' => 'building',
            'runtimeDropPending' => true,
            'overrides' => [
                'DATABASE_URL' => 'postgres://user:secret@branch.internal:5432/app',
                'APPWRITE_DATABASE_PASSWORD' => 'secret',
            ],
        ]);
    }
}
