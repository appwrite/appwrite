<?php

declare(strict_types=1);

namespace Tests\Unit\Bus\Listeners;

use Appwrite\Bus\Events\ExecutionCompleted;
use Appwrite\Bus\Listeners\Errors;
use Appwrite\Event\Publisher\Error as ErrorPublisher;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Queue\Queue;

require_once __DIR__ . '/../../../../app/init.php';

final class ErrorsTest extends TestCase
{
    public function testFailedFunctionExecutionIsReported(): void
    {
        $publisher = new MockPublisher();

        (new Errors())->handle(new ExecutionCompleted(
            execution: [
                '$id' => 'execution',
                'resourceType' => 'functions',
                'resourceId' => 'function',
                'deploymentId' => 'deployment',
                'trigger' => 'http',
                'status' => 'failed',
                'errors' => "TypeError: boom\n    at main (/usr/local/server/src/function/index.js:2:9)",
                'requestPath' => '/orders',
            ],
            project: ['$id' => 'project', '$sequence' => 7],
            resource: ['$id' => 'function', 'runtime' => 'node-22'],
        ), new ErrorPublisher($publisher, new Queue('errors')));

        $events = $publisher->getEvents('errors');
        $this->assertCount(1, $events);
        $this->assertSame(['$id' => 'project', '$sequence' => '7'], $events[0]['project']);
        $event = $events[0]['event'];
        $this->assertSame(\md5('execution'), $event['event_id']);
        $this->assertSame('error', $event['level']);
        $this->assertSame('node', $event['platform']);
        $this->assertSame('deployment', $event['release']);
        $this->assertSame('function', $event['resource_type']);
        $this->assertSame('function', $event['resource_id']);
        $this->assertSame('execution', $event['execution_id']);
        $this->assertStringStartsWith('TypeError: boom', $event['message']);
        $this->assertSame(['trigger' => 'http', 'runtime' => 'node-22'], $event['tags']);
        $this->assertSame(['ipHash' => '', 'userAgent' => '', 'country' => ''], $events[0]['client']);
    }

    public function testSiteOutputIsReportedAsWarningFromItsEnd(): void
    {
        $publisher = new MockPublisher();

        (new Errors())->handle(new ExecutionCompleted(
            execution: [
                '$id' => 'log',
                'resourceType' => 'sites',
                'status' => 'completed',
                'errors' => \str_repeat('é', 40 * 1024) . 'Error: hydration failed',
            ],
            project: ['$id' => 'project', '$sequence' => 7],
            resource: ['$id' => 'site', 'buildRuntime' => 'node-22'],
        ), new ErrorPublisher($publisher, new Queue('errors')));

        $events = $publisher->getEvents('errors');
        $this->assertIsArray($events);
        $event = $events[0]['event'];
        $this->assertSame('warning', $event['level']);
        $this->assertSame('site', $event['resource_type']);
        $this->assertStringEndsWith('Error: hydration failed', $event['message']);
        $this->assertLessThanOrEqual(64 * 1024, \strlen($event['message']));
        $this->assertTrue(\mb_check_encoding($event['message'], 'UTF-8'));
    }

    public function testSuccessAndDisabledProjectsAreNotReported(): void
    {
        $publisher = new MockPublisher();
        $publisherForErrors = new ErrorPublisher($publisher, new Queue('errors'));
        $failed = ['$id' => 'execution', 'status' => 'failed', 'errors' => ''];

        (new Errors())->handle(new ExecutionCompleted(
            execution: ['$id' => 'execution', 'status' => 'completed', 'errors' => ''],
            project: ['$id' => 'project'],
        ), $publisherForErrors);
        (new Errors())->handle(new ExecutionCompleted(
            execution: $failed,
            project: ['$id' => 'project', 'services' => ['errors' => false]],
        ), $publisherForErrors);
        $this->assertNull($publisher->getEvents('errors'));

        $publisher = new MockPublisher();
        (new Errors())->handle(new ExecutionCompleted(execution: $failed, project: ['$id' => 'project']), new ErrorPublisher($publisher, new Queue('errors')));
        $events = $publisher->getEvents('errors');
        $this->assertIsArray($events);
        $this->assertSame('The execution failed with status code 0.', $events[0]['event']['message']);
    }
}
