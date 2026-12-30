<?php

declare(strict_types=1);

namespace Tests\Unit\Network\Validators;

use Appwrite\Network\Validator\RequestId;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class RequestIdTest extends TestCase
{
    /**
     * @return \Iterator<string, array{mixed, bool}>
     */
    public static function values(): \Iterator
    {
        yield 'uuid' => ['0b6f3c2e-8a1d-4f6b-9c3e-2d7a5b8e1f40', true];
        yield 'every allowed symbol' => ['req.id_01:ab-CD', true];
        yield 'shortest' => ['abcdefgh', true];
        yield 'longest' => [\str_repeat('a', 128), true];
        yield 'too short' => ['abcdefg', false];
        yield 'too long' => [\str_repeat('a', 129), false];
        yield 'space' => ['abcd efgh', false];
        yield 'newline' => ["abcdefgh\n", false];
        yield 'slash' => ['abcd/efgh', false];
        yield 'non-ascii letter' => ['abcdéfgh', false];
        yield 'empty' => ['', false];
        yield 'not a string' => [12345678, false];
    }

    #[DataProvider('values')]
    public function testIsValid(mixed $value, bool $expected): void
    {
        $this->assertSame($expected, (new RequestId())->isValid($value));
    }
}
