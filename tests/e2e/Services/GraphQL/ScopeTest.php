<?php

declare(strict_types=1);

namespace Tests\E2E\Services\GraphQL;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\Id;

final class ScopeTest extends Scope
{
    use ProjectCustom;
    use SideServer;
    use Base;

    public function testInvalidScope()
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getNewKey(['databases.read']);
        $query = $this->getQuery(self::CREATE_DATABASE);
        $gqlPayload = [
            'query' => $query,
            'variables' => [
                'databaseId' => Id::unique(),
                'name' => 'Actors',
            ]
        ];

        $database = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], $gqlPayload);

        $hostname = \parse_url($this->endpoint, PHP_URL_HOST);
        $message = "app.{$projectId}@service.{$hostname} (role: applications) missing scopes ([\"databases.write\"])";
        $this->assertArrayHasKey('errors', $database['body']);
        $this->assertEquals($message, $database['body']['errors'][0]['message']);
    }

    public function testValidScope()
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getNewKey(['databases.read', 'databases.write']);
        $query = $this->getQuery(self::CREATE_DATABASE);
        $gqlPayload = [
            'query' => $query,
            'variables' => [
                'databaseId' => Id::unique(),
                'name' => 'Actors',
            ]
        ];

        $database = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], $gqlPayload);

        $this->assertIsArray($database['body']['data']);
        $this->assertArrayNotHasKey('errors', $database['body']);
        $database = $database['body']['data']['databasesCreate'];
        $this->assertEquals('Actors', $database['name']);
    }
}
