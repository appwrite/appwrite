<?php

declare(strict_types=1);

namespace Tests\Unit\Usage;

use Appwrite\Usage\Context;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class ContextTest extends TestCase
{
    public function testClientDimensionsHaveEmptyDefaults(): void
    {
        $context = new Context();

        $this->assertSame('', $context->getHostname());
        $this->assertSame('', $context->getUserAgent());
        $this->assertSame('', $context->getCountry());
        $this->assertSame('', $context->getSdk());
        $this->assertSame('', $context->getSdkVersion());
    }

    public function testClientDimensionsExposeNormalizedValues(): void
    {
        $context = new Context();
        $context->setHostname('https://EXAMPLE.test:443/path')
            ->setUserAgent('compatibility-test')
            ->setCountry('NZ')
            ->setSdk('php')
            ->setSdkVersion('27.1.0');

        $this->assertSame('example.test', $context->getHostname());
        $this->assertSame('compatibility-test', $context->getUserAgent());
        $this->assertSame('nz', $context->getCountry());
        $this->assertSame('php', $context->getSdk());
        $this->assertSame('27.1.0', $context->getSdkVersion());
    }

    public function testMetricCarriesRequestMetadata(): void
    {
        $context = new Context();
        $context
            ->setProtocol('https')
            ->setAccept('application/json')
            ->setAcceptLanguage('en-US')
            ->setQueryKeys('limit,offset')
            ->addMetric('files.storage', 42);

        $metrics = $context->getMetrics();

        $this->assertCount(1, $metrics);
        $metric = $metrics[0];
        $this->assertSame('https', $metric['protocol']);
        $this->assertSame('application/json', $metric['accept']);
        $this->assertSame('en-US', $metric['acceptLanguage']);
        $this->assertSame('limit,offset', $metric['queryKeys']);
    }

    #[DataProvider('queries')]
    public function testQueryRecordsBoundedParameterNames(string $query, string $expected): void
    {
        $context = new Context();
        $context->setQuery($query)->addMetric('files.storage', 1);

        $this->assertSame($expected, $context->getMetrics()[0]['queryKeys']);
    }

    /**
     * @return iterable<string, array{string, string}>
     */
    public static function queries(): iterable
    {
        yield 'no query' => ['', ''];
        yield 'names without values, lowercased, once' => ['queries%5B%5D=a&Search=b&queries%5B%5D=c', 'queries[],search'];
        yield 'numbered brackets merge' => ['queries[0]=a&queries[1]=b&search=x&total=1', 'queries[],search,total'];
        yield 'a repeat stays where it first appeared' => ['queries[0]=a&search=x&queries[1]=b', 'queries[],search'];
        yield 'named brackets stay' => ['a[b]=1&a[12][c]=2', 'a[b],a[][c]'];
        yield 'every numbered bracket' => ['a[1][2]=1', 'a[][]'];
        yield 'order as sent' => ['search=1&limit=2', 'search,limit'];
        yield 'the other order as sent' => ['limit=2&search=1', 'limit,search'];
        yield 'empty names' => ['&&=x&a&B=1&b=2&c+d=3', 'a,b,c d'];
        yield 'numeric names' => ['9=a&10=b', '9,10'];
        yield 'invalid UTF-8' => ['%FF=1&a=2', 'a'];
        yield 'a comma in a name' => ['a%2Cb=1&c=2', 'c'];
        yield 'a name of 64 bytes' => [\str_repeat('a', 64) . '=1&b=2', \str_repeat('a', 64) . ',b'];
        yield 'a name of 65 bytes' => [\str_repeat('a', 65) . '=1&b=2', 'b'];
        $names = \array_map(fn (int $number): string => \sprintf('n%02d', $number), \range(21, 1));
        yield 'the first 20 names' => [\implode('=1&', $names) . '=1', \implode(',', \array_slice($names, 0, 20))];
    }

    public function testResetClearsRequestMetadata(): void
    {
        $context = new Context();
        $context
            ->setProtocol('https')
            ->setAccept('application/json')
            ->setAcceptLanguage('en-US')
            ->setQueryKeys('limit,offset')
            ->addMetric('files.storage', 42);

        $context->reset();
        $context->addMetric('files.storage', 7);

        $metric = $context->getMetrics()[0];
        $this->assertSame('', $metric['protocol']);
        $this->assertSame('', $metric['accept']);
        $this->assertSame('', $metric['acceptLanguage']);
        $this->assertSame('', $metric['queryKeys']);
    }
}
