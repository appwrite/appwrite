<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Notifications;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Permission;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\Database\Validator\Authorization;

use function Swoole\Coroutine\run;

final class NotificationsConsoleClientTest extends Scope
{
    use NotificationsBase;
    use ProjectCustom;
    use SideConsole;

    public function testReadAlertsReachTheirOwnersDevicesOnce(): void
    {
        $headers = $this->getConsoleAlertHeaders();
        $owner = $this->client->call(Client::METHOD_GET, '/account', $headers);
        $this->assertSame(200, $owner['headers']['status-code']);
        $token = \bin2hex(\random_bytes(32));
        $target = $this->client->call(Client::METHOD_POST, '/account/targets/push', $headers, [
            'targetId' => Id::unique(),
            'identifier' => $token,
        ]);
        $this->assertSame(201, $target['headers']['status-code']);

        // The first alert has two notifications, so naming each alert once is not the same as naming each notification.
        $first = Id::unique();
        $second = Id::unique();
        $ids = $this->createAlertNotifications($owner['body']['$id'], [$first, $first, $second]);

        $read = $this->callNotifications(Client::METHOD_PATCH, '/notifications', $headers, [
            'read' => true,
            'queries' => [
                Query::equal('subjectType', [RESOURCE_TYPE_ALERTS])->toString(),
                Query::equal('subjectId', [$first, $second])->toString(),
            ],
        ]);
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertEqualsCanonicalizing($ids, \array_column($read['body']['notifications'], '$id'));

        $pushes = [];
        $this->assertEventually(function () use ($token, &$pushes) {
            $pushes = $this->readPushes($token);
            $this->assertNotEmpty($pushes);
        }, 60_000, 1_000);
        $this->assertCount(1, $pushes);
        $this->assertSame('read', $pushes[0]['data']['type']);
        $alerts = \explode(',', (string) $pushes[0]['data']['alertIds']);
        $this->assertEqualsCanonicalizing([$first, $second], $alerts);
        // It only wakes the app, so there is nothing to show.
        $this->assertArrayNotHasKey('title', $pushes[0]);
        $this->assertArrayNotHasKey('body', $pushes[0]);
    }

    public function testChangelogReadsMergeAcrossSessions(): void
    {
        $path = '/account/receipts/changelog';
        $accountId = $this->getRoot()['$id'];
        $phone = $this->getConsoleAlertHeaders();
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['email' => $this->getRoot()['email'], 'password' => 'password']);
        $this->assertSame(201, $session['headers']['status-code']);
        $browser = [...$phone, 'cookie' => 'a_session_console=' . $session['cookies']['a_session_console']];

        $first = $this->client->call(Client::METHOD_PATCH, $path, $phone, ['accountId' => $accountId, 'ids' => ['phone-entry']]);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame('changelog', $first['body']['type']);
        $this->assertContains('phone-entry', $first['body']['ids']);
        $unsupported = $this->client->call(Client::METHOD_PATCH, '/account/receipts/unknown', $phone, ['accountId' => $accountId, 'ids' => ['phone-entry']]);
        $this->assertSame(400, $unsupported['headers']['status-code']);
        $otherSession = $this->client->call(Client::METHOD_GET, '/account', $browser);
        $this->assertContains('phone-entry', $otherSession['body']['prefs']['console.receipts']['changelog']);

        $this->client->call(Client::METHOD_PATCH, $path, $browser, ['accountId' => $accountId, 'ids' => ['browser-entry', 'phone-entry']]);
        $batch = [];
        for ($i = 0; $i < 8; $i++) {
            $batch[] = [Client::METHOD_PATCH, $path, $i % 2 === 0 ? $phone : $browser, ['accountId' => $accountId, 'ids' => ["parallel-$i"]]];
        }
        // A tab saving a stale settings snapshot must preserve all the mobile receipts as well.
        $batch[] = [Client::METHOD_PATCH, '/account/prefs', $browser, ['prefs' => ['theme' => 'dark', 'console.receipts' => ['unknown' => ['injected']]]]];
        foreach ($this->client->callConcurrently($batch) as $result) {
            $this->assertSame(200, $result['headers']['status-code']);
        }
        $saved = $this->client->call(Client::METHOD_GET, '/account/prefs', $browser);
        $this->assertSame('dark', $saved['body']['theme']);
        $this->assertArrayNotHasKey('unknown', $saved['body']['console.receipts']);
        for ($i = 0; $i < 8; $i++) {
            $this->assertContains("parallel-$i", $saved['body']['console.receipts']['changelog']);
        }
        $wrongAccount = $this->client->call(Client::METHOD_PATCH, $path, $phone, ['accountId' => 'previous-account', 'ids' => ['wrong-entry']]);
        $this->assertSame(401, $wrongAccount['headers']['status-code']);
        $refreshed = $this->client->call(Client::METHOD_GET, '/account', $phone);
        $this->assertContains('browser-entry', $refreshed['body']['prefs']['console.receipts']['changelog']);
        $this->assertSame(['phone-entry'], array_values(array_filter($refreshed['body']['prefs']['console.receipts']['changelog'], fn ($slug) => $slug === 'phone-entry')));
        $this->assertNotContains('wrong-entry', $refreshed['body']['prefs']['console.receipts']['changelog']);
    }

    /**
     * Stores an unread console notification of the user for each alert, as the notifications worker does.
     *
     * @param list<string> $alerts
     * @return list<string>
     */
    private function createAlertNotifications(string $userId, array $alerts): array
    {
        $projectId = $this->getProject()['$id'];
        $ids = [];
        $error = null;
        run(function () use ($userId, $projectId, $alerts, &$ids, &$error): void {
            global $register;

            try {
                $platform = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization(false))->platform();
                $user = $platform->getDocument('users', $userId);
                $project = $platform->getDocument('projects', $projectId);
                foreach ($alerts as $alert) {
                    $ids[] = $platform->createDocument('notifications', new Document([
                        '$id' => Id::unique(),
                        '$permissions' => [
                            Permission::read(Role::user($userId)),
                            Permission::update(Role::user($userId)),
                            Permission::delete(Role::user($userId)),
                        ],
                        'messageId' => Id::unique(),
                        'recipientHash' => \substr(\md5($userId), 0, 16),
                        'type' => 'critical',
                        'channel' => NOTIFICATION_TYPE_CONSOLE,
                        'projectId' => $project->getId(),
                        'projectInternalId' => $project->getSequence(),
                        'resourceType' => RESOURCE_TYPE_USERS,
                        'resourceId' => $userId,
                        'resourceInternalId' => $user->getSequence(),
                        'parentResourceType' => RESOURCE_TYPE_PROJECTS,
                        'parentResourceId' => $project->getId(),
                        'parentResourceInternalId' => $project->getSequence(),
                        'title' => 'Alert',
                        'body' => 'Outbound bandwidth',
                        'subjectType' => RESOURCE_TYPE_ALERTS,
                        'subjectId' => $alert,
                        'status' => 'firing',
                    ]))->getId();
                }
            } catch (\Throwable $throwable) {
                // Swoole ends the process on an error that leaves the coroutine.
                $error = $throwable;
            }
        });
        if ($error !== null) {
            throw $error;
        }

        return $ids;
    }

    /**
     * The pushes about read alerts that the mock push service received for the device.
     *
     * @return list<array<string, mixed>>
     */
    private function readPushes(string $token): array
    {
        $requests = \json_decode((string) \file_get_contents('http://request-catcher-webhook:5000/__find_request__?url=' . \urlencode('/mock-push')), true) ?: [];
        $pushes = \array_map(fn (array $request): array => \json_decode($request['data'] ?? '{}', true) ?: [], $requests);

        return \array_values(\array_filter(
            $pushes,
            fn (array $push): bool => \in_array($token, $push['to'] ?? [], true) && ($push['data']['type'] ?? null) === 'read',
        ));
    }
}
