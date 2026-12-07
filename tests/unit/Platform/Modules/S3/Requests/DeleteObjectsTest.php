<?php

declare(strict_types=1);

namespace Tests\Unit\Platform\Modules\S3\Requests;

use Appwrite\Extend\Exception as AppwriteException;
use Appwrite\Platform\Modules\S3\Requests\DeleteObjects;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class DeleteObjectsTest extends TestCase
{
    public function testPreservesLeadingAndTrailingWhitespaceInKeys(): void
    {
        $body = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
            . "<Delete>\n"
            . "  <Object>\n    <Key> report.pdf</Key>\n  </Object>\n"
            . "  <Object>\n    <Key>report.pdf </Key>\n  </Object>\n"
            . "  <Object>\n    <Key> </Key>\n  </Object>\n"
            . "  <Object>\n    <Key>dir/ report.pdf</Key>\n  </Object>\n"
            . "</Delete>\n";

        $this->assertSame([
            'keys' => [
                ' report.pdf',
                'report.pdf ',
                ' ',
                'dir/ report.pdf',
            ],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testDecodesXmlEntitiesWithoutDoubleDecoding(): void
    {
        $body = '<Delete>'
            . '<Object><Key>user&apos;s-report.pdf</Key></Object>'
            . '<Object><Key>a &amp; &quot;b&quot; &lt;c&gt; &gt; d &#39;e&#x20;f.txt</Key></Object>'
            . '<Object><Key>literal&amp;apos;s&amp;amp;amp.txt</Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => [
                "user's-report.pdf",
                'a & "b" <c> > d \'e f.txt',
                'literal&apos;s&amp;amp.txt',
            ],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testParsesCdataSections(): void
    {
        $body = '<Delete>'
            . '<Object><Key><![CDATA[report & <1> \'draft\'.pdf]]></Key></Object>'
            . '<Object><Key>prefix/<![CDATA[part & 1]]>.txt</Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => [
                "report & <1> 'draft'.pdf",
                'prefix/part & 1.txt',
            ],
            'quiet' => false,
        ], DeleteObjects::parse($body));
    }

    public function testParsesNamespacesQuietAndOptionalObjectFields(): void
    {
        $defaultNs = '<Delete xmlns="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<Quiet>true</Quiet>'
            . '<Object><VersionId>v1</VersionId><Key>first.txt</Key></Object>'
            . '</Delete>';

        $this->assertSame([
            'keys' => ['first.txt'],
            'quiet' => true,
        ], DeleteObjects::parse($defaultNs));

        $prefixedNs = '<s3:Delete xmlns:s3="http://s3.amazonaws.com/doc/2006-03-01/">'
            . '<s3:Object><s3:Key> report.pdf</s3:Key><s3:VersionId>v2</s3:VersionId></s3:Object>'
            . '<s3:Quiet> TRUE </s3:Quiet>'
            . '</s3:Delete>';

        $this->assertSame([
            'keys' => [' report.pdf'],
            'quiet' => true,
        ], DeleteObjects::parse($prefixedNs));

        $quietFalse = '<Delete><Object><Key>second.txt</Key></Object><Quiet>false</Quiet></Delete>';

        $this->assertSame([
            'keys' => ['second.txt'],
            'quiet' => false,
        ], DeleteObjects::parse($quietFalse));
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
        ], DeleteObjects::parse('<Delete><Quiet>true</Quiet></Delete>'));
    }

    /**
     * @return \Iterator<string, array{string}>
     */
    public static function malformedBodies(): \Iterator
    {
        yield 'empty' => [''];
        yield 'whitespace' => ['   '];
        yield 'not xml' => ['<Delete><Object><Key>report.pdf</Key>'];
        yield 'wrong root' => ['<Other><Object><Key>report.pdf</Key></Object></Other>'];
        yield 'key outside object' => ['<Delete><Key>report.pdf</Key></Delete>'];
        yield 'missing key' => ['<Delete><Object><VersionId>v1</VersionId></Object></Delete>'];
        yield 'empty key' => ['<Delete><Object><Key></Key></Object></Delete>'];
        yield 'self-closing key' => ['<Delete><Object><Key/></Object></Delete>'];
        yield 'multiple keys in object' => ['<Delete><Object><Key>a.txt</Key><Key>b.txt</Key></Object></Delete>'];
        yield 'nested element in key' => ['<Delete><Object><Key><Nested>a.txt</Nested></Key></Object></Delete>'];
        yield 'invalid quiet value' => ['<Delete><Quiet>yes</Quiet><Object><Key>a.txt</Key></Object></Delete>'];
        yield 'nested element in quiet' => ['<Delete><Quiet><Nested>true</Nested></Quiet><Object><Key>a.txt</Key></Object></Delete>'];
        yield 'doctype' => ['<!DOCTYPE Delete [<!ENTITY e "report.pdf">]><Delete><Object><Key>&e;</Key></Object></Delete>'];
    }

    #[DataProvider('malformedBodies')]
    public function testRejectsMalformedBodies(string $body): void
    {
        $this->expectException(AppwriteException::class);

        DeleteObjects::parse($body);
    }
}
