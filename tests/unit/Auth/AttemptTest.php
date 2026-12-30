<?php

declare(strict_types=1);

namespace Tests\Unit\Auth;

use Appwrite\Auth\Attempt;
use Appwrite\Event\Message\Audit as AuditMessage;
use Appwrite\Event\Publisher\Audit as AuditPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Utopia\Request;
use PHPUnit\Framework\TestCase;
use Swoole\Http\Request as SwooleRequest;
use Tests\Unit\Event\MockPublisher;
use Utopia\Abuse\Tests\TimeLimit\Memory;
use Utopia\Abuse\Tests\TimeLimit\Store;
use Utopia\Database\Document;
use Utopia\Http\Route;
use Utopia\Queue\Queue;
use Utopia\Validator\Text;

final class AttemptTest extends TestCase
{
    private const string SECRET = 'server-secret';
    private const string EMAIL = 'Ada@Example.com';
    private const string PASSWORD = 'correct-horse-battery-staple';

    private ?string $edition = null;

    protected function setUp(): void
    {
        $edition = \getenv('_APP_EDITION');
        $this->edition = $edition === false ? null : $edition;
        // The audit publisher drops every message on self-hosted.
        \putenv('_APP_EDITION=cloud');
    }

    protected function tearDown(): void
    {
        \putenv($this->edition === null ? '_APP_EDITION' : '_APP_EDITION=' . $this->edition);
    }

    private function project(string $id = 'project1'): Document
    {
        return new Document(['$id' => $id, '$sequence' => '42', 'teamId' => 'team1', 'teamInternalId' => '84']);
    }

    /**
     * The route of `POST /v1/account/sessions/email`, with the labels and params the failure reads.
     */
    private function emailSession(): Route
    {
        return (new Route('POST', '/v1/account/sessions/email'))
            ->label('audits.event', 'session.create')
            ->label('audits.resource', 'user/{response.userId}')
            ->label('auth.type', 'email-password')
            ->param('email', '', new Text(256))
            ->param('password', '', new Text(256));
    }

    /**
     * @param array<string, mixed> $params
     */
    private function request(array $params, string $ip = '203.0.113.10'): Request
    {
        $swoole = new SwooleRequest();
        $swoole->server = ['remote_addr' => $ip, 'request_method' => 'POST', 'request_uri' => '/v1/account/sessions/email'];
        $swoole->header = ['host' => 'cloud.example.test', 'user-agent' => 'Mozilla/5.0 Test', 'x-sdk-name' => 'Web', 'x-sdk-version' => '20.0.0'];
        $swoole->post = $params;

        return new Request($swoole);
    }

    private function storedUser(): Document
    {
        return new Document([
            '$id' => 'user1',
            '$sequence' => '7',
            'name' => 'Ada Lovelace',
            'email' => \strtolower(self::EMAIL),
            'phone' => '+15555550100',
            'password' => '$argon2id$v=19$m=65536,t=4,p=3$c29tZXNhbHQ$aGFzaGVkcGFzc3dvcmQ',
            'hash' => 'argon2',
            'secret' => 'otp-secret',
            'tokens' => [['$id' => 'token1', 'secret' => 'token-secret']],
        ]);
    }

    private function failed(Attempt $attempt, Request $request, Document $user = new Document(), bool|string $admitted = true, string $secret = self::SECRET): AuditMessage
    {
        $route = $this->emailSession();

        return $attempt->failure(
            event: (string) Attempt::event($route, 401),
            route: $route,
            request: $request,
            project: $this->project(),
            user: $user,
            impersonator: new Document(),
            mode: APP_MODE_DEFAULT,
            error: Exception::USER_INVALID_CREDENTIALS,
            code: 401,
            secret: $secret,
            admitted: $admitted,
        );
    }

    public function testOnlyClientErrorsOfAuthRoutesAreAudited(): void
    {
        $route = $this->emailSession();

        $this->assertSame('session.create.failed', Attempt::event($route, 401));
        $this->assertSame('session.create.failed', Attempt::event($route, 429));
        $this->assertNull(Attempt::event($route, 500));
        $this->assertNull(Attempt::event($route, 201));
        $this->assertSame('challenges.update.failed', Attempt::event((new Route('PUT', '/v1/account/mfa/challenges'))->label('audits.event', 'challenges.update'), 400));
        $this->assertSame('recovery.update.failed', Attempt::event((new Route('PUT', '/v1/account/recovery'))->label('audits.event', 'recovery.update'), 401));
        $this->assertNull(Attempt::event((new Route('PATCH', '/v1/account/name'))->label('audits.event', 'user.update'), 400));
        $this->assertNull(Attempt::event(new Route('GET', '/v1/account'), 401));
    }

    public function testWrongPasswordIsAuditedOnceWithoutSecrets(): void
    {
        $publisher = new MockPublisher();
        $audits = new AuditPublisher($publisher, new Queue('v1-audits'));
        $attempt = new Attempt();
        $attempt->setUser($this->storedUser());

        $audits->enqueue($this->failed($attempt, $this->request(['email' => self::EMAIL, 'password' => self::PASSWORD])));

        $events = $publisher->getEvents('v1-audits');
        $this->assertCount(1, $events);
        $message = $events[0];
        $this->assertSame('session.create.failed', $message['event']);
        $this->assertSame('user/user1', $message['resource']);
        $this->assertSame(['$id' => 'user1', '$sequence' => '7', 'type' => 'user'], $message['user']);
        $this->assertSame('203.0.113.10', $message['ip']);
        $this->assertSame('Mozilla/5.0 Test', $message['userAgent']);
        $this->assertSame('web', $message['sdk']);
        $this->assertSame('user_invalid_credentials', $message['data']['error']);
        $this->assertSame(401, $message['data']['code']);
        $this->assertSame('email-password', $message['data']['method']);
        $this->assertSame('email', $message['data']['identifierType']);
        $this->assertSame(Attempt::hash(self::SECRET, $this->project(), \strtolower(self::EMAIL)), $message['data']['identifier']);
        $this->assertSame('', $message['reason']);

        $queued = \json_encode($message, JSON_THROW_ON_ERROR);
        foreach ([self::PASSWORD, self::EMAIL, \strtolower(self::EMAIL), 'Ada Lovelace', '+15555550100', 'argon2', 'otp-secret', 'token-secret'] as $secret) {
            $this->assertStringNotContainsStringIgnoringCase($secret, $queued);
        }
    }

    public function testUnknownAccountIsNamedByAHashNotItsEmail(): void
    {
        $message = $this->failed(new Attempt(), $this->request(['email' => self::EMAIL, 'password' => self::PASSWORD]))->toArray();

        $hash = Attempt::hash(self::SECRET, $this->project(), \strtolower(self::EMAIL));
        $this->assertSame(64, \strlen($hash));
        $this->assertSame('identifier/' . $hash, $message['resource']);
        $this->assertSame('guest', $message['user']['type']);
        $this->assertArrayNotHasKey('$id', $message['user']);
        $this->assertSame($hash, $message['data']['identifier']);

        $queued = \json_encode($message, JSON_THROW_ON_ERROR);
        $this->assertStringNotContainsStringIgnoringCase(self::EMAIL, $queued);
        $this->assertStringNotContainsString(self::PASSWORD, $queued);
    }

    public function testAttemptsOnOneIdentifierShareAHash(): void
    {
        $project = $this->project();

        $this->assertSame(
            $this->failed(new Attempt(), $this->request(['email' => 'ada@example.com']))->data['identifier'],
            $this->failed(new Attempt(), $this->request(['email' => ' ADA@example.com '], '198.51.100.7'))->data['identifier'],
        );
        $this->assertNotSame(Attempt::hash(self::SECRET, $project, 'ada@example.com'), Attempt::hash(self::SECRET, $project, 'bob@example.com'));
        // Scoped to the project and keyed by the server's secret.
        $this->assertNotSame(Attempt::hash(self::SECRET, $project, 'ada@example.com'), Attempt::hash(self::SECRET, $this->project('project2'), 'ada@example.com'));
        $this->assertNotSame(Attempt::hash(self::SECRET, $project, 'ada@example.com'), Attempt::hash('other-secret', $project, 'ada@example.com'));
        // The Rust API computes the same hash (`failures::hash`).
        $this->assertSame('2d84e7ea45cb7c3bf3c75fdcc4518c41c02cdd01e121e29d455d49edb717678c', Attempt::hash(self::SECRET, $project, 'ada@example.com'));
    }

    public function testWithoutASecretNoIdentifierIsKept(): void
    {
        $message = $this->failed(new Attempt(), $this->request(['email' => self::EMAIL]), secret: '')->toArray();

        $this->assertSame('ip/203.0.113.10', $message['resource']);
        $this->assertArrayNotHasKey('identifier', $message['data']);
        $this->assertArrayNotHasKey('identifierType', $message['data']);
        $this->assertStringNotContainsStringIgnoringCase(self::EMAIL, \json_encode($message, JSON_THROW_ON_ERROR));
    }

    public function testTheUserBehindTheRequestIsNamed(): void
    {
        $session = new Document(['$id' => 'user2', '$sequence' => '9', 'name' => 'Bob', 'email' => 'bob@example.com']);
        $attempt = new Attempt();
        $attempt->setUser($this->storedUser());

        $message = $this->failed($attempt, $this->request([]), $session)->toArray();

        $this->assertSame(['$id' => 'user2', '$sequence' => '9', 'type' => 'user'], $message['user']);
        $this->assertSame('user/user2', $message['resource']);
    }

    public function testFailuresAreCappedPerProjectAndIp(): void
    {
        $store = new Store(\time());
        $window = fn (string $ip, string $project = 'project1'): Memory => new Memory(Attempt::key($this->project($project), $ip), Attempt::LIMIT + 1, Attempt::WINDOW, $store);

        $admitted = [];
        for ($i = 0; $i < Attempt::LIMIT + 5; $i++) {
            $admitted[] = Attempt::admit($window('203.0.113.10'));
        }

        $this->assertSame(\array_fill(0, Attempt::LIMIT, true), \array_slice($admitted, 0, Attempt::LIMIT));
        $this->assertSame('limited', $admitted[Attempt::LIMIT]);
        $this->assertSame(\array_fill(0, 4, false), \array_slice($admitted, Attempt::LIMIT + 1));

        // Another IP, or the same IP on another project, has a window of its own.
        $this->assertTrue(Attempt::admit($window('198.51.100.7')));
        $this->assertTrue(Attempt::admit($window('203.0.113.10', 'project2')));

        // The next window starts over.
        $store->now += Attempt::WINDOW;
        $this->assertTrue(Attempt::admit($window('203.0.113.10')));
    }

    public function testTheFirstDroppedFailureSaysSo(): void
    {
        $details = $this->failed(new Attempt(), $this->request(['email' => self::EMAIL]), admitted: 'limited')->data;

        $this->assertTrue($details['limited']);
        $this->assertSame(Attempt::LIMIT, $details['limit']);
        $this->assertSame(Attempt::WINDOW, $details['window']);
        $this->assertArrayNotHasKey('limited', $this->failed(new Attempt(), $this->request([]))->data);
    }

    public function testTheRouteDetailsAreKeptUnderTheFailure(): void
    {
        $route = $this->emailSession()->label('audits.data', ['method' => 'oauth2', 'provider' => 'github', 'error' => 'spoofed', 'password' => 'leaked']);

        $message = (new Attempt())->failure(
            event: 'session.create.failed',
            route: $route,
            request: $this->request(['email' => self::EMAIL, 'password' => self::PASSWORD]),
            project: $this->project(),
            user: new Document(),
            impersonator: new Document(),
            mode: APP_MODE_DEFAULT,
            error: Exception::USER_INVALID_CREDENTIALS,
            code: 401,
            secret: self::SECRET,
        )->toArray();

        $this->assertSame('oauth2', $message['data']['method']);
        $this->assertSame('github', $message['data']['provider']);
        $this->assertSame('user_invalid_credentials', $message['data']['error']);
        $this->assertArrayNotHasKey('password', $message['data']);
    }
}
