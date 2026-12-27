<?php

declare(strict_types=1);

namespace Tests\E2E\Traits;

use Tests\E2E\Client;
use Utopia\Database\Id;

trait Impersonation
{
    /**
     * @return array{headers: array<string, string>, userId: string} Headers of a user who impersonates `userId`
     */
    protected function impersonate(): array
    {
        $server = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $users = [];
        foreach (['Impersonator', 'Target'] as $name) {
            $user = $this->client->call(Client::METHOD_POST, '/users', $server, ['userId' => Id::unique(), 'name' => $name]);
            $this->assertEquals(201, $user['headers']['status-code']);
            $users[] = $user['body']['$id'];
        }
        [$impersonator, $target] = $users;

        $allowed = $this->client->call(Client::METHOD_PATCH, '/users/' . $impersonator . '/impersonator', $server, ['impersonator' => true]);
        $this->assertEquals(200, $allowed['headers']['status-code']);
        $session = $this->client->call(Client::METHOD_POST, '/users/' . $impersonator . '/sessions', $server);
        $this->assertEquals(201, $session['headers']['status-code']);

        return [
            'headers' => [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-session' => $session['body']['secret'],
                'x-appwrite-impersonate-user-id' => $target,
            ],
            'userId' => $target,
        ];
    }
}
