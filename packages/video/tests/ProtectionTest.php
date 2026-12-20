<?php

declare(strict_types=1);

namespace Utopia\Video\Tests;

use PHPUnit\Framework\TestCase;
use Utopia\Video\Exception\Input;
use Utopia\Video\Key;
use Utopia\Video\Output;
use Utopia\Video\Protection;

final class ProtectionTest extends TestCase
{
    public function testSignalsEverySystemThatCanPlayTheScheme(): void
    {
        $this->assertSame(
            [Protection::WIDEVINE, Protection::PLAYREADY, Protection::CLEARKEY],
            (new Protection(Protection::CENC, Key::random()))->systems,
        );
        $this->assertSame(
            [Protection::WIDEVINE, Protection::PLAYREADY, Protection::FAIRPLAY, Protection::CLEARKEY],
            (new Protection(Protection::CBCS, Key::random(iv: true)))->systems,
        );
    }

    public function testSignalsOnlyTheSystemsItIsGiven(): void
    {
        $protection = new Protection(Protection::CBCS, Key::random(iv: true), [Protection::FAIRPLAY, Protection::FAIRPLAY]);

        $this->assertSame([Protection::FAIRPLAY], $protection->systems);
    }

    public function testRefusesAnUnknownScheme(): void
    {
        $this->expectException(Input::class);

        new Protection('cbc1', Key::random());
    }

    public function testRefusesCbcsWithoutAnIv(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('needs an IV');

        new Protection(Protection::CBCS, Key::random());
    }

    public function testRefusesFairPlayForCenc(): void
    {
        $this->expectException(Input::class);
        $this->expectExceptionMessage('"fairplay" cannot play cenc');

        new Protection(Protection::CENC, Key::random(), [Protection::FAIRPLAY]);
    }

    public function testRefusesASystemItDoesNotKnow(): void
    {
        $this->expectException(Input::class);

        new Protection(Protection::CENC, Key::random(), ['marlin']);
    }

    public function testRefusesSignallingNothing(): void
    {
        $this->expectException(Input::class);

        new Protection(Protection::CENC, Key::random(), []);
    }

    public function testCmafTakesTheSchemeFairPlayCanPlay(): void
    {
        $this->assertSame(Protection::CBCS, Protection::scheme(Output::CMAF));
        $this->assertSame(Protection::CENC, Protection::scheme(Output::DASH));
    }

    public function testNamesASystemFromItsId(): void
    {
        $this->assertSame(Protection::WIDEVINE, Protection::system('EDEF8BA9-79D6-4ACE-A3C8-27DCD51D21ED'));
        $this->assertSame(Protection::CLEARKEY, Protection::system('1077efec-c0b2-4d02-ace3-3c1e52e2fb4b'));
        $this->assertNull(Protection::system('5e629af5-38da-4063-8977-97ffbd9902d4'));
    }
}
