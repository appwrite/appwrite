<?php

declare(strict_types=1);

namespace Tests\E2E\Services\TablesDB;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ApiTablesDB;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Databases\DatabasesBase;
use Utopia\Database\Id;
use Utopia\Database\Query;

final class TablesDBCustomServerTest extends Scope
{
    use DatabasesBase;
    use ProjectCustom;
    use SideServer;
    use ApiTablesDB;

    public function testListTablesByRowSecurity(): void
    {
        $path = $this->getContainerUrl($this->setupDatabase()['databaseId']);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];
        $ids = [Id::unique(), Id::unique()];
        foreach ($ids as $i => $id) {
            $created = $this->client->call(Client::METHOD_POST, $path, $headers, [
                'tableId' => $id,
                'name' => $id,
                'rowSecurity' => $i === 1,
            ]);
            $this->assertSame(201, $created['headers']['status-code']);
        }

        // Restrict the query to this pair because the test database is shared.
        $pair = Query::equal('$id', $ids)->toString();
        foreach ([
            [Query::equal('rowSecurity', [true]), [$ids[1]]],
            [Query::or([Query::equal('rowSecurity', [false]), Query::equal('name', ['missing'])]), [$ids[0]]],
            [Query::orderDesc('rowSecurity'), [$ids[1], $ids[0]]],
        ] as [$query, $expected]) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, [
                'queries' => [$pair, $query->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(\count($expected), $response['body']['total']);
            $this->assertSame($expected, \array_column($response['body']['tables'], '$id'));
        }
    }
}
