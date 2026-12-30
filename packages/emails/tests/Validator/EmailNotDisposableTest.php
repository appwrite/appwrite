<?php

namespace Utopia\Emails\Tests\Validator;

use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;
use Utopia\Emails\Validator\EmailNotDisposable;

#[RequiresPhpExtension('utopia')]
class EmailNotDisposableTest extends TestCase
{
    public function test_valid_non_disposable_email(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(true, $validator->isValid('test@company.org'));
        $this->assertSame(true, $validator->isValid('user@gmail.com'));
        $this->assertSame(true, $validator->isValid('user@yahoo.com'));
        $this->assertSame(true, $validator->isValid('user@company.com'));
        $this->assertSame(true, $validator->isValid('user@business.org'));
    }

    public function test_invalid_disposable_email(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(false, $validator->isValid('user@10minutemail.com'));
        $this->assertSame(false, $validator->isValid('user@tempmail.org'));
        $this->assertSame(false, $validator->isValid('user@guerrillamail.com'));
        $this->assertSame(false, $validator->isValid('user@mailinator.com'));
        $this->assertSame(false, $validator->isValid('user@yopmail.com'));
        $this->assertSame(false, $validator->isValid('user@temp-mail.org'));
        $this->assertSame(false, $validator->isValid('user@throwaway.email'));
        $this->assertSame(false, $validator->isValid('user@getnada.com'));
        $this->assertSame(false, $validator->isValid('user@maildrop.cc'));
        $this->assertSame(false, $validator->isValid('user@sharklasers.com'));
        $this->assertSame(false, $validator->isValid('user@test.com'));
        $this->assertSame(false, $validator->isValid('user@cloudbytz.io'));
        $this->assertSame(false, $validator->isValid('user@mitsibishi.com'));
        $this->assertSame(false, $validator->isValid('user@celebgp.com'));
        $this->assertSame(false, $validator->isValid('user@ripelane.com'));
        // company.org is not disposable
        $this->assertSame(true, $validator->isValid('user@company.org'));
        $this->assertSame(true, $validator->isValid('user@business.org'));
        $this->assertSame(true, $validator->isValid('user@enterprise.net'));
    }

    public function test_subdomain_of_disposable_provider(): void
    {
        $validator = new EmailNotDisposable();

        // Providers hand out a fresh subdomain per mailbox; only the registrable domain is listed.
        $this->assertSame(false, $validator->isValid('carney33155d@6s.lucktaro.com'));
        $this->assertSame(false, $validator->isValid('user@a.b.mailinator.com'));
        $this->assertSame(false, $validator->isValid('quintina354f07@4k.rushvera.com'));
    }

    public function test_mailboxes_appwrite_hands_out(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(false, $validator->isValid('user@appwrite.email'));
        $this->assertSame(false, $validator->isValid('user@label.appwrite.email'));
        $this->assertSame(false, $validator->isValid('user@label.staging.appwrite.email'));
        // Staff addresses are ordinary ones.
        $this->assertSame(true, $validator->isValid('user@appwrite.io'));
    }

    public function test_domains_on_the_shared_disposable_mail_host(): void
    {
        $validator = new EmailNotDisposable();

        // Same MX host (95.216.182.84) as lucktaro.com and kashre.com, used for console signups from 2026-08-31 to 2026-11-02.
        foreach (['arcadehearth.com', 'auroracovia.com', 'guidemaxima.com', 'imagesthere.com', 'inovel26.com', 'nexushint.com', 'pointnexus.org', 'rainsase.com', 'roomsranked.com'] as $domain) {
            $this->assertSame(false, $validator->isValid("user@0pg.{$domain}"), $domain);
        }
    }

    public function test_site_on_listed_public_suffix(): void
    {
        $validator = new EmailNotDisposable();

        // it.com is listed and is also a public suffix, so it does not speak for the sites registered under it.
        $this->assertSame(false, $validator->isValid('user@it.com'));
        $this->assertSame(true, $validator->isValid('user@acme.it.com'));
    }

    public function test_invalid_email_format(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(false, $validator->isValid(''));
        $this->assertSame(false, $validator->isValid('invalid-email'));
        $this->assertSame(false, $validator->isValid('user@example@com'));
        $this->assertSame(false, $validator->isValid('@example.com'));
        $this->assertSame(false, $validator->isValid('user@'));
    }

    public function test_non_string_input(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(false, $validator->isValid(null));
        $this->assertSame(false, $validator->isValid(123));
        $this->assertSame(false, $validator->isValid([]));
        $this->assertSame(false, $validator->isValid(new \stdClass()));
        $this->assertSame(false, $validator->isValid(true));
        $this->assertSame(false, $validator->isValid(false));
    }

    public function test_validatordescription(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame('Value must be a valid email address that is not from a disposable email service', $validator->getDescription());
    }

    public function test_validatortype(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame('string', $validator->getType());
    }

    public function test_validator_is_array(): void
    {
        $validator = new EmailNotDisposable();

        $this->assertSame(false, $validator->isArray());
    }
}
