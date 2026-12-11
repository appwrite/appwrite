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
        $path = '/account/changelog/seen';
        $accountId = $this->getRoot()['$id'];
        $phone = $this->getConsoleAlertHeaders();
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['email' => $this->getRoot()['email'], 'password' => 'password']);
        $this->assertSame(201, $session['headers']['status-code']);
        $browser = [...$phone, 'cookie' => 'a_session_console=' . $session['cookies']['a_session_console']];

        $first = $this->client->call(Client::METHOD_PUT, $path, $phone, ['accountId' => $accountId, 'slugs' => ['phone-entry']]);
        $this->assertSame(200, $first['headers']['status-code']);
        $otherSession = $this->client->call(Client::METHOD_GET, $path, $browser, ['accountId' => $accountId]);
        $this->assertContains('phone-entry', $otherSession['body']['slugs']);

        $this->client->call(Client::METHOD_PUT, $path, $browser, ['accountId' => $accountId, 'slugs' => ['browser-entry', 'phone-entry']]);
        $wrongAccount = $this->client->call(Client::METHOD_PUT, $path, $phone, ['accountId' => 'previous-account', 'slugs' => ['wrong-entry']]);
        $this->assertSame(401, $wrongAccount['headers']['status-code']);
        $refreshed = $this->client->call(Client::METHOD_GET, $path, $phone, ['accountId' => $accountId]);
        $this->assertContains('browser-entry', $refreshed['body']['slugs']);
        $this->assertSame(['phone-entry'], array_values(array_filter($refreshed['body']['slugs'], fn ($slug) => $slug === 'phone-entry')));
        $this->assertNotContains('wrong-entry', $refreshed['body']['slugs']);
    }
}
