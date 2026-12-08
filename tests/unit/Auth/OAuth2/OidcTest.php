<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\OAuth2;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class OidcTest extends TestCase
{
    /**
     * @return \Iterator<string, array{array<string, mixed>, bool}>
     */
    public static function userinfos(): \Iterator
    {
        yield 'verified' => [['email_verified' => true], true];
        yield 'verified as a string' => [['email_verified' => 'true'], true];
        yield 'verified as an upper-case string' => [['email_verified' => 'TRUE'], true];
        yield 'unverified' => [['email_verified' => false], false];
        // Cognito and others send the claim as a string, which PHP casts to true
        yield 'unverified as a string' => [['email_verified' => 'false'], false];
        yield 'unverified as an upper-case string' => [['email_verified' => 'False'], false];
        yield 'one' => [['email_verified' => 1], false];
        yield 'any other string' => [['email_verified' => 'yes'], false];
        yield 'missing' => [[], false];
    }

    /**
     * @param array<string, mixed> $userinfo
     */
    #[DataProvider('userinfos')]
    public function testEmailIsVerifiedOnlyWhenTheClaimIsTrue(array $userinfo, bool $expected): void
    {
        $oidc = new FakeOidc(['sub' => 'user-1', 'email' => 'victim@example.com', ...$userinfo]);

        $this->assertSame($expected, $oidc->isEmailVerified('access-token'));
    }
}
