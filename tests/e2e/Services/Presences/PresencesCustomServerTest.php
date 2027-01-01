<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Presences;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\DateTime;
use Utopia\Database\Id;
use Utopia\Database\Query;

final class PresencesCustomServerTest extends Scope
{
    use PresencesBase;
    use ProjectCustom;
    use SideServer;

    private static array $presenceApiKeyCache = [];

    public function testExpiredPresenceDeletedByMaintenance(): void
    {
        $projectId = $this->getProject()['$id'];
        $userId = $this->getUser()['$id'];

        $createServer = $this->callPresences(
            Client::METHOD_PUT,
            '/presences/' . Id::unique(),
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ],
            [
                'userId' => $userId,
                'status' => 'online',
                'metadata' => ['test' => 'presence-expiry'],
            ]
        );

        $this->assertEquals(200, $createServer['headers']['status-code']);
        $presenceIdServer = $createServer['body']['$id'];

        // Compute expiry immediately before PATCH. The API requires a future
        // datetime; stamping it before create can already be in the past under load.
        $expiresAt = DateTime::format((new \DateTime())->modify('+2 seconds'));
        $expireServer = $this->callPresences(
            Client::METHOD_PATCH,
            '/presences/' . $presenceIdServer,
            [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $this->getPresenceApiKey(),
            ],
            [
                'userId' => $userId,
                'expiresAt' => $expiresAt,
            ]
        );

        $this->assertEquals(200, $expireServer['headers']['status-code']);
        $this->assertSame(
            (new \DateTime($expiresAt))->getTimestamp(),
            (new \DateTime($expireServer['body']['expiresAt']))->getTimestamp()
        );

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getPresenceApiKey(),
        ];

        // Wait until expiresAt is in the past, then run maintenance and observe cleanup.
        $this->assertEventually(function () use ($expiresAt) {
            $this->assertGreaterThan(
                (new \DateTime($expiresAt))->getTimestamp(),
                (new \DateTime())->getTimestamp()
            );
        }, 30000, 50);

        // Reads hide the expired presence while its row is still stored.
        $get = $this->callPresences(Client::METHOD_GET, '/presences/' . $presenceIdServer, $headers);
        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('presence_not_found', $get['body']['type']);

        foreach ([0, 60] as $ttl) {
            $list = $this->callPresences(Client::METHOD_GET, '/presences', $headers, [
                'queries' => [Query::equal('userId', [$userId])->toString()],
                'ttl' => $ttl,
            ]);
            $this->assertSame(200, $list['headers']['status-code']);
            $this->assertSame(0, $list['body']['total']);
            $this->assertSame([], $list['body']['presences']);
        }

        $stdout = '';
        $stderr = '';
        $code = Console::execute((new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'), '', $stdout, $stderr);
        $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

        $this->assertEventually(function () use ($presenceIdServer, $headers) {
            $getServer = $this->callPresences(
                Client::METHOD_GET,
                '/presences/' . $presenceIdServer,
                $headers
            );

            $this->assertEquals(404, $getServer['headers']['status-code']);
        }, 30000, 1000);
    }
}
