<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Database\Validator;

use Appwrite\Utopia\Database\Validator\ProjectId;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class ProjectIdTest extends TestCase
{
    protected ?ProjectId $object = null;

    public function setUp(): void
    {
        $this->object = new ProjectId();
    }

    public function tearDown(): void
    {
    }

    public static function provideTest(): \Iterator
    {
        yield 'unique()' => ['unique()', true];
        yield 'dashes' => ['as12-df34', true];
        yield '36 chars' => [\str_repeat('a', 36), true];
        yield 'uppercase' => ['ABC', false];
        yield 'underscore' => ['under_score', false];
        yield 'leading dash' => ['-dash', false];
        yield 'too long' => [\str_repeat('a', 37), false];
    }

    #[DataProvider('provideTest')]
    public function testValues(string $input, bool $expected): void
    {
        $this->assertSame($this->object->isValid($input), $expected);
    }

    public function testRejectsNonStrings(): void
    {
        $this->assertFalse($this->object->isValid(true));
        $this->assertFalse($this->object->isValid(1));
        $this->assertFalse($this->object->isValid(null));
    }

    public function testCustomMaxLength(): void
    {
        // Test with MongoDB max length (255)
        $validator = new ProjectId(255);
        $this->assertTrue($validator->isValid(\str_repeat('a', 255)));
        $this->assertFalse($validator->isValid(\str_repeat('a', 256)));

        // Test with smaller custom length
        $validator = new ProjectId(10);
        $this->assertTrue($validator->isValid(\str_repeat('a', 10)));
        $this->assertFalse($validator->isValid(\str_repeat('a', 11)));

        // Verify description updates
        $this->assertStringContainsString('10 chars', $validator->getDescription());
    }
}
