<?php

declare(strict_types=1);

namespace Tests\Unit\Encryption;

use Appwrite\Encryption\Withheld;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Cache\Codec;
use Utopia\Cache\Codec\Compat;
use Utopia\Cache\Codec\Igbinary;
use Utopia\Cache\Codec\MessagePack;
use Utopia\Database\Document;

final class WithheldTest extends TestCase
{
    /**
     * The document cache writers in use: igbinary (app/init/registers.php) and MessagePack (Cloud's
     * _APP_CACHE_CODEC). A cache hit is not decoded again, so a writer that loses the object, as JSON
     * does, turns a withheld value into [] and the next write-back erases the stored ciphertext.
     */
    public static function writers(): \Iterator
    {
        yield 'igbinary' => [fn () => new Igbinary()];
        yield 'msgpack' => [fn () => new MessagePack()];
    }

    /**
     * @param \Closure(): Codec $writer
     */
    #[DataProvider('writers')]
    public function testACachedDocumentKeepsAWithheldValueAsStored(\Closure $writer): void
    {
        $stored = '{"data":"c2VjcmV0","iv":"00","tag":"00","key":"42:1"}';
        $codec = new Compat($writer());
        $document = new Document(['$id' => 'hook', 'name' => 'Hook', 'httpPass' => new Withheld($stored)]);

        $cached = $codec->decode($codec->encode($document->getArrayCopy()));

        $this->assertInstanceOf(Withheld::class, $cached['httpPass']);
        $this->assertSame($stored, $cached['httpPass']->getStored());
        $this->assertSame('Hook', $cached['name']);
    }
}
