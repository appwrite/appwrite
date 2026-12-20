<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use Utopia\Video\DRM\ClearKey;
use Utopia\Video\Exception\Input;
use Utopia\Video\Key;
use Utopia\Video\Policy;
use Utopia\Video\Protection;

final class ClearKeyTest extends Providers
{
    private const string KID = '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e';

    private const string VALUE = '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c';

    protected function provider(): \Utopia\Video\DRM\ClearKey
    {
        return new ClearKey();
    }

    private function key(): Key
    {
        return new Key(self::KID, self::VALUE);
    }

    /**
     * @return array<string, mixed>
     */
    private function answer(string $challenge, ?Policy $policy = null): array
    {
        $answer = \json_decode((new ClearKey())->license(Protection::CLEARKEY, $challenge, $this->protection(key: $this->key()), $policy), true);
        $this->assertIsArray($answer);

        /** @var array<string, mixed> $answer */
        return $answer;
    }

    public function testAnswersWithTheKeyAsAJsonWebKey(): void
    {
        $answer = $this->answer('{"kids":["nzwaDlt9TCqObw0bKjxNXg"],"type":"temporary"}');

        $this->assertSame([[
            'kty' => 'oct',
            'kid' => 'nzwaDlt9TCqObw0bKjxNXg',
            'k' => 'ay-OTBqdfj9bDC1Ob4obPA',
        ]], $answer['keys']);
        $this->assertSame('temporary', $answer['type']);
    }

    public function testAcceptsAKeyIdWrittenWithPadding(): void
    {
        $answer = $this->answer('{"kids":["nzwaDlt9TCqObw0bKjxNXg=="]}');

        $this->assertIsArray($answer['keys']);
        $this->assertCount(1, $answer['keys']);
    }

    public function testRefusesARequestForAnotherKey(): void
    {
        $this->expectException(Input::class);

        $this->answer('{"kids":["AAAAAAAAAAAAAAAAAAAAAA"]}');
    }

    public function testRefusesARequestThatIsNotJson(): void
    {
        $this->expectException(Input::class);

        $this->answer('<challenge/>');
    }

    public function testKeepsALicenceOnlyWhenThePolicyAllowsIt(): void
    {
        $request = '{"kids":["nzwaDlt9TCqObw0bKjxNXg"],"type":"persistent-license"}';

        $this->assertSame('temporary', $this->answer($request)['type']);
        $this->assertSame('persistent-license', $this->answer($request, new Policy(persistent: true))['type']);
    }

    public function testNeverCallsAServer(): void
    {
        $transport = new FakeTransport();
        $provider = new ClearKey();
        $provider->setTransport($transport);

        $provider->license(Protection::CLEARKEY, '{"kids":["nzwaDlt9TCqObw0bKjxNXg"]}', $this->protection(key: $this->key()));

        $this->assertSame([], $transport->sent);
    }
}
