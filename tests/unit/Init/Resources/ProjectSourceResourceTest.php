<?php

declare(strict_types=1);

namespace Tests\Unit\Init\Resources;

use Appwrite\Utopia\Request;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Swoole\Http\Request as SwooleRequest;
use Utopia\DI\Container;

final class ProjectSourceResourceTest extends TestCase
{
    /**
     * @return iterable<string, array{array<string, string>, array<string, string>, string, string, string}>
     */
    public static function requests(): iterable
    {
        yield 'header' => [['x-appwrite-project' => 'p1'], [], '', 'p1', 'header'];
        yield 'query parameter' => [[], ['project' => 'p1'], '', 'p1', 'header'];
        yield 'deprecated alias path' => [[], [], 'p1', 'p1', 'path'];
        yield 'path over a different header' => [['x-appwrite-project' => 'p2'], [], 'p1', 'p1', 'path'];
        yield 'path and header naming the same project' => [['x-appwrite-project' => 'p1'], [], 'p1', 'p1', 'path'];
        yield 'none' => [[], [], '', '', 'console'];
        yield 'console header' => [['x-appwrite-project' => 'console'], [], '', 'console', 'console'];
    }

    /**
     * @param array<string, string> $headers
     * @param array<string, string> $query
     */
    #[DataProvider('requests')]
    public function testSource(array $headers, array $query, string $projectIdFromAlias, string $projectId, string $source): void
    {
        $request = new Request(new SwooleRequest());
        $request->setQueryString($query);
        foreach ($headers as $name => $value) {
            $request->setHeader($name, $value);
        }

        $context = new Container(new Container());
        (require __DIR__ . '/../../../../app/init/resources/request.php')($context);
        $context->set('request', fn () => $request);
        $context->set('projectIdFromAlias', fn () => $projectIdFromAlias);

        $this->assertSame($projectId, $context->get('projectId'));
        $this->assertSame($source, $context->get('projectSource'));
    }
}
