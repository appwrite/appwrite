<?php

declare(strict_types=1);

namespace Utopia\Storage\Tests\Validator;

use PHPUnit\Framework\TestCase;
use Utopia\Storage\Validator\FileExt;

final class FileExtTest extends TestCase
{
    private \Utopia\Storage\Validator\FileExt $object;

    protected function setUp(): void
    {
        $this->object = new FileExt([FileExt::TYPE_GIF, FileExt::TYPE_GZIP, FileExt::TYPE_ZIP]);
    }

    protected function tearDown(): void
    {
    }

    public function testValues(): void
    {
        $this->assertEquals(false, $this->object->isValid(''));
        $this->assertEquals(false, $this->object->isValid(null));
        $this->assertEquals(false, $this->object->isValid(false));
        $this->assertEquals(false, $this->object->isValid('test'));
        $this->assertEquals(false, $this->object->isValid('...test.png'));
        $this->assertEquals(true, $this->object->isValid('.gif'));
        $this->assertEquals(true, $this->object->isValid('x.gif'));
        $this->assertEquals(false, $this->object->isValid('gif'));
        $this->assertEquals(false, $this->object->isValid('file.tar'));
        $this->assertEquals(false, $this->object->isValid('file.tar.g'));
        $this->assertEquals(true, $this->object->isValid('file.tar.gz'));
        $this->assertEquals(true, $this->object->isValid('file.gz'));
        $this->assertEquals(true, $this->object->isValid('file.GIF'));
        $this->assertEquals(true, $this->object->isValid('file.zip'));
        $this->assertEquals(false, $this->object->isValid('file.7zip'));
    }

    public function testAllowedListNormalization(): void
    {
        // Allowed extensions saved with uppercase letters or a leading dot
        // (possible via the API/SDKs) must match uploads the same way the
        // normalized lowercase form does.
        $validator = new FileExt(['PNG', '.jpg', ' .Gif ']);

        $this->assertTrue($validator->isValid('photo.png'));
        $this->assertTrue($validator->isValid('PHOTO.PNG'));
        $this->assertTrue($validator->isValid('photo.jpg'));
        $this->assertTrue($validator->isValid('photo.JPG'));
        $this->assertTrue($validator->isValid('photo.gif'));
        $this->assertFalse($validator->isValid('photo.zip'));
        $this->assertFalse($validator->isValid('photo.png.exe'));
    }

    public function testTar(): void
    {
        $validator = new FileExt([FileExt::TYPE_GZIP, FileExt::TYPE_TAR]);

        $this->assertTrue($validator->isValid('code.tar'));
        $this->assertTrue($validator->isValid('code.tar.gz'));
        $this->assertFalse($validator->isValid('code.zip'));
    }
}
