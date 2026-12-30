<?php

declare(strict_types=1);

namespace Tests\Unit\Abuse;

use Appwrite\Abuse\Limit;
use Appwrite\Utopia\Request;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Swoole\Http\Request as SwooleRequest;
use Utopia\Database\Document;
use Utopia\Http\Route;

final class LimitTest extends TestCase
{
    public function testAttemptsCountEveryRequest(): void
    {
        $limit = Limit::attempts(['ip', 'url'], 60, 60);

        $this->assertFalse($limit->failures);
        $this->assertSame(60, $limit->seconds);
    }

    public function testFailuresCountOnlyFailedRequests(): void
    {
        $limit = Limit::failures(['projectId', 'url', 'ip'], 100);

        $this->assertTrue($limit->failures);
        $this->assertSame(3600, $limit->seconds);
    }

    public function testTrustedCallersAreExemptFromAThroughputLimit(): void
    {
        $limit = Limit::attempts(['url', 'ip'], 10);

        $this->assertFalse($limit->everyone);
        $this->assertTrue($limit->counts(trusted: false));
        $this->assertFalse($limit->counts(trusted: true));
    }

    public function testALimitForEveryoneCountsTrustedCallersToo(): void
    {
        // A key, or a console caller in admin mode, guessing the code on a verification confirmation route.
        $limit = Limit::attempts(['projectId', 'url', 'param.userId'], 10, everyone: true);

        $this->assertTrue($limit->everyone);
        $this->assertTrue($limit->counts(trusted: false));
        $this->assertTrue($limit->counts(trusted: true));
    }

    /**
     * @return \Iterator<string, array{list<string>, int, int}>
     */
    public static function invalid(): \Iterator
    {
        yield 'no parts' => [[], 10, 60];
        yield 'no limit' => [['ip'], 0, 60];
        yield 'no window' => [['ip'], 10, 0];
        // Each of these would key every request the same, one count shared by every caller.
        yield 'unknown part' => [['project.$id'], 10, 60];
        yield 'placeholder syntax' => [['{ip}'], 10, 60];
        yield 'unnamed param' => [['param.'], 10, 60];
        // One abuse store serves the whole instance, and ids and addresses repeat across projects, so these
        // would let a caller on one project spend the quota of an account or an address on every other project.
        yield 'account without the project' => [['url', 'userId'], 10, 60];
        yield 'address without the project' => [['url', 'param.email'], 10, 60];
        yield 'account param without the project' => [['param.userId'], 10, 60];
    }

    /**
     * @param list<string> $by
     */
    #[DataProvider('invalid')]
    public function testInvalidLimitIsRefused(array $by, int $limit, int $seconds): void
    {
        $this->expectException(\InvalidArgumentException::class);

        Limit::failures($by, $limit, $seconds);
    }

    /**
     * @return \Iterator<string, array{list<string>}>
     */
    public static function callerScoped(): \Iterator
    {
        yield 'per project' => [['projectId', 'url', 'param.userId']];
        // A count also kept per ip only ever counts one caller's own requests, so no project can spend another's.
        yield 'per ip' => [['url', 'ip', 'param.userId']];
        yield 'per ip and account' => [['ip', 'method', 'url', 'userId']];
    }

    /**
     * @param list<string> $by
     */
    #[DataProvider('callerScoped')]
    public function testAccountLimitIsKeptPerProjectOrPerIp(array $by): void
    {
        $this->assertSame($by, Limit::failures($by, 10)->by);
    }

    public function testKeyFromTheRequestsValues(): void
    {
        $swoole = new SwooleRequest();
        $swoole->server = ['remote_addr' => '203.0.113.10', 'request_method' => 'POST'];
        $swoole->post = ['email' => 'Someone@Example.com', 'userId' => 'from-body'];
        $route = new Route('POST', '/v1/account/sessions/email');

        $values = Limit::values($route, new Request($swoole), new Document(['$id' => 'project']), new Document(['$id' => 'user']), ['userId' => 'from-path']);

        // Emails match case-insensitively, path params win, and a part the request lacks is empty.
        $this->assertSame(
            'projectId:project,url:/v1/account/sessions/email,param.email:someone@example.com,param.userId:from-path,ip:203.0.113.10,param.phone:',
            Limit::failures(['projectId', 'url', 'param.email', 'param.userId', 'ip', 'param.phone'], 10)->key($values),
        );
        // A part naming several params counts a value once, whichever of them carries it.
        $either = Limit::failures(['projectId', 'param.tokenId|userId'], 10);
        $this->assertSame(
            $either->key(['projectId' => 'project', 'param.tokenId' => 'challenge']),
            $either->key(['projectId' => 'project', 'param.userId' => 'challenge']),
        );
        $this->assertNotSame(
            $either->key(['projectId' => 'project', 'param.tokenId' => 'challenge']),
            $either->key(['projectId' => 'project', 'param.tokenId' => 'other']),
        );
    }

    public function testAnIpv6NetworkSharesOneKey(): void
    {
        $limit = Limit::attempts(['ip'], 10);
        $key = function (string $ip) use ($limit): string {
            $swoole = new SwooleRequest();
            $swoole->server = ['remote_addr' => $ip, 'request_method' => 'POST'];

            return $limit->key(Limit::values(new Route('POST', '/v1/account'), new Request($swoole), new Document(['$id' => 'project']), new Document(), []));
        };

        // One client holds a whole /64, so a new address from it is not a new budget; the next /64 is.
        $this->assertSame('ip:2001:db8:1:2::/64', $key('2001:db8:1:2::1'));
        $this->assertSame('ip:2001:db8:1:2::/64', $key('2001:DB8:1:2:ffff:ffff:ffff:ffff'));
        $this->assertSame('ip:2001:db8:1:3::/64', $key('2001:db8:1:3::1'));
        // IPv4 keeps the whole address, also when it arrives mapped into IPv6.
        $this->assertSame('ip:203.0.113.10', $key('203.0.113.10'));
        $this->assertSame('ip:203.0.113.10', $key('::ffff:203.0.113.10'));
    }

    public function testDirectoryUsernameVariantsShareOneKey(): void
    {
        $route = new Route('POST', '/v1/account/sessions/ldap');
        $limit = Limit::failures(['projectId', 'url', 'param.username'], 10);

        $keys = [];
        foreach (['alice', 'Alice', 'ALICE', ' aLiCe '] as $username) {
            $swoole = new SwooleRequest();
            $swoole->server = ['remote_addr' => '203.0.113.10', 'request_method' => 'POST'];
            $swoole->post = ['username' => $username];

            $keys[] = $limit->key(Limit::values($route, new Request($swoole), new Document(['$id' => 'project']), new Document(['$id' => 'user']), []));
        }

        // A directory finds the same entry for every spelling, so they share one failure budget.
        $this->assertSame(['projectId:project,url:/v1/account/sessions/ldap,param.username:alice'], \array_values(\array_unique($keys)));
    }

    public function testConsoleInboxAliasesShareOneKey(): void
    {
        $route = new Route('POST', '/v1/account/sessions/email');
        $limit = Limit::failures(['projectId', 'url', 'param.email'], 10);
        $key = function (string $email, string $projectId) use ($route, $limit): string {
            $swoole = new SwooleRequest();
            $swoole->server = ['remote_addr' => '203.0.113.10', 'request_method' => 'POST'];
            $swoole->post = ['email' => $email];

            return $limit->key(Limit::values($route, new Request($swoole), new Document(['$id' => $projectId]), new Document(['$id' => 'user']), []));
        };

        $keys = \array_map(fn (string $email): string => $key($email, 'console'), ['alexcarter@gmail.com', 'Alex.Carter@gmail.com', 'a.l.e.x.c.a.r.t.e.r+1@googlemail.com', 'jordanmiller@gmail.com']);

        // Gmail delivers every alias to one inbox, so on the console they share one count, and another inbox keeps its own.
        $this->assertSame([
            'projectId:console,url:/v1/account/sessions/email,param.email:alexcarter@gmail.com',
            'projectId:console,url:/v1/account/sessions/email,param.email:jordanmiller@gmail.com',
        ], \array_values(\array_unique($keys)));

        // Other projects keep the address as written, lowercased.
        $this->assertSame('projectId:project,url:/v1/account/sessions/email,param.email:alex.carter+1@gmail.com', $key('Alex.Carter+1@gmail.com', 'project'));
    }
}
