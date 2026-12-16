<?php

declare(strict_types=1);

namespace Tests\E2E\DryRun;

use Appwrite\Auth\SigningKey;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

/**
 * Only the shadow service gets this POST. Neither fixture document exists in the project.
 */
final class ExecutionReplayTest extends Scope
{
    use ProjectCustom;
    use SideServer;

    public function testImmediateExecutionReplay(): void
    {
        $fixture = \json_decode((string) \file_get_contents(__DIR__ . '/../Services/Functions/async-job.json'), true, flags: JSON_THROW_ON_ERROR);
        $project = $this->getProject();
        $shadow = \curl_init('http://appwrite-rust-shadow/v1/functions/fn1/executions');
        $this->assertNotFalse($shadow);
        \curl_setopt_array($shadow, [
            CURLOPT_RETURNTRANSFER => true,
            CURLOPT_TIMEOUT => 15,
            CURLOPT_HTTPHEADER => [
                'Host: appwrite.test',
                'Content-Type: application/vnd.appwrite.shadow+json',
                'X-Appwrite-Project: ' . $project['$id'],
                'X-Appwrite-Key: ' . $project['apiKey'],
                'X-Appwrite-Shadow: 1',
                'X-Appwrite-Shadow-Effects: 1',
                'X-Appwrite-Shadow-Key: ' . \hash_hmac('sha256', 'rust-shadow', SigningKey::current()),
            ],
        ]);
        $state = [
            'functions' => ['fn1' => $fixture['function']],
            'deployments' => ['d1' => $fixture['deployment'] + ['$collection' => 'deployments', '$permissions' => []]],
        ];
        foreach ([true, 'true', 1, '1', false, null] as $async) {
            $params = $async === null ? [] : ['async' => $async];
            \curl_setopt($shadow, CURLOPT_POSTFIELDS, \json_encode([
                'state' => $state,
                'ids' => ['execution'],
                'contentType' => 'application/json',
                'body' => \json_encode($params + ['body' => '0'], JSON_THROW_ON_ERROR),
            ], JSON_THROW_ON_ERROR));
            $result = \curl_exec($shadow);
            $this->assertSame(200, \curl_getinfo($shadow, CURLINFO_HTTP_CODE));
            $reply = \json_decode((string) $result, true, flags: JSON_THROW_ON_ERROR);
            $this->assertSame('replay', $reply['mode']);
            $this->assertSame([], $reply['effects']['database']);
            $jobs = $reply['effects']['queues'];
            if (!$async) {
                $this->assertSame(405, $reply['status']);
                $this->assertCount(0, $jobs);
                continue;
            }

            $this->assertSame(202, $reply['status']);
            $this->assertSame('waiting', $reply['body']['status']);
            $this->assertSame('execution', $reply['body']['$id']);
            $this->assertSame('v1-functions', $jobs[0]['queue']);
            $this->assertSame('v1-executions', $jobs[1]['queue']);
            $this->assertSame('http', $jobs[0]['payload']['type']);
            $this->assertSame('0', $jobs[0]['payload']['body']);
            $this->assertSame($jobs[1]['payload']['execution'], $jobs[0]['payload']['execution']);
            $this->assertSame('execution', $jobs[1]['payload']['execution']['$id']);
        }
    }
}
