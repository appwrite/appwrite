<?php

declare(strict_types=1);

namespace Tests\Unit\Auth\MFA\Challenge;

use Appwrite\Auth\MFA\Challenge\TOTP;
use Appwrite\Auth\MFA\Type;
use OTPHP\TOTP as TOTPLibrary;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class TOTPTest extends TestCase
{
    public function testVerifiedAuthenticatorPassesTheChallenge(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $user = $this->user($secret, verified: true);

        $this->assertTrue(TOTP::verify($user, $this->code($secret)));
        $this->assertTrue(TOTP::challenge($this->challenge(), $user, $this->code($secret)));
    }

    public function testUnverifiedAuthenticatorFailsTheChallenge(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $user = $this->user($secret, verified: false);

        $this->assertFalse(TOTP::verify($user, $this->code($secret)));
        $this->assertFalse(TOTP::challenge($this->challenge(), $user, $this->code($secret)));
    }

    public function testMissingAuthenticatorFailsTheChallenge(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $user = new Document(['authenticators' => []]);

        $this->assertFalse(TOTP::verify($user, $this->code($secret)));
    }

    public function testWrongCodeFailsTheChallenge(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $user = $this->user($secret, verified: true);

        $this->assertFalse(TOTP::verify($user, '000000'));
    }

    public function testSpentStepCannotBeRedeemedAgain(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $instance = TOTPLibrary::create($secret);
        $step = \intdiv(\time() - $instance->getEpoch(), $instance->getPeriod());

        $user = $this->user($secret, verified: true, step: $step);

        $this->assertFalse(TOTP::verify($user, $this->code($secret)));
    }

    public function testStepOfTheCurrentCode(): void
    {
        $secret = (new Type\TOTP())->getSecret();
        $instance = TOTPLibrary::create($secret);
        $authenticator = $this->authenticator($secret, verified: true);

        $this->assertSame(
            \intdiv(\time() - $instance->getEpoch(), $instance->getPeriod()),
            TOTP::step($authenticator, $this->code($secret))
        );
        $this->assertNull(TOTP::step($authenticator, '000000'));
    }

    private function code(string $secret): string
    {
        return TOTPLibrary::create($secret)->at(\time());
    }

    private function challenge(): Document
    {
        return new Document(['type' => Type::TOTP]);
    }

    private function user(string $secret, bool $verified, ?int $step = null): Document
    {
        return new Document(['authenticators' => [$this->authenticator($secret, $verified, $step)]]);
    }

    private function authenticator(string $secret, bool $verified, ?int $step = null): Document
    {
        $data = ['secret' => $secret];

        if ($step !== null) {
            $data['step'] = $step;
        }

        return new Document([
            '$id' => 'authenticator',
            'type' => Type::TOTP,
            'verified' => $verified,
            'data' => $data,
        ]);
    }
}
