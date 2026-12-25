<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\Validator;

use Appwrite\Auth\Validator\EmailExchange;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Adapter\Memory;
use Utopia\Cache\Cache;
use Utopia\DNS\Batch;
use Utopia\DNS\Message;
use Utopia\DNS\Message\Question;
use Utopia\DNS\Message\Record;

final class EmailExchangeTest extends TestCase
{
    /**
     * @return iterable<string, array{array<string>, bool}>
     */
    public static function denylists(): iterable
    {
        yield 'the server' => [['mx1.generator.example'], false];
        yield 'a parent of the server' => [['generator.example'], false];
        yield 'another case, with spaces and a root dot' => [[' MX1.Generator.example. '], false];
        yield 'the second entry' => [['other.example', 'own.example.com'], false];
        yield 'a sibling of the server' => [['mx2.generator.example'], true];
        yield 'an ending that is no parent' => [['erator.example'], true];
        yield 'empty entries' => [['', ' '], true];
    }

    /**
     * @param array<string> $denylist
     */
    #[DataProvider('denylists')]
    public function testMailServersAreMatchedAgainstTheDenylist(array $denylist, bool $valid): void
    {
        $servers = new MailServers(['own.example.com', 'MX1.Generator.example']);

        $this->assertSame($valid, $this->validator($denylist, $servers)->isValid('walter@Example.com'));
    }

    public function testADomainIsLookedUpOnce(): void
    {
        $cache = new Cache(new Memory());
        $servers = new MailServers(['mx.example.org']);

        $this->assertTrue($this->validator(['mx.example.net'], $servers, $cache)->isValid('walter@example.com'));
        // The servers are what is cached, so a server denied since is denied at once
        $this->assertFalse($this->validator(['mx.example.org'], $servers, $cache)->isValid('jesse@EXAMPLE.com'));
        $this->assertSame(['example.com'], $servers->lookups);
    }

    public function testADomainWithoutMailServersIsLookedUpOnce(): void
    {
        $cache = new Cache(new Memory());
        $servers = new MailServers([], Message::RCODE_NXDOMAIN);

        $this->assertTrue($this->validator(['mx.example.org'], $servers, $cache)->isValid('walter@example.com'));
        $this->assertTrue($this->validator(['mx.example.org'], $servers, $cache)->isValid('walter@example.com'));
        $this->assertSame(['example.com'], $servers->lookups);
    }

    public function testNothingIsLookedUpWithoutADenylistOrDomain(): void
    {
        $servers = new MailServers(['mx.example.org']);

        $this->assertTrue($this->validator([], $servers)->isValid('walter@example.com'));
        $this->assertTrue($this->validator([''], $servers)->isValid('walter@example.com'));
        $this->assertTrue($this->validator(['mx.example.org'], $servers)->isValid('walter'));
        $this->assertSame([], $servers->lookups);
    }

    public function testAFailedLookupIsValidAndAskedAgain(): void
    {
        $cache = new Cache(new Memory());
        $servers = new MailServers(['mx.example.org'], Message::RCODE_SERVFAIL);

        $this->assertTrue($this->validator(['mx.example.org'], $servers, $cache)->isValid('walter@example.com'));
        $this->assertTrue($this->validator(['mx.example.org'], $servers, $cache)->isValid('walter@example.com'));
        $this->assertSame(['example.com', 'example.com'], $servers->lookups);
    }

    public function testAnUnreachableResolverIsValid(): void
    {
        $this->assertTrue($this->validator(['mx.example.org'], new MailServers(null))->isValid('walter@example.com'));
    }

    public function testOnlyStringsAreValid(): void
    {
        $this->assertFalse($this->validator(['mx.example.org'], new MailServers([]))->isValid(null));
    }

    /**
     * @param array<string> $denylist
     */
    private function validator(array $denylist, MailServers $servers, ?Cache $cache = null): EmailExchange
    {
        return new EmailExchange($denylist, ['192.0.2.53'], $cache ?? new Cache(new Memory()), $servers);
    }
}

/**
 * A resolver that has the same mail servers for every domain, or can't be reached when it has null.
 */
final class MailServers extends Batch
{
    /**
     * @var array<string>
     */
    public array $lookups = [];

    /**
     * @param array<string>|null $hosts
     */
    public function __construct(private readonly ?array $hosts, private readonly int $code = Message::RCODE_NOERROR)
    {
        parent::__construct();
    }

    public function query(array $questions, float $timeout = 5): array
    {
        return \array_map(function (array $asked): Message|\Throwable {
            /** @var Question $question */
            [, $question] = $asked;
            $this->lookups[] = $question->name;

            if ($this->hosts === null) {
                return new \Exception('192.0.2.53 timed out.');
            }

            $query = Message::query($question);

            return Message::response(
                $query->header,
                $this->code,
                questions: [$question],
                answers: \array_map(fn (string $host): Record => new Record($question->name, Record::TYPE_MX, rdata: $host, priority: 10), $this->hosts),
                authority: [new Record($question->name, Record::TYPE_SOA, rdata: 'ns.example.com hostmaster.example.com 1 3600 600 86400 60')],
            );
        }, $questions);
    }
}
