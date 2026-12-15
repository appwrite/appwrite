<?php

declare(strict_types=1);

namespace Utopia\Domains\Tests\Registrar\Adapter;

use PHPUnit\Framework\TestCase;
use Utopia\Domains\Registrar\Adapter\NameCom;

/**
 * Runs against a fake transport and never reaches Name.com.
 */
final class NameComTest extends TestCase
{
    public function testGetUnverifiedContacts(): void
    {
        $client = new Client(json_encode([
            'unverifiedContacts' => [
                [
                    'verificationId' => 4815162342,
                    'createDate' => '2026-11-30T20:34:27Z',
                    'verifyBy' => '2026-12-15T20:34:27Z',
                    'email' => 'owner@example.com',
                    'domains' => ['example.dev', 'example.app'],
                ],
                ['email' => 'no-record@example.com', 'domains' => ['skipped.dev']],
            ],
            'lastPage' => 1,
        ], JSON_THROW_ON_ERROR));

        $verifications = new NameCom('user', 'token', 'api.name.com', $client)->getUnverifiedContacts();

        $this->assertSame('GET', $client->last()->getMethod());
        $this->assertSame('/core/v1/contacts/unverified', $client->last()->getUri()->getPath());
        $this->assertCount(1, $verifications);
        $this->assertSame('4815162342', $verifications[0]->id);
        $this->assertSame('owner@example.com', $verifications[0]->email);
        $this->assertSame(['example.dev', 'example.app'], $verifications[0]->domains);
        $this->assertSame('2026-12-15T20:34:27+00:00', $verifications[0]->verifyBy?->format(DATE_ATOM));
    }

    public function testGetDomainLocks(): void
    {
        $client = new Client('{"domainName":"example.dev","nameservers":["ns1.example.com"],"locks":["clientTransferProhibited","VerificationHold"]}');

        $domain = new NameCom('user', 'token', 'api.name.com', $client)->getDomain('example.dev');

        $this->assertSame(['clientTransferProhibited', 'VerificationHold'], $domain->locks);
    }

    public function testResendVerification(): void
    {
        $client = new Client('{"sent":true,"verificationId":4815162342,"nextEligibleAt":"2026-12-15T12:15:00Z"}');

        $sent = new NameCom('user', 'token', 'api.name.com', $client)->resendVerification('4815162342');

        $this->assertTrue($sent);
        $this->assertSame('POST', $client->last()->getMethod());
        $this->assertSame('/core/v1/contacts/verify/4815162342:resend', $client->last()->getUri()->getPath());
        $this->assertSame('{}', (string) $client->last()->getBody());
    }
}
