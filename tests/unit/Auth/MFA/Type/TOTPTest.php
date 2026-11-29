<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\MFA\Type;

use Appwrite\Auth\MFA\Type;
use Appwrite\Auth\MFA\Type\TOTP;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class TOTPTest extends TestCase
{
    public function testVerifiedLookupSkipsAnEnrolmentAwaitingItsFirstCode(): void
    {
        $user = $this->user(verified: false);

        $this->assertSame('authenticator', TOTP::getAuthenticatorFromUser($user)?->getId());
        $this->assertNull(TOTP::getVerifiedAuthenticatorFromUser($user));
    }

    public function testVerifiedLookupReturnsTheVerifiedAuthenticator(): void
    {
        $user = $this->user(verified: true);

        $this->assertSame('authenticator', TOTP::getVerifiedAuthenticatorFromUser($user)?->getId());
    }

    public function testVerifiedLookupIgnoresOtherTypes(): void
    {
        $user = new Document(['authenticators' => [
            new Document(['$id' => 'other', 'type' => 'unknown', 'verified' => true]),
        ]]);

        $this->assertNull(TOTP::getVerifiedAuthenticatorFromUser($user));
    }

    public function testVerifiedLookupPrefersAVerifiedAuthenticatorOverAnEarlierUnverifiedOne(): void
    {
        $user = new Document(['authenticators' => [
            new Document(['$id' => 'unverified', 'type' => Type::TOTP, 'verified' => false]),
            new Document(['$id' => 'verified', 'type' => Type::TOTP, 'verified' => true]),
        ]]);

        $this->assertSame('verified', TOTP::getVerifiedAuthenticatorFromUser($user)?->getId());
    }

    private function user(bool $verified): Document
    {
        return new Document(['authenticators' => [
            new Document(['$id' => 'authenticator', 'type' => Type::TOTP, 'verified' => $verified]),
        ]]);
    }
}
