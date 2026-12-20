<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Video\Exception\Input;
use Utopia\Video\Key;

final class KeyTest extends TestCase
{
    private const string KID = '9f3c1a0e5b7d4c2a8e6f0d1b2a3c4d5e';

    private const string VALUE = '6b2f8e4c1a9d7e3f5b0c2d4e6f8a1b3c';

    public function testKeepsWhatItIsGivenInLowercase(): void
    {
        $key = new Key(\strtoupper(self::KID), \strtoupper(self::VALUE), 'D58CE954203B7C9A9A9D467F59839249');

        $this->assertSame(self::KID, $key->id);
        $this->assertSame(self::VALUE, $key->value());
        $this->assertSame('d58ce954203b7c9a9a9d467f59839249', $key->iv);
    }

    public function testNamesItselfAsAUuidForManifests(): void
    {
        $this->assertSame('9f3c1a0e-5b7d-4c2a-8e6f-0d1b2a3c4d5e', (new Key(self::KID, self::VALUE))->uuid());
    }

    public function testARandomKeyHasAnIvOnlyWhenAskedFor(): void
    {
        $this->assertNull(Key::random()->iv);
        $this->assertSame(32, \strlen((string) Key::random(iv: true)->iv));
    }

    public function testTwoRandomKeysDiffer(): void
    {
        $this->assertNotSame(Key::random()->value(), Key::random()->value());
        $this->assertNotSame(Key::random()->id, Key::random()->id);
    }

    public function testAcceptsAnEightByteIv(): void
    {
        $this->assertSame('0011223344556677', (new Key(self::KID, self::VALUE, '0011223344556677'))->iv);
    }

    public function testADumpNeverShowsTheKey(): void
    {
        $key = new Key(self::KID, self::VALUE);

        $this->assertStringNotContainsString(self::VALUE, \print_r($key, true));

        \ob_start();
        \var_dump($key);
        $dump = (string) \ob_get_clean();

        $this->assertStringNotContainsString(self::VALUE, $dump);
        $this->assertStringContainsString(self::KID, $dump);
    }

    /**
     * @return array<string, array{string, string, ?string}>
     */
    public static function unusable(): array
    {
        return [
            'short id' => ['abcd', self::VALUE, null],
            'id not hex' => [\str_repeat('g', 32), self::VALUE, null],
            'short value' => [self::KID, 'abcd', null],
            'value too long' => [self::KID, self::VALUE.'00', null],
            'odd iv' => [self::KID, self::VALUE, \str_repeat('a', 24)],
            'iv not hex' => [self::KID, self::VALUE, \str_repeat('z', 32)],
        ];
    }

    #[DataProvider('unusable')]
    public function testRefusesAnythingButTheRightAmountOfHex(string $id, string $value, ?string $iv): void
    {
        $this->expectException(Input::class);

        new Key($id, $value, $iv);
    }
}
