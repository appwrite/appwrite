<?php

declare(strict_types=1);

namespace Utopia\DNS\Tests\E2E\Validator;

use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;
use Utopia\DNS\Message\Record;
use Utopia\DNS\Validator\DNS;

/**
 * DNS Validator Tests
 *
 * CNAME, A and AAAA tests query public DNS for records on appwrite.org.
 * CAA tests query the fixture server in tests/resources/server.php.
 */
final class DNSTest extends TestCase
{
    public const string SERVER = '127.0.0.1';
    public const int PORT = 5300;

    public function setUp(): void
    {
    }

    public function tearDown(): void
    {
    }

    public function testCNAME(): void
    {
        $validator = new DNS('appwrite.io', Record::TYPE_CNAME);

        $this->assertFalse($validator->isValid(''));
        $this->assertFalse($validator->isValid(null));
        $this->assertFalse($validator->isValid(false));
        $this->assertTrue($validator->isValid('cname-unit-test.appwrite.org'));
        $this->assertFalse($validator->isValid('test1.appwrite.org'));
    }

    public function testA(): void
    {
        // IPv4 for documentation purposes
        $validator = new DNS('203.0.113.1', Record::TYPE_A);

        $this->assertFalse($validator->isValid(''));
        $this->assertFalse($validator->isValid(null));
        $this->assertFalse($validator->isValid(false));
        $this->assertTrue($validator->isValid('a-unit-test.appwrite.org'));
        $this->assertFalse($validator->isValid('test1.appwrite.org'));
    }

    public function testAAAA(): void
    {
        // IPv6 for documentation purposes
        $validator = new DNS('2001:db8::1', Record::TYPE_AAAA);

        $this->assertFalse($validator->isValid(''));
        $this->assertFalse($validator->isValid(null));
        $this->assertFalse($validator->isValid(false));
        $this->assertTrue($validator->isValid('aaaa-unit-test.appwrite.org'));
        $this->assertFalse($validator->isValid('test1.appwrite.org'));
    }

    /**
     * An apex without CAA records builds a Utopia\Domains\Domain, which only the utopia extension provides.
     */
    #[RequiresPhpExtension('utopia')]
    public function testCAA(): void
    {
        $certainly = new DNS('certainly.com', Record::TYPE_CAA, self::SERVER, self::PORT);
        $letsencrypt = new DNS('letsencrypt.org', Record::TYPE_CAA, self::SERVER, self::PORT);

        // No CAA record succeeds on main domain & subdomains for any issuer
        $this->assertTrue($certainly->isValid('caa.appwrite.io'));
        $this->assertTrue($certainly->isValid('sub.caa.appwrite.io'));
        $this->assertTrue($certainly->isValid('sub.sub.caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('sub.caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('sub.sub.caa.appwrite.io'));

        // Custom flags and tag is allowed, but only for Certainly
        $this->assertTrue($certainly->isValid('certainly-full.caa.appwrite.io'));
        $this->assertFalse($letsencrypt->isValid('certainly-full.caa.appwrite.io'));

        // Custom flags&tag are not allowed if validator includes specific flags&tag
        $certainlyFull = new DNS('0 issue "certainly.com"', Record::TYPE_CAA, self::SERVER, self::PORT);
        $this->assertFalse($certainlyFull->isValid('certainly-full.caa.appwrite.io'));

        // Custom flags&tag still allows if they match exactly
        $certainlyFull = new DNS('128 issuewild "certainly.com;account=123456;validationmethods=dns-01"', Record::TYPE_CAA, self::SERVER, self::PORT);
        $this->assertTrue($certainlyFull->isValid('certainly-full.caa.appwrite.io'));

        // Certainly CAA allows Certainly, but not LetsEncrypt; Same for subdomains
        $this->assertTrue($certainly->isValid('certainly.caa.appwrite.io'));
        $this->assertFalse($letsencrypt->isValid('certainly.caa.appwrite.io'));
        $this->assertTrue($certainly->isValid('sub.certainly.caa.appwrite.io'));
        $this->assertFalse($letsencrypt->isValid('sub.certainly.caa.appwrite.io'));
        $this->assertTrue($certainly->isValid('sub.sub.certainly.caa.appwrite.io'));
        $this->assertFalse($letsencrypt->isValid('sub.sub.certainly.caa.appwrite.io'));

        // LetsEncrypt CAA on subdomain with parent allowing Certainly. Only LetsEncrypt is allowed; Same for subdomains
        $this->assertFalse($certainly->isValid('letsencrypt.certainly.caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('letsencrypt.certainly.caa.appwrite.io'));
        $this->assertFalse($certainly->isValid('sub.letsencrypt.certainly.caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('sub.letsencrypt.certainly.caa.appwrite.io'));
        $this->assertFalse($certainly->isValid('sub.sub.letsencrypt.certainly.caa.appwrite.io'));
        $this->assertTrue($letsencrypt->isValid('sub.sub.letsencrypt.certainly.caa.appwrite.io'));
    }
}
