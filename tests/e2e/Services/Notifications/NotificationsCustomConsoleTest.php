<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Notifications;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;

final class NotificationsCustomConsoleTest extends Scope
{
    use NotificationsBase;
    use ProjectCustom;
    use SideConsole;

    public function testChangelogReadsMergeAcrossSessions(): void
    {
        $path = '/account/changelog/receipts';
        $accountId = $this->getRoot()['$id'];
        $phone = $this->getConsoleAlertHeaders();
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['email' => $this->getRoot()['email'], 'password' => 'password']);
        $this->assertSame(201, $session['headers']['status-code']);
        $browser = [...$phone, 'cookie' => 'a_session_console=' . $session['cookies']['a_session_console']];

        $first = $this->client->call(Client::METHOD_PATCH, $path, $phone, ['accountId' => $accountId, 'slugs' => ['phone-entry']]);
        $this->assertSame(200, $first['headers']['status-code']);
        $otherSession = $this->client->call(Client::METHOD_GET, '/account', $browser);
        $this->assertContains('phone-entry', $otherSession['body']['prefs']['console.changelog.seen']);

        $this->client->call(Client::METHOD_PATCH, $path, $browser, ['accountId' => $accountId, 'slugs' => ['browser-entry', 'phone-entry']]);
        $batch = [];
        for ($i = 0; $i < 8; $i++) {
            $batch[] = [Client::METHOD_PATCH, $path, $i % 2 === 0 ? $phone : $browser, ['accountId' => $accountId, 'slugs' => ["parallel-$i"]]];
        }
        // A tab saving a stale settings snapshot must preserve all the mobile receipts as well.
        $batch[] = [Client::METHOD_PATCH, '/account/prefs', $browser, ['prefs' => ['theme' => 'dark']]];
        foreach ($this->client->callConcurrently($batch) as $result) {
            $this->assertSame(200, $result['headers']['status-code']);
        }
        $saved = $this->client->call(Client::METHOD_GET, '/account/prefs', $browser);
        $this->assertSame('dark', $saved['body']['theme']);
        for ($i = 0; $i < 8; $i++) {
            $this->assertContains("parallel-$i", $saved['body']['console.changelog.seen']);
        }
        $wrongAccount = $this->client->call(Client::METHOD_PATCH, $path, $phone, ['accountId' => 'previous-account', 'slugs' => ['wrong-entry']]);
        $this->assertSame(401, $wrongAccount['headers']['status-code']);
        $refreshed = $this->client->call(Client::METHOD_GET, '/account', $phone);
        $this->assertContains('browser-entry', $refreshed['body']['prefs']['console.changelog.seen']);
        $this->assertSame(['phone-entry'], array_values(array_filter($refreshed['body']['prefs']['console.changelog.seen'], fn ($slug) => $slug === 'phone-entry')));
        $this->assertNotContains('wrong-entry', $refreshed['body']['prefs']['console.changelog.seen']);
    }
}
