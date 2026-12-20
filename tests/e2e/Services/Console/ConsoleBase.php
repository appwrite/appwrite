<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Console;

use Tests\E2E\Client;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;

trait ConsoleBase
{
    private function consoleReadHeaders(array $headers): array
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust !== '') {
            $this->client->setEndpoint($rust);
            $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
            $headers['x-appwrite-fallback'] = '1';
        }

        return $headers;
    }

    public function testListScopePages(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $headers = $this->consoleReadHeaders($headers);

        foreach (['project', 'organization'] as $kind) {
            $path = '/console/scopes/' . $kind;
            $all = $this->client->call(Client::METHOD_GET, $path, $headers);
            $this->assertSame(200, $all['headers']['status-code']);
            $this->assertCount($all['body']['total'], $all['body']['scopes']);
            $expected = \array_keys(Config::getParam($kind . 'Scopes'));
            $actual = \array_column($all['body']['scopes'], '$id');
            $this->assertTrue($expected === $actual, "Unexpected $kind scope order");

            $queries = [Query::orderAsc('$id')->toString(), Query::limit(2)->toString()];
            $first = $this->client->call(Client::METHOD_GET, $path, $headers, ['queries' => $queries]);
            $this->assertSame(200, $first['headers']['status-code']);
            $this->assertSame($all['body']['total'], $first['body']['total']);
            $this->assertCount(2, $first['body']['scopes']);
            [$start, $next] = $first['body']['scopes'];

            $page = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'total' => false,
                'queries' => [...$queries, Query::cursorAfter(new Document(['$id' => $start['$id']]))->toString()],
            ]);
            $this->assertSame(200, $page['headers']['status-code']);
            $this->assertSame(0, $page['body']['total']);
            $this->assertSame($next, $page['body']['scopes'][0]);

            $missing = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [Query::cursorAfter(new Document(['$id' => \uniqid('missing')]))->toString()],
            ]);
            $this->assertSame(400, $missing['headers']['status-code']);
            $this->assertSame('general_cursor_not_found', $missing['body']['type']);
        }
    }
}
