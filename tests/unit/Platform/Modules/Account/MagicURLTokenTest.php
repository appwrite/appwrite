<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\Account;

use Appwrite\Event\Context\Audit as AuditContext;
use Appwrite\Event\Event;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use Appwrite\Platform\Modules\Account\Http\Account\Tokens\MagicURL\Create;
use Appwrite\Utopia\Database\Documents\User;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use PHPUnit\Framework\Attributes\AllowMockObjectsWithoutExpectations;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Auth\Proofs\Password as ProofsPassword;
use Utopia\Database\Database;
use Utopia\Database\Document;
use Utopia\Database\Validator\Authorization;
use Utopia\Locale\Locale;
use Utopia\Queue\Queue;

#[AllowMockObjectsWithoutExpectations]
final class MagicURLTokenTest extends TestCase
{
    private MagicURLAccountStore $store;

    private Database $dbForProject;

    private string|false $smtp;

    protected function setUp(): void
    {
        $this->smtp = \getenv('_APP_SMTP_HOST');
        \putenv('_APP_SMTP_HOST=smtp.example.com');

        $this->store = new MagicURLAccountStore();
        $this->dbForProject = $this->store->wire($this->createStub(Database::class));
    }

    protected function tearDown(): void
    {
        \putenv($this->smtp === false ? '_APP_SMTP_HOST' : '_APP_SMTP_HOST=' . $this->smtp);
    }

    public function testMagicURLTokenUpgradesTheAnonymousAccount(): void
    {
        $anonymous = $this->anonymousUser();
        $this->store->put('users', new Document($anonymous->getArrayCopy()));

        $this->requestToken('new@example.com', $anonymous);

        $users = $this->store->all('users');
        $this->assertCount(1, $users, 'Upgrading an anonymous account must not create a second account');
        $this->assertSame('new@example.com', $users['anonymous1']->getAttribute('email'), 'The anonymous account must receive the email');

        $tokens = \array_values($this->store->all('tokens'));
        $this->assertCount(1, $tokens);
        $this->assertSame('anonymous1', $tokens[0]->getAttribute('userId'), 'The token must belong to the anonymous account');
    }

    public function testMagicURLTokenCreatesAnAccountForAGuest(): void
    {
        $this->requestToken('guest@example.com', new User());

        $users = $this->store->all('users');
        $this->assertCount(1, $users);
        $created = \reset($users);
        $this->assertSame('guest@example.com', $created->getAttribute('email'));

        $tokens = \array_values($this->store->all('tokens'));
        $this->assertCount(1, $tokens);
        $this->assertSame($created->getId(), $tokens[0]->getAttribute('userId'));
    }

    private function anonymousUser(): User
    {
        return new User([
            '$id' => 'anonymous1',
            '$sequence' => '1',
            '$permissions' => [],
            'email' => null,
            'phone' => null,
            'emailVerification' => false,
            'status' => true,
            'password' => null,
            'passwordUpdate' => null,
            'registration' => '2026-01-01T00:00:00.000+00:00',
            'reset' => false,
            'name' => null,
            'mfa' => false,
            'prefs' => new \stdClass(),
            'search' => 'anonymous1',
        ]);
    }

    private function requestToken(string $email, User $user): void
    {
        $response = $this->createStub(Response::class);
        $response->method('output')->willReturn([]);
        $response->method('setStatusCode')->willReturnSelf();

        $events = $this->createStub(Event::class);
        $events->method('setPayload')->willReturnSelf();

        $locale = $this->createStub(Locale::class);
        $locale->method('getText')->willReturn('');
        $locale->default = 'en';
        $locale->fallback = 'en';

        $project = new Document([
            '$id' => 'project',
            '$sequence' => '1',
            '$createdAt' => '2026-01-01T00:00:00.000+00:00',
            'name' => 'Test project',
            'region' => 'default',
            'auths' => ['limit' => 0],
            'templates' => [],
            'smtp' => [],
        ]);

        // The last argument is the signed-in user; before the fix it is ignored.
        (new Create())->action(
            'unique()',
            $email,
            'https://example.com/auth/magic-url',
            false,
            $this->createStub(Request::class),
            $response,
            $project,
            $this->dbForProject,
            $locale,
            $events,
            new MailPublisher(new MockPublisher(), new Queue('v1-mails')),
            [],
            new ProofsPassword(),
            ['consoleUrl' => 'https://cloud.example.com', 'emailSenderName' => 'Appwrite'],
            new Authorization(),
            null,
            new AuditContext(),
            $user,
        );
    }
}
