<?php

declare(strict_types=1);

namespace Utopia\Auth\Tests\Proofs;

use PHPUnit\Framework\Attributes\RequiresPhpExtension;
use PHPUnit\Framework\TestCase;
use Utopia\Auth\OAuth2\Prompts;
use Utopia\Auth\Proofs\Phrase;

#[RequiresPhpExtension('utopia')]
final class PhraseTest extends TestCase
{
    private Phrase $phrase;

    protected function setUp(): void
    {
        $this->phrase = new Phrase();
    }

    public function testPhraseUsesItsOwnWordLists(): void
    {
        $class = new \ReflectionClass(Phrase::class);
        self::assertSame(new \ReflectionClass(Prompts::class)->isInternal(), $class->isInternal());
        $adjectives = $class->getProperty('adjectives');
        $nouns = $class->getProperty('nouns');
        $copy = clone $this->phrase;
        $adjectives->setValue($copy, ['Brave']);
        $nouns->setValue($copy, ['ice cream']);
        self::assertSame('Brave ice cream', $copy->generate());
        self::assertSame($adjectives->getDefaultValue(), $adjectives->getValue($this->phrase));
        self::assertSame($nouns->getDefaultValue(), $nouns->getValue($this->phrase));
    }

    public function testGenerate(): void
    {
        $proof = $this->phrase->generate();

        $this->assertNotEmpty($proof);
        $this->assertStringContainsString(' ', $proof); // Should contain spaces between words
        $this->assertMatchesRegularExpression('/^[a-zA-Z\s-]+$/', $proof); // Letters, spaces, and hyphens (e.g. "Quick-witted")
    }

    public function testHash(): void
    {
        $proof = $this->phrase->generate();
        $hash = $this->phrase->hash($proof);

        $this->assertNotEmpty($hash);
        $this->assertStringStartsWith('$argon2id$', $hash);
    }

    public function testVerify(): void
    {
        $proof = $this->phrase->generate();
        $hash = $this->phrase->hash($proof);

        $this->assertTrue($this->phrase->verify($proof, $hash));
        $this->assertFalse($this->phrase->verify('wrong phrase here', $hash));
    }
}
