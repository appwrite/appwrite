<?php

declare(strict_types=1);

namespace Utopia\Domains\Tests\Registrar\Adapter;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\RequestInterface;
use Utopia\Domains\Exception;
use Utopia\Domains\Registrar\Adapter\NameCom;
use Utopia\Domains\Registrar\Contact;
use Utopia\Domains\Registrar\DelegationSigner;
use Utopia\Domains\Registrar\Exception\InvalidContactException;
use Utopia\Domains\Registrar\UpdateDetails;

final class NameComTest extends TestCase
{
    /** @return iterable<string, array{string}> */
    public static function unconfirmedUpdates(): iterable
    {
        yield 'opposite privacy' => ['{"domainName":"example.org","privacyEnabled":true}'];
        yield 'different domain' => ['{"domainName":"other.org","privacyEnabled":false}'];
        yield 'missing privacy' => ['{"domainName":"example.org"}'];
    }

    #[DataProvider('unconfirmedUpdates')]
    public function testUnconfirmedPrivacyIsNeverReportedAsSuccess(string $reply): void
    {
        $client = new Client($reply);
        $adapter = new NameCom('test', 'test', client: $client);
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Missing domain update confirmation');
        try {
            $adapter->updateDomain('example.org', new UpdateDetails(privacy: false));
        } finally {
            $this->assertCount(1, $client->requests);
        }
    }

    public function testOnlyRequestedFieldsRequireConfirmation(): void
    {
        $client = new Client('{"domainName":"example.org","privacyEnabled":false}');
        $adapter = new NameCom('test', 'test', client: $client);
        $this->assertTrue($adapter->updateDomain('example.org', new UpdateDetails(privacy: false)));
        $this->assertSame('{"privacyEnabled":false}', (string) $client->last()->getBody());

        $adapter->transfer('example.org', 'auth-code');
        $this->assertSame('{"domainName":"example.org","authCode":"auth-code","privacyEnabled":true}', (string) $client->last()->getBody());

        $adapter->transfer('example.org', 'auth-code', contacts: new Contact('Ada', 'Example', '+431234567', 'ada@example.org', 'Street 1', '', '', 'Wien', 'Wien', 'AT', '1010', ''));
        $contact = '{"firstName":"Ada","lastName":"Example","companyName":"","email":"ada@example.org","phone":"+431234567","address1":"Street 1","address2":"","city":"Wien","state":"Wien","zip":"1010","country":"AT"}';
        $this->assertSame(
            '{"domainName":"example.org","authCode":"auth-code","privacyEnabled":true,"contacts":{"registrant":' . $contact . ',"admin":' . $contact . ',"tech":' . $contact . ',"billing":' . $contact . '}}',
            (string) $client->last()->getBody()
        );

        $austrian = new Contact('Ada', 'Example', '+431234567', 'ada@example.org', 'Street 1', '', '', 'Wien', 'Wien', 'at', '1010', '');
        $adapter->transfer('example.eu', 'auth-code', contacts: $austrian);
        $sent = \count($client->requests);
        $american = clone $austrian;
        $american->country = 'US';
        foreach ([[], $american, ['admin' => $austrian, 'registrant' => $american]] as $contacts) {
            try {
                $adapter->transfer('example.EU', 'auth-code', contacts: $contacts);
                $this->fail('A .eu transfer went out for a registrant outside the eligible countries');
            } catch (InvalidContactException) {
                $this->assertCount($sent, $client->requests);
            }
        }

        $client = new Client('{"dnssec":[{"domainName":"example.org","keyTag":1,"algorithm":13,"digestType":2,"digest":"ab12"},{"domainName":"example.org","keyTag":2,"algorithm":8,"digestType":2,"digest":"CD34"}]}');
        $adapter = new NameCom('test', 'test', client: $client);
        $signer = new DelegationSigner(keyTag: 1, algorithm: 13, digestType: 2, digest: 'ab12');
        $this->assertEquals([$signer, new DelegationSigner(2, 8, 2, 'CD34')], $adapter->getDelegationSigners('example.org'));

        $adapter->addDelegationSigner('example.org', $signer);
        $this->assertSame('POST /core/v1/domains/example.org/dnssec', "{$client->last()->getMethod()} {$client->last()->getUri()->getPath()}");
        $this->assertSame('{"keyTag":1,"algorithm":13,"digestType":2,"digest":"AB12"}', (string) $client->last()->getBody());

        $client = new Client('{"dnssec":[{"domainName":"example.org","keyTag":1,"algorithm":13,"digestType":2,"digest":"AB12"},{"domainName":"example.org","keyTag":2,"algorithm":8,"digestType":2,"digest":"CD34"}]}');
        new NameCom('test', 'test', client: $client)->removeDnssec('example.org');
        $this->assertSame([
            'GET /core/v1/domains/example.org/dnssec',
            'DELETE /core/v1/domains/example.org/dnssec/AB12',
            'DELETE /core/v1/domains/example.org/dnssec/CD34',
        ], array_map(fn (RequestInterface $request): string => "{$request->getMethod()} {$request->getUri()->getPath()}", $client->requests));
    }

    public function testBothRequestedSettingsMustMatch(): void
    {
        $client = new Client('{"domainName":"example.org","privacyEnabled":true,"autorenewEnabled":false}');
        $adapter = new NameCom('test', 'test', client: $client);
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Missing domain update confirmation');
        $adapter->updateDomain('example.org', new UpdateDetails(autoRenew: true, privacy: true));
    }

    public function testMissingResendConfirmationIsDistinctFromRefusal(): void
    {
        $client = new Client('{"sent":false}');
        $this->assertFalse(new NameCom('test', 'test', client: $client)->resendVerification('1'));

        $client = new Client('{}');
        $this->expectException(Exception::class);
        $this->expectExceptionMessage('Missing verification confirmation');
        new NameCom('test', 'test', client: $client)->resendVerification('1');
    }
}
