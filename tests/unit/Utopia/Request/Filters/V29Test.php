<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Request\Filters;

use Appwrite\Utopia\Request\Filters\V29;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Query;

final class V29Test extends TestCase
{
    public function testConvertsFunctionTemplateFilters(): void
    {
        $result = (new V29())->parse([
            'runtimes' => ['node-22', 'python-3.12'],
            'useCases' => ['starter'],
            'limit' => '5',
            'offset' => '10',
            'total' => false,
        ], 'functions.listTemplates');

        $this->assertSame([
            'total' => false,
            'queries' => [
                Query::containsAny('useCases', ['starter'])->toString(),
                Query::containsAny('runtimes', ['node-22', 'python-3.12'])->toString(),
                Query::limit(5)->toString(),
                Query::offset(10)->toString(),
            ],
        ], $result);
    }

    public function testConvertsSiteTemplateFrameworks(): void
    {
        $result = (new V29())->parse(['frameworks' => ['astro']], 'sites.listTemplates');

        $this->assertSame([
            'queries' => [Query::containsAny('frameworks', ['astro'])->toString()],
        ], $result);
    }

    public function testKeepsQueriesFromNewerClients(): void
    {
        $queries = [Query::equal('key', ['astro-starter'])->toString()];

        $result = (new V29())->parse(['queries' => $queries], 'sites.listTemplates');

        $this->assertSame(['queries' => $queries], $result);
    }

    public function testLeavesOtherMethodsAlone(): void
    {
        $content = ['runtimes' => ['node-22'], 'limit' => 5];

        $this->assertSame($content, (new V29())->parse($content, 'functions.list'));
    }
}
