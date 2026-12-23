<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Account;

use Appwrite\Event\Context\Audit;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Event\Publisher\Messaging as MessagingPublisher;
use Appwrite\Extend\Exception;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Email\Create as EmailToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\MagicURL\Create as MagicURLToken;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\Phone\Create as PhoneToken;
use Appwrite\Usage\Context;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Auth\Proofs\Code;
use Utopia\Auth\Proofs\Password;
use Utopia\Auth\Store;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Locale\Locale;

/**
 * The routes that send a code or a link create a user for an address or a number without one. The ID "0" is
 * refused only there: an account that exists gets its token, whatever ID the request names.
 */
final class TokensTest extends TestCase
{
    private const string EMAIL = 'person@example.com';

    private const string PHONE = '+15550001111';

    /** @var array<string, string|false> */
    private array $environment = [];

    protected function setUp(): void
    {
        foreach (['_APP_SMTP_HOST' => 'maildev', '_APP_SMS_PROVIDER' => 'sms://user:secret@mock'] as $name => $value) {
            $this->environment[$name] = \getenv($name);
            \putenv("{$name}={$value}");
        }
    }

    protected function tearDown(): void
    {
        foreach ($this->environment as $name => $value) {
            \putenv($value === false ? $name : "{$name}={$value}");
        }
    }

    /**
     * @return array<string, array{string}>
     */
    public static function routes(): array
    {
        return ['email' => ['email'], 'magic URL' => ['magic-url'], 'phone' => ['phone']];
    }

    #[DataProvider('routes')]
    public function testANewUserCannotHaveTheIdZero(string $route): void
    {
        $written = [];
        try {
            $this->request($route, '0', new Document(), $written);
            $this->fail('The ID was accepted.');
        } catch (Exception $exception) {
            $this->assertSame(Exception::GENERAL_ARGUMENT_INVALID, $exception->getType());
            $this->assertSame(400, $exception->getCode());
            $this->assertStringStartsWith('Invalid `userId` param: ', $exception->getMessage());
        }
        $this->assertSame([], $written);
    }

    #[DataProvider('routes')]
    public function testAnotherIdCreatesTheUser(string $route): void
    {
        foreach (['00', '0a'] as $userId) {
            $written = [];
            $this->request($route, $userId, new Document(), $written);
            $this->assertSame([['users', $userId]], $written);
        }

        $written = [];
        $this->request($route, 'unique()', new Document(), $written);
        $this->assertCount(1, $written);
        $this->assertSame('users', $written[0][0]);
        $this->assertNotSame('unique()', $written[0][1]);
    }

    #[DataProvider('routes')]
    public function testAnAccountThatExistsGetsItsTokenWhateverTheId(string $route): void
    {
        $user = new Document(['$id' => 'ada', '$sequence' => '1', 'email' => self::EMAIL, 'phone' => self::PHONE]);
        $written = [];
        $this->request($route, '0', $user, $written);
        $this->assertSame([['tokens', 'ada']], $written);
    }

    /**
     * Runs the route's action until it first stores a document, and adds that document's collection and user.
     *
     * @param list<array{string, string}> $written
     */
    private function request(string $route, string $userId, Document $user, array &$written): void
    {
        $stored = new \RuntimeException('stored');
        $database = $this->createStub(Database::class);
        $database->method('getMaxUidLength')->willReturn(36);
        $database->method('findOne')->willReturnCallback(fn (string $collection): Document => $collection === 'users' ? $user : new Document());
        $database->method('getDocument')->willReturn($user);
        $database->method('withTransaction')->willReturnCallback(fn (callable $callback): mixed => $callback());
        $database->method('createDocument')->willReturnCallback(function (string $collection, Document $document) use (&$written, $stored): never {
            $written[] = [$collection, $collection === 'users' ? $document->getId() : $document->getAttribute('userId')];
            throw $stored;
        });

        $mails = $this->createMock(MailPublisher::class);
        $mails->expects($this->never())->method('enqueue');
        $messages = $this->createMock(MessagingPublisher::class);
        $messages->expects($this->never())->method('enqueue');

        $arguments = [
            'userId' => $userId,
            'request' => $this->createStub(Request::class),
            'response' => $this->createStub(Response::class),
            'project' => new Document(['$id' => 'project', 'auths' => ['mockNumbers' => [['phone' => self::PHONE, 'otp' => '123456']]]]),
            'platform' => [],
            'dbForProject' => $database,
            'locale' => $this->createStub(Locale::class),
            'queueForEvents' => $this->createStub(Event::class),
            'plan' => [],
            'authorization' => new Authorization(),
            'apiKey' => null,
            'auditContext' => $this->createStub(Audit::class),
        ];
        $email = ['email' => self::EMAIL, 'phrase' => false, 'publisherForMails' => $mails, 'proofForPassword' => new Password()];

        try {
            match ($route) {
                'email' => (new EmailToken())->action(...$arguments, ...$email, proofForCode: new Code()),
                'magic-url' => (new MagicURLToken())->action(...$arguments, ...$email, url: ''),
                'phone' => (new PhoneToken())->action(...$arguments, phone: self::PHONE, publisherForMessaging: $messages, usage: new Context(), store: new Store(), proofForCode: new Code()),
            };
        } catch (\RuntimeException $exception) {
            if ($exception !== $stored) {
                throw $exception;
            }
        }
    }
}
