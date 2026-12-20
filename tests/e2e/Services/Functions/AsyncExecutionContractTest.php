<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Functions;

use Appwrite\Auth\Key;
use Appwrite\Bus\Events\ExecutionScheduled;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Execution;
use Appwrite\Event\Message\Func as Job;
use Appwrite\Event\Publisher\Delete;
use Appwrite\Event\Publisher\Func;
use Appwrite\Extend\Exception;
use Appwrite\Geo\Geo;
use Appwrite\Locale\GeoRecord;
use Appwrite\Platform\Modules\Functions\Http\Executions\Create;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Response;
use Executor\Executor;
use PHPUnit\Framework\TestCase;
use Utopia\Auth\Proofs\Token;
use Utopia\Auth\Store;
use Utopia\Bus\Bus;
use Utopia\Config\Config;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Http\Adapter\Swoole\Request;

final class AsyncExecutionContractTest extends TestCase
{
    public function testAsyncValidatorDistinguishesIntegerOneFromFloats(): void
    {
        $param = (new Create())->getParams()['async'];
        $this->assertFalse($param['skipValidation']);
        foreach (['1', '1.0', '1e0'] as $raw) {
            $value = \json_decode($raw, flags: JSON_THROW_ON_ERROR);
            $this->assertSame('1', \strval($value));
            $this->assertSame($raw === '1', $param['validator']->isValid($value), $raw);
        }
    }

    public function testImmediateJobAndWaitingSnapshot(): void
    {
        $fixture = \json_decode((string) \file_get_contents(__DIR__ . '/async-job.json'), true, flags: JSON_THROW_ON_ERROR);
        $project = new Document($fixture['project'] + ['$permissions' => ['read("any")']]);
        $function = new Document($fixture['function']);
        $deployment = new Document($fixture['deployment']);
        $authorization = new Authorization();
        $authorization->addRole('any');
        $database = $this->createStub(Database::class);
        $database->method('getDocument')->willReturn($function, $deployment);
        $request = $this->createStub(Request::class);
        $request->method('getIP')->willReturn('0.0.0.0');
        $geo = $this->createStub(Geo::class);
        $geo->method('get')->willReturn(new GeoRecord(['countryCode' => '--', 'continentCode' => '--']));
        $response = $this->createMock(Response::class);
        $response->expects($this->once())->method('setStatusCode')->with(202);
        $response->expects($this->once())->method('dynamic')->with($this->isInstanceOf(Document::class), Response::MODEL_EXECUTION);
        $executor = $this->createMock(Executor::class);
        $executor->expects($this->never())->method('createExecution');
        $publisher = $this->createMock(Func::class);
        $job = null;
        $publisher->expects($this->once())->method('enqueue')->willReturnCallback(static function (Job $message) use (&$job): bool {
            $platform = Config::getParam('platform');
            try {
                Config::setParam('platform', ['apiHostname' => 'localhost']);
                $job = $message->toArray();
            } finally {
                Config::setParam('platform', $platform);
            }
            return true;
        });
        $bus = $this->createMock(Bus::class);
        $bus->expects($this->once())->method('dispatch')->willReturnCallback(function (ExecutionScheduled $event) use (&$job): void {
            $snapshot = new Execution(new Document($event->project), new Document($event->execution));
            $this->assertSame($job['project'], $snapshot->toArray()['project']);
            $this->assertSame($job['execution'], $event->execution);
        });

        (new Create())->action(
            'fn1',
            '0',
            true,
            '/test?q=x',
            'PATCH',
            ['Content-Type' => 'text/plain', 'X-Test' => 'private', 'agent' => false, 'empty' => null],
            null,
            $response,
            $request,
            $project,
            $database,
            $database,
            new User(),
            $this->createStub(Event::class),
            $publisher,
            $geo,
            $this->createStub(Store::class),
            new Token(),
            $executor,
            [],
            $authorization,
            $this->createStub(Delete::class),
            0,
            $bus
        );
        $this->assertIsArray($job);
        $this->assertSame($job['execution']['$id'], $job['headers']['x-appwrite-execution-id']);
        $job['execution']['$id'] = $job['headers']['x-appwrite-execution-id'] = 'execution';
        $job['execution']['$createdAt'] = $job['execution']['$updatedAt'] = '2026-01-01 00:00:00.000';
        $key = Key::decode($project, new Document(), new Document(), $job['headers']['x-appwrite-key']);
        $this->assertSame('fn1', $key->getFunctionId());
        $this->assertSame('', $key->getSiteId());
        $job['headers']['x-appwrite-key'] = 'ephemeral_test';
        $encoded = \json_decode(\json_encode($job, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
        $this->assertSame(self::ordered($fixture), self::ordered($encoded));
    }

    private static function ordered(mixed $value): mixed
    {
        if (!\is_array($value)) {
            return $value;
        }
        \ksort($value);

        return \array_map(self::ordered(...), $value);
    }

    public function testAdmissionOrder(): void
    {
        $function = ['$id' => 'fn1', 'enabled' => true, 'runtime' => 'node-22', 'deploymentId' => 'd1', 'execute' => ['user:another']];
        $deployment = ['$id' => 'd1', 'resourceId' => 'fn1', 'status' => 'ready'];
        $disabled = ['enabled' => false] + $function;
        foreach ([
            ['guests', [], [], ['X-Appwrite-Key' => 'reserved'], Exception::GENERAL_ARGUMENT_INVALID],
            ['guests', [], [], ['Bad-' => 'invalid'], Exception::GENERAL_ARGUMENT_INVALID],
            ['keys', [], [], [], Exception::FUNCTION_NOT_FOUND],
            ['guests', $disabled, [], [], Exception::FUNCTION_NOT_FOUND],
            ['users', $disabled, [], [], Exception::FUNCTION_NOT_FOUND],
            ['keys', $disabled, [], [], Exception::DEPLOYMENT_NOT_FOUND],
            ['owner', $disabled, [], [], Exception::DEPLOYMENT_NOT_FOUND],
            ['guests', ['runtime' => 'unknown'] + $function, [], [], Exception::FUNCTION_RUNTIME_UNSUPPORTED],
            ['guests', $function, [], [], Exception::DEPLOYMENT_NOT_FOUND],
            ['guests', $function, ['resourceId' => 'other'], [], Exception::DEPLOYMENT_NOT_FOUND],
            ['guests', $function, ['status' => 'building'] + $deployment, [], Exception::BUILD_NOT_READY],
            ['guests', $function, $deployment, [], Exception::USER_UNAUTHORIZED],
        ] as [$role, $resource, $active, $headers, $error]) {
            $authorization = new Authorization();
            $authorization->addRole($role);
            $database = $this->createStub(Database::class);
            $database->method('getDocument')->willReturn(new Document($resource), new Document($active));
            $publisher = $this->createMock(Func::class);
            $publisher->expects($this->never())->method('enqueue');
            try {
                (new Create())->action(
                    'fn1',
                    '',
                    true,
                    '/',
                    'POST',
                    $headers,
                    null,
                    $this->createStub(Response::class),
                    $this->createStub(Request::class),
                    new Document(),
                    $database,
                    $database,
                    new User(),
                    $this->createStub(Event::class),
                    $publisher,
                    $this->createStub(Geo::class),
                    $this->createStub(Store::class),
                    new Token(),
                    $this->createStub(Executor::class),
                    [],
                    $authorization,
                    $this->createStub(Delete::class),
                    0,
                    new Bus()
                );
                $this->fail('Expected ' . $error);
            } catch (Exception $exception) {
                $this->assertSame($error, $exception->getType());
            }
        }
    }
}
