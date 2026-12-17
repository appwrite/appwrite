<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\S3\Requests;

use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Platform\Modules\S3\Requests\DeleteObjects;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class DeleteObjectsTest extends TestCase
{
    public function testParsesStandardDeleteBodyAndIgnoresExtraObjectFields(): void
    {
        $body = '<?xml version="1.0" encoding="UTF-8"?>'
            . '<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<Object><Key>docs/readme.txt</Key><VersionId>null</VersionId><ETag>"abc"</ETag></Object>'
            . '<Object><Key>photos/2026/a.png</Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => ['docs/readme.txt', 'photos/2026/a.png'],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testDecodesXmlEntitiesIncludingAposAndNumericReferences(): void
    {
        $body = '<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<Object><Key>user&apos;s-report.pdf</Key></Object>'
            . '<Object><Key>a&amp;b&lt;c&gt;&quot;d&quot;&#39;e&#x27;.txt</Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => ["user's-report.pdf", 'a&b<c>"d"\'e\'.txt'],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testPreservesLeadingAndTrailingWhitespaceInKeys(): void
    {
        $body = '<Delete>'
            . '<Object><Key> report.pdf</Key></Object>'
            . '<Object><Key>report.pdf </Key></Object>'
            . '<Object><Key>  both  </Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => [' report.pdf', 'report.pdf ', '  both  '],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testParsesNamespacePrefixedElementsAndQuietFlag(): void
    {
        $body = '<s3:Delete xmlns:s3="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<s3:Quiet>true</s3:Quiet>'
            . '<s3:Object><s3:Key>folder/notes.txt</s3:Key></s3:Object>'
            . '</s3:Delete>';

        $this->assertSame([
            'keys' => ['folder/notes.txt'],
            'quiet' => true,
        ], DeleteObjects::parse($body));
    }

    public function testParsesCdataAndIgnoresXmlComments(): void
    {
        $body = '<Delete>'
            . '<!-- <Object><Key>commented-out.txt</Key></Object> -->'
            . '<Object><Key><![CDATA[a&b<c>.txt]]></Key></Object>'
            . '<Quiet> false </Quiet>'
            . '</Delete>';

        $this->assertSame([
            'keys' => ['a&b<c>.txt'],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testEmptyDeleteElementHasNoKeys(): void
    {
        $this->assertSame([
            'keys' => [],
            'quiet' => false,
        ], DeleteObjects::parse('<Delete/>'));

        $this->assertSame([
            'keys' => [],
            'quiet' => true,
        ], DeleteObjects::parse('<Delete><Quiet>TRUE</Quiet></Delete>'));
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function malformedBodies(): \Iterator
    {
        yield 'empty body' => [''];
        yield 'whitespace only' => ["  \n\t "];
        yield 'truncated xml' => ['<Delete><Object><Key>notes.txt'];
        yield 'wrong root element' => ['<CompleteMultipartUpload><Object><Key>notes.txt</Key></Object></CompleteMultipartUpload>'];
        yield 'object missing key' => ['<Delete><Object><VersionId>1</VersionId></Object></Delete>'];
        yield 'empty key' => ['<Delete><Object><Key></Key></Object></Delete>'];
        yield 'duplicate key in object' => ['<Delete><Object><Key>a.txt</Key><Key>b.txt</Key></Object></Delete>'];
        yield 'nested element in key' => ['<Delete><Object><Key><Sub>a.txt</Sub></Key></Object></Delete>'];
        yield 'invalid quiet value' => ['<Delete><Quiet>yes</Quiet><Object><Key>a.txt</Key></Object></Delete>'];
        yield 'doctype' => ['<!DOCTYPE Delete [<!ENTITY e "a.txt">]><Delete><Object><Key>&e;</Key></Object></Delete>'];
    }

    #[DataProvider('malformedBodies')]
    public function testRejectsMalformedBodies(string $body): void
    {
        $this->expectException(AppwriteException::class);

        DeleteObjects::parse($body);
    }
}
