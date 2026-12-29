<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Event\Message\Audit;
use Appwrite\Event\Message\AuditFailure;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class AuditFailureTest extends TestCase
{
    private function audit(): Audit
    {
        return new Audit(
            event: 'session.create.failed',
            project: new Document(['$id' => 'project1', '$sequence' => '42']),
            user: new Document(['$id' => 'user1', '$sequence' => '7', 'type' => 'user']),
            resource: 'user/user1',
            ip: '203.0.113.10',
        );
    }

    public function testOnlyListedScalarDetailsAreQueued(): void
    {
        $failure = new AuditFailure($this->audit(), [
            'error' => 'user_invalid_credentials',
            'code' => 401,
            'method' => 'email-password',
            'identifier' => \str_repeat('a', 64),
            'identifierType' => 'email',
            'password' => 'correct-horse-battery-staple',
            'secret' => 'token-secret',
            'email' => 'ada@example.com',
            'user' => ['password' => 'nested'],
            'limited' => ['not' => 'scalar'],
            'window' => null,
        ]);

        $this->assertSame([
            'error' => 'user_invalid_credentials',
            'code' => 401,
            'method' => 'email-password',
            'identifier' => \str_repeat('a', 64),
            'identifierType' => 'email',
        ], $failure->toArray()['data']);
    }

    public function testTheAuditIsQueuedAsItIs(): void
    {
        $message = (new AuditFailure($this->audit(), ['code' => 401]))->toArray();

        $expected = $this->audit()->toArray();
        unset($message['data']);
        $this->assertSame($expected, $message);
    }

    public function testDetailsSurviveTheQueue(): void
    {
        $failure = new AuditFailure($this->audit(), ['error' => 'user_invalid_token', 'code' => 401, 'limited' => true, 'limit' => 10, 'window' => 60]);

        $read = AuditFailure::fromArray(\json_decode(\json_encode($failure->toArray(), JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR));

        $this->assertSame($failure->details, $read->details);
        $this->assertSame('session.create.failed', $read->audit->event);
        $this->assertSame('user/user1', $read->audit->resource);
    }
}
