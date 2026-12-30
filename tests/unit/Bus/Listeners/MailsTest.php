<?php

declare(strict_types=1);

namespace Tests\Unit\Bus\Listeners;

use Appwrite\Bus\Events\SessionCreated;
use Appwrite\Bus\Listeners\Mails;
use Appwrite\Encryption\Envelope;
use Appwrite\Event\Publisher\Mail as MailPublisher;
use PHPUnit\Framework\TestCase;
use Tests\Unit\Event\MockPublisher;
use Utopia\Database\Database;
use Utopia\Locale\Locale;
use Utopia\Queue\Queue;

require_once __DIR__ . '/../../../../app/init.php';

final class MailsTest extends TestCase
{
    private string|false $key;

    protected function setUp(): void
    {
        $this->key = \getenv('_APP_OPENSSL_KEY_V1');
        \putenv('_APP_OPENSSL_KEY_V1=server-key');
    }

    protected function tearDown(): void
    {
        \putenv($this->key === false ? '_APP_OPENSSL_KEY_V1' : '_APP_OPENSSL_KEY_V1=' . $this->key);
    }

    public function testEmptyCustomTemplateFieldsFallBackToProjectSmtp(): void
    {
        $publisher = new MockPublisher();
        $publisherForMails = new MailPublisher($publisher, new Queue('mails'));

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('count')->willReturn(2);

        (new Mails())->handle(
            event: new SessionCreated(
                user: [
                    '$id' => 'user-1',
                    'email' => 'ada@example.test',
                    'name' => 'Ada',
                ],
                project: [
                    '$id' => 'project-1',
                    'name' => 'Acme',
                    'auths' => ['sessionAlerts' => true],
                    'smtp' => [
                        'enabled' => true,
                        'host' => 'smtp.acme.test',
                        'port' => 587,
                        'username' => 'user',
                        'password' => 'pass',
                        'secure' => 'tls',
                        'senderEmail' => 'auth@acme.test',
                        'senderName' => 'Acme Auth',
                        'replyToEmail' => 'reply@acme.test',
                        'replyToName' => 'Acme Support',
                    ],
                    'templates' => [
                        'email.sessionAlert-en' => [
                            'subject' => 'Custom Alert',
                            'message' => '<p>New sign in</p>',
                            'senderEmail' => '',
                            'senderName' => '',
                            'replyToEmail' => '',
                            'replyToName' => '',
                        ],
                    ],
                ],
                session: [
                    'provider' => 'email',
                    'factors' => ['password'],
                    'clientName' => 'Chrome',
                    'ip' => '203.0.113.10',
                    'countryCode' => 'US',
                ],
                locale: 'en',
            ),
            publisherForMails: $publisherForMails,
            locale: new Locale('en'),
            platform: ['platformName' => 'Appwrite'],
            dbForProject: $dbForProject,
        );

        $events = $publisher->getEvents('mails');
        $this->assertCount(1, $events);
        $smtp = \json_decode((string) Envelope::open($events[0]['sealed']), true)['smtp'];
        $this->assertSame('auth@acme.test', $smtp['senderEmail']);
        $this->assertSame('Acme Auth', $smtp['senderName']);
        $this->assertSame('reply@acme.test', $smtp['replyToEmail']);
        $this->assertSame('Acme Support', $smtp['replyToName']);
    }

    public function testEmptyCustomTemplateAndProjectSmtpSenderFallBackToSystemDefault(): void
    {
        $publisher = new MockPublisher();
        $publisherForMails = new MailPublisher($publisher, new Queue('mails'));

        $dbForProject = $this->createStub(Database::class);
        $dbForProject->method('count')->willReturn(2);

        (new Mails())->handle(
            event: new SessionCreated(
                user: [
                    '$id' => 'user-2',
                    'email' => 'grace@example.test',
                    'name' => 'Grace',
                ],
                project: [
                    '$id' => 'project-2',
                    'name' => 'Beta',
                    'auths' => ['sessionAlerts' => true],
                    'smtp' => [
                        'enabled' => true,
                        'host' => 'smtp.beta.test',
                        'port' => 587,
                        'senderEmail' => '',
                        'senderName' => '',
                    ],
                    'templates' => [
                        'email.sessionAlert-en' => [
                            'subject' => 'Alert',
                            'message' => '<p>Login</p>',
                            'senderEmail' => '',
                            'senderName' => '',
                        ],
                    ],
                ],
                session: [
                    'provider' => 'email',
                    'factors' => ['password'],
                    'clientName' => 'Firefox',
                    'ip' => '203.0.113.11',
                    'countryCode' => 'US',
                ],
                locale: 'en',
            ),
            publisherForMails: $publisherForMails,
            locale: new Locale('en'),
            platform: ['platformName' => 'Appwrite'],
            dbForProject: $dbForProject,
        );

        $events = $publisher->getEvents('mails');
        $this->assertCount(1, $events);
        $smtp = \json_decode((string) Envelope::open($events[0]['sealed']), true)['smtp'];
        $this->assertNotSame('', $smtp['senderEmail']);
        $this->assertNotSame('', $smtp['senderName']);
    }
}
