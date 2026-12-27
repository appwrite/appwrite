<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Alerts;

use Ahc\Jwt\JWT;
use Appwrite\Alert\Escalation;
use Appwrite\Alert\Meter;
use Appwrite\Alert\Monitors;
use Appwrite\Alert\Unsubscribe;
use Appwrite\Bus\Events\ExecutionCompleted;
use Appwrite\Bus\Events\RequestCompleted;
use Appwrite\Bus\Listeners\Usage as UsageListener;
use Appwrite\Event\Event;
use Appwrite\Event\Message\Notification as NotificationMessage;
use Appwrite\Event\Message\ProjectContext;
use Appwrite\Event\Message\StatsResources as StatsResourcesMessage;
use Appwrite\Event\Message\Usage as UsageMessage;
use Appwrite\Event\Publisher\Func as FunctionPublisher;
use Appwrite\Event\Publisher\Notification as NotificationPublisher;
use Appwrite\Event\Publisher\Usage as UsagePublisher;
use Appwrite\Event\Realtime;
use Appwrite\Event\Webhook;
use Appwrite\Messaging\Provider;
use Appwrite\Messaging\PushService;
use Appwrite\Network\Validator\PublicHostname;
use Appwrite\Platform\Modules\Alerts\Workers\Alerts;
use Appwrite\Platform\Workers\Notifications;
use Appwrite\Platform\Workers\StatsResources;
use Appwrite\Platform\Workers\StatsUsage;
use Appwrite\Usage\Build as BuildUsage;
use Appwrite\Usage\Concurrency;
use Appwrite\Usage\Connection;
use Appwrite\Usage\Context as UsageContext;
use Appwrite\Utopia\Request;
use Appwrite\Utopia\Response;
use Swoole\Coroutine;
use Swoole\Coroutine\Channel;
use Swoole\Coroutine\WaitGroup;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Tests\E2E\Services\Realtime\RealtimeBase;
use Tests\Unit\Event\MockPublisher;
use Tests\Unit\Network\FixedLookup;
use Utopia\Client\Adapter\Curl\Client as CurlAdapter;
use Utopia\Client\Client as HttpClient;
use Utopia\Client\Destinations\PublicInternet;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Database;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\Messaging\Adapter\Push as PushAdapter;
use Utopia\Queue\Message;
use Utopia\Queue\Queue;
use Utopia\Registry\Registry;
use Utopia\System\System;
use Utopia\Telemetry\Adapter\None as NoTelemetry;
use Utopia\Usage\Adapter;
use Utopia\Usage\Metric;
use Utopia\Usage\Tenant;
use Utopia\Usage\Usage;
use WebSocket\TimeoutException;

use function Swoole\Coroutine\run;

final class AlertsCustomServerTest extends Scope
{
    use AlertsBase;
    use ProjectCustom;
    use SideServer;
    use RealtimeBase;

    public function testMonitorScopes(): void
    {
        $created = $this->createMonitor();
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        $read = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['monitors.read']),
        ];

        /**
         * Test for SUCCESS
         */
        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $read);
        $this->assertSame(200, $monitor['headers']['status-code']);

        // Reading monitors does not read the alerts they raise.
        $alerts = $this->callAlerts(Client::METHOD_GET, '/alerts', $read);
        $this->assertSame(401, $alerts['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $update = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $read, ['name' => 'Renamed']);
        $this->assertSame(401, $update['headers']['status-code']);

        $none = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['users.read']),
        ];
        $list = $this->callAlerts(Client::METHOD_GET, '/monitors', $none);
        $this->assertSame(401, $list['headers']['status-code']);

        $this->assertSame($created['body']['name'], $this->getMonitor($monitorId)['body']['name']);
    }

    public function testMonitorOfAnotherProjectIsNotFound(): void
    {
        $created = $this->createMonitor();
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        $other = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $other['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ];

        /**
         * Test for FAILURE
         */
        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $headers);
        $this->assertSame(404, $monitor['headers']['status-code']);
        $this->assertSame('monitor_not_found', $monitor['body']['type']);

        $update = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $headers, ['name' => 'Taken']);
        $this->assertSame(404, $update['headers']['status-code']);

        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);

        $list = $this->callAlerts(Client::METHOD_GET, '/monitors', $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNotContains($monitorId, \array_column($list['body']['monitors'], '$id'));

        $this->assertSame(200, $this->getMonitor($monitorId)['headers']['status-code']);
        $this->assertSame($created['body']['name'], $this->getMonitor($monitorId)['body']['name']);

        /**
         * Test for SUCCESS
         */
        // Monitor IDs are chosen per project: the other project can take the same one for its own monitor.
        $twin = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $headers, [
            'monitorId' => $monitorId,
            'name' => 'Twin ' . $monitorId,
            'rules' => [Query::greaterThan('network.outbound', 1000000)->toString()],
        ]);
        $this->assertSame(201, $twin['headers']['status-code']);
        $this->assertSame($monitorId, $twin['body']['$id']);
        $this->assertSame($other['$id'], $twin['body']['projectId']);

        $theirs = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $headers);
        $this->assertSame(200, $theirs['headers']['status-code']);
        $this->assertSame('Twin ' . $monitorId, $theirs['body']['name']);
        $this->assertSame($created['body']['name'], $this->getMonitor($monitorId)['body']['name']);

        $list = $this->callAlerts(Client::METHOD_GET, '/monitors', $headers, [
            'queries' => [Query::equal('$id', [$monitorId])->toString()],
        ]);
        $this->assertSame(1, $list['body']['total']);
        $this->assertSame('Twin ' . $monitorId, $list['body']['monitors'][0]['name']);

        // Updating one leaves the other project's monitor of the same ID as it was.
        $renamed = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $headers, ['name' => 'Renamed twin']);
        $this->assertSame(200, $renamed['headers']['status-code']);
        $this->assertSame($monitorId, $renamed['body']['$id']);
        $this->assertSame('Renamed twin', $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $headers)['body']['name']);
        $this->assertSame($created['body']['name'], $this->getMonitor($monitorId)['body']['name']);

        // Deleting one leaves the other.
        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $headers);
        $this->assertSame(204, $deleted['headers']['status-code']);
        $this->assertSame(404, $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $headers)['headers']['status-code']);
        $mine = $this->getMonitor($monitorId);
        $this->assertSame(200, $mine['headers']['status-code']);
        $this->assertSame($monitorId, $mine['body']['$id']);
        $this->assertSame($created['body']['name'], $mine['body']['name']);
    }

    private const int TIMEOUT_MS = 180_000;

    /** How many in-process notification checks ran, to space them past the cooldown. */
    private int $checks = 0;

    public function testMonitorFiresAndResolvesItsAlertThroughEveryChannel(): void
    {
        $name = 'Egress ' . \uniqid();
        $webhook = $this->createAlertWebhook();
        // The owner signed in on a phone too.
        $device = $this->createDevice($this->getRoot()['email'], 'password', \bin2hex(\random_bytes(32)));

        // Traffic for the project, so network.outbound has something to sum.
        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        // Alerts, events and pushes name the monitor by the ID the project chose.
        $monitorId = 'egress-' . \uniqid();
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => $monitorId,
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'window' => 3600,
            'cooldown' => 300,
            'severity' => 'critical',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('critical', $created['body']['severity']);
        $this->assertSame($monitorId, $created['body']['$id']);

        /**
         * Test for SUCCESS
         */
        $firing = $this->waitForStatus($monitorId, 'firing');
        $this->assertSame('critical', $firing['severity']);
        $this->assertGreaterThan(0, $firing['value']);
        $this->assertNotNull($firing['triggeredAt']);
        $this->assertNotNull($firing['evaluatedAt']);
        $this->assertNotSame('', $firing['alertId']);

        $alert = $this->getAlert($firing['alertId']);
        $this->assertSame('firing', $alert['status']);
        // The alert keeps what the monitor was when it fired.
        $this->assertSame('critical', $alert['severity']);
        $this->assertArrayNotHasKey('critical', $alert);
        $this->assertSame($monitorId, $alert['monitorId']);
        $this->assertSame($this->getProject()['$id'], $alert['projectId']);
        $this->assertSame($name, $alert['name']);
        $this->assertSame('usage', $alert['type']);
        $this->assertSame('project', $alert['resourceType']);
        $this->assertSame('network.outbound', $alert['metric']);
        $this->assertSame('greaterThan', $alert['comparator']);
        $this->assertGreaterThan(0, $alert['value']);
        $this->assertGreaterThanOrEqual($alert['value'], $alert['peak']);
        $this->assertNull($alert['resolvedAt']);
        $this->assertSame([$firing['alertId']], \array_column($this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('status', ['firing'])->toString(),
        ])['alerts'], '$id'));
        $this->assertSame([$firing['alertId']], \array_column($this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('severity', ['critical'])->toString(),
        ])['alerts'], '$id'));
        $this->assertSame([], $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('severity', ['warning'])->toString(),
        ])['alerts']);

        // The project's webhook receives the event, signed like every project webhook, with the alert as its payload.
        $delivery = $this->waitForEvent($webhook['path'], $monitorId, 'firing');
        $this->assertSame(
            \base64_encode(\hash_hmac('sha1', $webhook['url'] . $delivery['body'], $webhook['secret'], true)),
            $delivery['headers']['X-Appwrite-Webhook-Signature'],
        );
        $this->assertContains('monitors.' . $monitorId . '.alerts.' . $firing['alertId'] . '.create', \explode(',', $delivery['headers']['X-Appwrite-Webhook-Events']));
        $this->assertContains('monitors.*.alerts.*.create', \explode(',', $delivery['headers']['X-Appwrite-Webhook-Events']));
        $this->assertSame($firing['alertId'], $delivery['data']['$id']);
        $this->assertSame($name, $delivery['data']['name']);
        $this->assertSame('usage', $delivery['data']['type']);
        $this->assertSame('network.outbound', $delivery['data']['metric']);
        $this->assertSame('critical', $delivery['data']['severity']);
        $this->assertGreaterThan(0, $delivery['data']['value']);
        $this->assertNull($delivery['data']['resolvedAt']);
        $this->assertArrayNotHasKey('projectInternalId', $delivery['data']);

        // The project sends its own mail through custom SMTP; an alert is the
        // platform writing to the organization's owners, so it uses the platform mailer.
        $email = $this->getLastEmailByAddress($this->getRoot()['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        $this->assertSame(System::getEnv('_APP_SYSTEM_EMAIL_ADDRESS', 'team@localhost.test'), $email['from'][0]['address']);
        $this->assertStringContainsString($name, (string) $email['html']);
        // Values read in the metric's unit, and the button opens the alert itself.
        $this->assertStringContainsString('Outbound bandwidth is above 0 B', (string) $email['html']);
        $this->assertStringContainsString('/projects/' . $this->getProject()['$id'] . '/usage/alerts?alert=' . $firing['alertId'], (string) $email['html']);
        // "Pause this monitor" opens the monitor, whose drawer pauses it.
        $this->assertStringContainsString('/projects/' . $this->getProject()['$id'] . '/usage/monitors?monitor=' . $monitorId, (string) $email['html']);

        // The bell keeps one notification about the alert, which the console opens and acknowledges, with the alert's severity as its type.
        $bell = $this->bellNotifications($name);
        $this->assertCount(1, $bell);
        $notification = $bell[0];
        $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $notification['title']);
        $this->assertSame('alerts', $notification['subjectType']);
        $this->assertSame($firing['alertId'], $notification['subjectId']);
        $this->assertSame('firing', $notification['status']);
        $this->assertSame($this->teamId(), $notification['teamId']);
        $this->assertSame($this->getProject()['$id'], $notification['projectId']);
        $this->assertSame('critical', $notification['type']);
        $this->assertFalse($notification['read']);

        // The phone gets a push that opens the alert and can mute the monitor.
        $push = $this->waitForPush($device['token'], 'alert:' . $firing['alertId'], 'firing');
        $this->assertSame('[Critical] ' . $name . ' on ' . $this->getProject()['name'], $push['title']);
        $this->assertStringContainsString('Outbound bandwidth reached', (string) $push['body']);
        $this->assertSame('high', $push['priority']);
        // The monitor is critical, so its firing rings with the critical sound.
        $this->assertTrue($push['critical']);
        $this->assertSame('siren.caf', $push['sound']);
        // Mutable content lets the app's notification service extension add to it before iOS shows it.
        $this->assertTrue($push['mutableContent']);
        $this->assertSame('alert', $push['data']['type']);
        $this->assertSame('critical', $push['data']['severity']);
        $this->assertSame($firing['alertId'], $push['data']['alertId']);
        $this->assertSame($monitorId, $push['data']['monitorId']);
        $this->assertSame($this->getProject()['$id'], $push['data']['projectId']);
        $this->assertSame($this->teamId(), $push['data']['organizationId']);
        $this->assertStringContainsString('/projects/' . $this->getProject()['$id'] . '/usage/alerts?alert=' . $firing['alertId'], (string) $push['data']['url']);
        $this->assertNotSame('', $push['data']['unsubscribeToken']);

        // A member acknowledges the alert for everyone who can read it; it keeps firing.
        $acknowledgements = $this->createAlertWebhook(['monitors.*.alerts.*.update']);
        $member = \array_merge($this->consoleHeaders(), ['x-appwrite-project' => $this->getProject()['$id'], 'x-appwrite-mode' => 'admin']);
        $acknowledged = $this->updateAlert($firing['alertId'], true, $member);
        $this->assertSame('firing', $acknowledged['status']);
        $this->assertNotNull($acknowledged['acknowledgedAt']);
        $this->assertSame($this->getRoot()['$id'], $acknowledged['acknowledgedBy']);
        $this->assertSame($this->getRoot()['name'], $acknowledged['acknowledgedByName']);
        $this->assertSame($acknowledged['acknowledgedAt'], $this->getAlert($firing['alertId'])['acknowledgedAt']);
        $delivery = $this->waitForAcknowledgement($acknowledgements['path'], $firing['alertId'], true);
        $this->assertSame($this->getRoot()['$id'], $delivery['data']['acknowledgedBy']);
        $this->assertSame('firing', $delivery['data']['status']);
        // Every member's bell shows it, so none offers acknowledging it again.
        $bell = $this->bellNotifications($name)[0];
        $this->assertSame('acknowledged', $bell['status']);
        $this->assertTrue($bell['read']);

        // Acknowledging again keeps the first member on it and fires nothing new.
        $again = $this->updateAlert($firing['alertId'], true);
        $this->assertSame($acknowledged['acknowledgedAt'], $again['acknowledgedAt']);
        $this->assertSame($this->getRoot()['$id'], $again['acknowledgedBy']);

        // Undo clears it for everyone.
        $undone = $this->updateAlert($firing['alertId'], false, $member);
        $this->assertNull($undone['acknowledgedAt']);
        $this->assertSame('', $undone['acknowledgedBy']);
        $this->assertSame('', $undone['acknowledgedByName']);
        $this->waitForAcknowledgement($acknowledgements['path'], $firing['alertId'], false);
        $this->assertSame([], $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::isNotNull('acknowledgedAt')->toString(),
        ])['alerts']);
        $this->assertSame('firing', $this->bellNotifications($name)[0]['status']);

        // An API key acknowledges as nobody in particular.
        $byKey = $this->updateAlert($firing['alertId'], true);
        $this->assertNotNull($byKey['acknowledgedAt']);
        $this->assertSame('', $byKey['acknowledgedBy']);
        $this->assertSame('', $byKey['acknowledgedByName']);
        $this->assertSame([$firing['alertId']], \array_column($this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::isNotNull('acknowledgedAt')->toString(),
        ])['alerts'], '$id'));
        // Two acknowledgements reached the webhook: the member's and the key's, not the repeat in between.
        $event = 'monitors.' . $monitorId . '.alerts.' . $firing['alertId'] . '.update';
        $deliveries = fn (): int => \count(\array_filter(
            \json_decode((string) \file_get_contents('http://request-catcher-webhook:5000/__find_request__?url=' . \urlencode($acknowledgements['path'])), true) ?: [],
            fn (array $request): bool => \in_array($event, \explode(',', (string) ($request['headers']['X-Appwrite-Webhook-Events'] ?? '')), true)
                && (\json_decode($request['data'] ?? '{}', true)['acknowledgedAt'] ?? null) !== null,
        ));
        $this->assertEventually(fn () => $this->assertGreaterThanOrEqual(2, $deliveries()), 60_000, 1_000);
        $this->assertSame(2, $deliveries());

        // Raising the threshold above any traffic the test made resolves the alert.
        $this->setThreshold($monitorId, 1e15);

        $resolved = $this->waitForStatus($monitorId, 'ok');
        $this->assertSame($firing['triggeredAt'], $resolved['triggeredAt']);
        $this->assertSame('', $resolved['alertId']);

        $alert = $this->getAlert($firing['alertId']);
        $this->assertSame('resolved', $alert['status']);
        $this->assertNotNull($alert['resolvedAt']);
        $this->assertSame(1, $alert['notifications']);
        // Resolving keeps the acknowledgement, so the history shows it was handled, and it can no longer change.
        $this->assertSame($byKey['acknowledgedAt'], $alert['acknowledgedAt']);
        $refused = $this->client->call(Client::METHOD_PATCH, '/alerts/' . $firing['alertId'], $this->headers(), ['acknowledged' => false]);
        $this->assertSame(400, $refused['headers']['status-code']);
        $this->assertSame('alert_resolved', $refused['body']['type']);
        $this->assertSame($byKey['acknowledgedAt'], $this->getAlert($firing['alertId'])['acknowledgedAt']);
        $this->assertSame([], $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('status', ['firing'])->toString(),
        ])['alerts']);

        $delivery = $this->waitForEvent($webhook['path'], $monitorId, 'resolved');
        $this->assertContains('monitors.' . $monitorId . '.alerts.' . $firing['alertId'] . '.update', \explode(',', $delivery['headers']['X-Appwrite-Webhook-Events']));
        $this->assertSame('resolved', $delivery['data']['status']);
        $this->assertSame($firing['alertId'], $delivery['data']['$id']);
        $this->assertNotNull($delivery['data']['resolvedAt']);
        // The payload is the alert as it stands once resolved, its update time included.
        $this->assertSame($delivery['data']['resolvedAt'], $delivery['data']['$updatedAt']);
        $this->assertSame('resolved', $delivery['data']['status']);

        // The resolved push replaces the firing one, by its tag.
        $push = $this->waitForPush($device['token'], 'alert:' . $firing['alertId'], 'resolved');
        $this->assertSame('[Resolved] ' . $name . ' on ' . $this->getProject()['name'], $push['title']);
        $this->assertArrayNotHasKey('critical', $push);

        $this->assertEventually(function () use ($name) {
            $this->assertSame(['firing' => 1, 'resolved' => 1], $this->teamNotifications($name));
        }, 60_000, 1_000);
        $this->assertCount(2, $this->pushes($device['token'], 'alert:' . $firing['alertId']));

        // The resolution email replies to the firing one: both reference the alert, and the reply keeps the firing's subject.
        $firingEmail = $this->getLastEmailByAddress($this->getRoot()['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        $resolvedEmail = $this->getLastEmailByAddress($this->getRoot()['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('Re: [Firing] ' . $name . ' · ', $email['subject']);
        });
        $this->assertSame('Re: ' . $firingEmail['subject'], $resolvedEmail['subject']);
        $this->assertStringContainsString('is no longer above', (string) $resolvedEmail['html']);
        $reference = $this->threadReference($firing['alertId']);
        $this->assertSame($reference, $firingEmail['headers']['references'] ?? null);
        $this->assertArrayNotHasKey('in-reply-to', $firingEmail['headers']);
        $this->assertSame($reference, $resolvedEmail['headers']['references'] ?? null);
        $this->assertSame($reference, $resolvedEmail['headers']['in-reply-to'] ?? null);
        $this->assertNotSame($firingEmail['messageId'], $resolvedEmail['messageId']);
        // Resolving updates the same notification, unread again, so the console offers no acknowledging it.
        $this->assertEventually(function () use ($name, $notification) {
            $bell = $this->bellNotifications($name);
            $this->assertCount(1, $bell);
            $this->assertSame($notification['$id'], $bell[0]['$id']);
            $this->assertStringStartsWith('[Resolved] ' . $name . ' · ', $bell[0]['title']);
            $this->assertSame('resolved', $bell[0]['status']);
            $this->assertSame($notification['subjectId'], $bell[0]['subjectId']);
            $this->assertFalse($bell[0]['read']);
        }, 60_000, 1_000);

        // The phone reads the resolved alert by its subject, the alert its push names, and the bell shows it read in place.
        $resolved = $this->bellNotifications($name)[0];
        // Snoozed, so the push that clears the read alert from the tray is shown to ignore snoozes.
        $snoozed = $this->client->call(Client::METHOD_PATCH, '/account/prefs', $device['headers'], ['prefs' => ['beep' => ['snoozes' => ['*' => (new \DateTimeImmutable('+1 hour'))->format(\DATE_ATOM)]]]]);
        $this->assertSame(200, $snoozed['headers']['status-code']);
        $read = $this->client->call(Client::METHOD_PATCH, '/notifications', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'read' => true,
            'queries' => [
                Query::equal('subjectType', ['alerts'])->toString(),
                Query::equal('subjectId', [$push['data']['alertId']])->toString(),
            ],
        ]);
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame([$resolved['$id']], \array_column($read['body']['notifications'], '$id'));
        $bell = $this->bellNotifications($name)[0];
        $this->assertTrue($bell['read']);
        $this->assertSame($resolved['$updatedAt'], $bell['$updatedAt']);

        // Every device gets a silent push naming the read alert, which shows nothing and wakes the app to clear its tray.
        $cleared = $this->waitForPush($device['token'], null, null, fn (array $push) => ($push['data']['type'] ?? null) === 'read');
        $this->assertSame(['type' => 'read', 'alertIds' => $firing['alertId']], $cleared['data']);
        $this->assertSame('normal', $cleared['priority']);
        foreach (['title', 'body', 'tag', 'sound', 'critical', 'mutableContent'] as $key) {
            $this->assertArrayNotHasKey($key, $cleared);
        }
        $unsnoozed = $this->client->call(Client::METHOD_PATCH, '/account/prefs', $device['headers'], ['prefs' => ['beep' => ['snoozes' => []]]]);
        $this->assertSame(200, $unsnoozed['headers']['status-code']);

        // The firing and the resolution are each counted once as the monitor's usage, for the console to chart.
        $usage = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['usage.read']),
        ];
        $this->assertEventually(function () use ($usage, $monitorId) {
            $response = $this->client->call(Client::METHOD_GET, '/usage/events', $usage, [
                'metrics' => [METRIC_ALERTS_FIRED, METRIC_ALERTS_RESOLVED],
                'dimensions' => ['service', 'resourceType', 'resourceId'],
                'queries' => [Query::equal('resourceId', [$monitorId])->toString()],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $counts = [];
            foreach ($response['body']['metrics'] as $metric) {
                $this->assertSame(['alerts'], \array_column($metric['points'], 'service'));
                $this->assertSame(['monitor'], \array_column($metric['points'], 'resourceType'));
                $counts[$metric['metric']] = (int) \array_sum(\array_column($metric['points'], 'value'));
            }
            $this->assertSame([METRIC_ALERTS_FIRED => 1, METRIC_ALERTS_RESOLVED => 1], $counts);
        }, 60_000, 1_000);
    }

    public function testPushesReachEveryDeviceAsTheirOwnersPrefsSay(): void
    {
        $teamId = $this->teamId();
        $projectId = $this->getProject()['$id'];

        // One owner signed in on several phones, iPhones and Android phones (an FCM token is not hex),
        // and owners who set their alert push prefs.
        $owner = $this->createMember($teamId);
        $first = $owner['device'];
        $second = $this->createDevice($owner['email'], $owner['password'], 'second-' . \uniqid());
        $removed = $this->createDevice($owner['email'], $owner['password'], 'removed-' . \uniqid());
        $expired = $this->createDevice($owner['email'], $owner['password'], 'expired-' . \uniqid());
        // Prefs are user-written JSON: values of the wrong type read as unset.
        $quiet = $this->createMember($teamId, ['resolved' => false, 'mutedOrganizationIds' => $teamId, 'mutedProjectIds' => [42]]);
        $organizationMuted = $this->createMember($teamId, ['mutedOrganizationIds' => [$teamId]]);
        $projectMuted = $this->createMember($teamId, ['mutedProjectIds' => [$projectId]]);
        // Snoozes end at a time: one for this organization, one for every organization, one that has ended.
        $inAnHour = (new \DateTimeImmutable('+1 hour'))->format(\DATE_ATOM);
        $organizationSnoozed = $this->createMember($teamId, ['snoozes' => [$teamId => $inAnHour]]);
        $allSnoozed = $this->createMember($teamId, ['snoozes' => ['*' => $inAnHour, 'other' => 'soon']]);
        $snoozeEnded = $this->createMember($teamId, ['snoozes' => [$teamId => (new \DateTimeImmutable('-1 minute'))->format(\DATE_ATOM), 'other' => $inAnHour]]);
        $members = [$owner['$id'], $quiet['$id'], $organizationMuted['$id'], $projectMuted['$id'], $organizationSnoozed['$id'], $allSnoozed['$id'], $snoozeEnded['$id']];

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Critical ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 10)->toString()],
            'cooldown' => 300,
            'enabled' => false,
            'severity' => 'critical',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];
        $name = $created['body']['name'];

        /**
         * Test for SUCCESS
         */
        // Firing, delivered twice as a redelivered evaluation would be.
        $at = new \DateTimeImmutable('+' . (++$this->checks) . ' days');
        $this->deliverPushes($monitorId, $members, 20, $at, 2);
        $tag = 'alert:' . $this->getMonitorBody($monitorId)['alertId'];

        // Every device gets one push through its own service: an iPhone with APNs' critical sound,
        // an Android phone on the channel that rings through Do Not Disturb.
        foreach ([$first, $second, $removed, $quiet['device'], $snoozeEnded['device']] as $device) {
            $pushes = $this->pushes($device['token'], $tag);
            $this->assertCount(1, $pushes, $device['token']);
            $this->assertSame('high', $pushes[0]['priority']);
            if (\ctype_xdigit($device['token'])) {
                $this->assertSame(PushService::APNS->value, $pushes[0]['service']);
                $this->assertSame('[Critical] ' . $name . ' on ' . $this->getProject()['name'], $pushes[0]['title']);
                $this->assertSame($tag, $pushes[0]['tag']);
                $this->assertTrue($pushes[0]['critical']);
                $this->assertSame('siren.caf', $pushes[0]['sound']);
                $this->assertTrue($pushes[0]['mutableContent']);
                $this->assertArrayNotHasKey('channelId', $pushes[0]);
            } else {
                // Data-only, so the app draws it even in the background, under the keys Expo reads.
                $this->assertSame(PushService::FCM->value, $pushes[0]['service']);
                $this->assertArrayNotHasKey('title', $pushes[0]);
                $this->assertArrayNotHasKey('body', $pushes[0]);
                $this->assertArrayNotHasKey('tag', $pushes[0]);
                $this->assertArrayNotHasKey('channelId', $pushes[0]);
                $this->assertArrayNotHasKey('critical', $pushes[0]);
                $this->assertArrayNotHasKey('sound', $pushes[0]);
                $this->assertArrayNotHasKey('mutableContent', $pushes[0]);
                $this->assertSame('[Critical] ' . $name . ' on ' . $this->getProject()['name'], $pushes[0]['data']['title']);
                $this->assertNotSame('', $pushes[0]['data']['message']);
                $this->assertSame($tag, $pushes[0]['data']['tag']);
                $this->assertSame('critical', $pushes[0]['data']['channelId']);
                $this->assertSame('alert', $pushes[0]['data']['type']);
            }
        }
        // Owners who muted the organization or the project get none.
        $this->assertSame([], $this->pushes($organizationMuted['device']['token'], $tag));
        $this->assertSame([], $this->pushes($projectMuted['device']['token'], $tag));
        // Owners who snoozed the organization, or every organization, get none while it lasts.
        $this->assertSame([], $this->pushes($organizationSnoozed['device']['token'], $tag));
        $this->assertSame([], $this->pushes($allSnoozed['device']['token'], $tag));

        // The expired token marks its target expired.
        $this->inCoroutine(function () use ($expired): void {
            $this->assertTrue($this->platform()->getDocument('targets', $expired['targetId'])->getAttribute('expired'));
        });

        // Resolved: one normal push, except to the owner who turned resolved pushes off.
        $this->deliverPushes($monitorId, $members, 0, $at->modify('+1 minute'), 2);
        foreach ([$first, $second] as $device) {
            $resolved = \array_values(\array_filter($this->pushes($device['token'], $tag), fn (array $push) => $push['data']['status'] === 'resolved'));
            $this->assertCount(1, $resolved);
            $this->assertSame('[Resolved] ' . $name . ' on ' . $this->getProject()['name'], $resolved[0]['title'] ?? $resolved[0]['data']['title']);
            $this->assertArrayNotHasKey('critical', $resolved[0]);
            $this->assertArrayNotHasKey('sound', $resolved[0]);
        }
        // A resolved push on Android goes on the normal channel.
        $this->assertSame('alerts', \array_values(\array_filter($this->pushes($second['token'], $tag), fn (array $push) => $push['data']['status'] === 'resolved'))[0]['data']['channelId']);
        $this->assertCount(1, $this->pushes($quiet['device']['token'], $tag));
        $this->assertSame([], $this->pushes($organizationSnoozed['device']['token'], $tag));
        $this->assertSame([], $this->pushes($allSnoozed['device']['token'], $tag));
        $this->assertCount(2, $this->pushes($snoozeEnded['device']['token'], $tag));

        // Signing out of a phone, or removing its target, stops its pushes.
        $this->assertSame(204, $this->client->call(Client::METHOD_DELETE, '/account/sessions/current', $first['headers'])['headers']['status-code']);
        $this->assertSame(204, $this->client->call(Client::METHOD_DELETE, '/account/targets/' . $removed['targetId'] . '/push', $removed['headers'])['headers']['status-code']);
        $this->assertEventually(function () use ($first, $removed) {
            // Read in the coroutine, asserted outside it, so a miss is retried rather than fatal.
            $left = [];
            $this->inCoroutine(function () use ($first, $removed, &$left): void {
                foreach ([$first, $removed] as $device) {
                    if (!$this->platform()->getDocument('targets', $device['targetId'])->isEmpty()) {
                        $left[] = $device['targetId'];
                    }
                }
            });
            $this->assertSame([], $left);
        }, 60_000, 1_000);

        $this->deliverPushes($monitorId, $members, 20, $at->modify('+1 day'));
        $tag = 'alert:' . $this->getMonitorBody($monitorId)['alertId'];
        $this->assertCount(1, $this->pushes($second['token'], $tag));
        $this->assertSame([], $this->pushes($first['token'], $tag));
        $this->assertSame([], $this->pushes($removed['token'], $tag));
    }

    public function testMonitorNotifyingNobodyOnlyFiresEvents(): void
    {
        $name = 'Silent ' . \uniqid();
        $webhook = $this->createAlertWebhook();

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
            'notify' => [],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame([], $created['body']['notify']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // The alert is recorded and its event delivered...
        $firing = $this->waitForStatus($monitorId, 'firing');
        $alert = $this->getAlert($firing['alertId']);
        $this->assertSame('firing', $alert['status']);
        $this->assertSame(0, $alert['notifications']);
        $this->waitForEvent($webhook['path'], $monitorId, 'firing');

        $this->setThreshold($monitorId, 1e15);
        $this->waitForStatus($monitorId, 'ok');
        $this->waitForEvent($webhook['path'], $monitorId, 'resolved');

        // ...while the owners hear nothing, by email or in the console.
        \sleep(10);
        $this->assertSame([], $this->bellNotifications($name));
        $emails = \json_decode((string) \file_get_contents('http://maildev:1080/email'), true) ?: [];
        $this->assertSame([], \array_values(\array_filter(
            \array_column($emails, 'subject'),
            fn (string $subject) => \str_contains($subject, ' ' . $name . ' · '),
        )));

        // Listing the owners again notifies them of the next firing.
        $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), [
            'notify' => ['owner'],
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
        ]);
        $this->assertSame(['owner'], $this->getMonitorBody($monitorId)['notify']);
        $this->waitForStatus($monitorId, 'firing');
        $this->assertEventually(function () use ($name) {
            $this->assertSame(1, $this->teamNotifications($name)['firing']);
        }, 60_000, 1_000);
    }

    public function testNotifyReachesTheListedRoles(): void
    {
        $console = $this->consoleHeaders();
        $teamId = $this->client->call(Client::METHOD_GET, '/projects/' . $this->getProject()['$id'], $console)['body']['teamId'];
        $developer = $this->addMember($teamId, ['developer']);
        $name = 'Roles ' . \uniqid();

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // Owners by default: the owner hears about the firing, the developer does not.
        $this->waitForStatus($monitorId, 'firing');
        $this->getLastEmailByAddress($this->getRoot()['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        \sleep(5);
        $this->assertSame([], $this->emailSubjects($developer, $name));

        // Listing developers too sends them the resolution.
        $updated = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), [
            'notify' => ['owner', 'developer'],
        ]);
        $this->assertSame(['owner', 'developer'], $updated['body']['notify']);
        $this->setThreshold($monitorId, 1e15);
        $this->waitForStatus($monitorId, 'ok');

        $this->getLastEmailByAddress($developer, function (array $email) use ($name) {
            $this->assertStringStartsWith('Re: [Firing] ' . $name . ' · ', $email['subject']);
        });
    }

    public function testMonitorNotifyAcceptsKeyedRoles(): void
    {
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Keyed roles ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 1e15)->toString()],
            'cooldown' => 300,
            'notify' => ['first' => 'owner'],
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame(['owner'], $created['body']['notify']);
        $monitorId = $created['body']['$id'];
        $this->assertSame(['owner'], $this->getMonitorBody($monitorId)['notify']);

        $updated = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), [
            'notify' => ['first' => 'developer', 'second' => 'owner', 'third' => 'developer'],
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(['developer', 'owner'], $updated['body']['notify']);
        $this->assertSame(['developer', 'owner'], $this->getMonitorBody($monitorId)['notify']);
    }

    public function testEscalationNotifiesItsStepsUntilAcknowledged(): void
    {
        $teamId = $this->teamId();
        $developer = $this->addMember($teamId, ['developer']);
        $named = $this->addMember($teamId, ['developer']);
        // Not a developer, so only the step naming them reaches them.
        $last = $this->addMember($teamId, ['admin']);
        // Limited to another project, so even the step naming them does not reach them.
        $elsewhere = $this->addMember($teamId, ['project-' . \uniqid() . '-developer']);
        $name = 'Escalation ' . \uniqid();

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        // Owners at once, the developers 20 seconds later, then one named member.
        $escalation = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($teamId), [
            'escalationId' => 'unique()',
            'name' => $name,
            'steps' => [
                ['delay' => 0, 'roles' => ['owner']],
                ['delay' => 20, 'roles' => ['developer']],
                ['delay' => 20, 'userIds' => [$this->memberId($teamId, $last), $this->memberId($teamId, $elsewhere)]],
            ],
        ]);
        $this->assertSame(201, $escalation['headers']['status-code']);
        $this->assertSame(['developer'], $escalation['body']['steps'][1]['roles']);
        $this->assertSame([], $escalation['body']['steps'][1]['userIds']);
        $this->assertSame(0, $escalation['body']['repeat']);

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
            'escalationId' => $escalation['body']['$id'],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame($escalation['body']['$id'], $created['body']['escalationId']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // Step 1 notifies the owners as soon as the alert fires; the developers are not told yet.
        $firing = $this->waitForStatus($monitorId, 'firing');
        $this->getLastEmailByAddress($this->getRoot()['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        $alert = $this->getAlert($firing['alertId']);
        $this->assertSame($monitorId, $alert['monitorId']);
        $this->assertSame($escalation['body']['$id'], $alert['escalationId']);
        $this->assertSame([$firing['alertId']], \array_column($this->listAlertBodies([
            Query::equal('escalationId', [$escalation['body']['$id']])->toString(),
        ])['alerts'], '$id'));
        $this->assertSame(1, $alert['escalationStep']);
        $this->assertNotNull($alert['escalatesAt']);
        $this->assertSame([], $this->emailSubjects($developer, $name));

        // Step 2 reaches every developer once its delay has passed, through the scheduler.
        foreach ([$developer, $named] as $address) {
            $this->getLastEmailByAddress($address, function (array $email) use ($name) {
                $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
            });
        }
        $this->assertEventually(function () use ($firing) {
            $this->assertSame(2, $this->getAlert($firing['alertId'])['escalationStep']);
        }, 30_000, 1_000);
        $this->assertSame([], $this->emailSubjects($last, $name));

        // Editing the escalation changes the next alert, not this one: it keeps the steps it started with.
        $edited = $this->callAlerts(Client::METHOD_PATCH, '/organization/escalations/' . $escalation['body']['$id'], $this->organizationHeaders($teamId), [
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(200, $edited['headers']['status-code']);
        $this->assertCount(1, $edited['body']['steps']);

        // Acknowledging stops the escalation before step 3: the named member is never told.
        $acknowledged = $this->updateAlert($firing['alertId'], true);
        $this->assertNull($acknowledged['escalatesAt']);
        $this->assertSame(2, $acknowledged['escalationStep']);
        \sleep(30);
        $this->assertSame([], $this->emailSubjects($last, $name));
        $this->assertNull($this->getAlert($firing['alertId'])['escalatesAt']);
        // The owner and developer heard once each: steps are not sent twice.
        $this->assertCount(1, $this->emailSubjects($developer, $name));

        // Undoing it goes on from step 3 after its delay.
        $resumed = $this->updateAlert($firing['alertId'], false);
        $this->assertNotNull($resumed['escalatesAt']);
        $this->getLastEmailByAddress($last, function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        $this->assertEventually(function () use ($firing) {
            $alert = $this->getAlert($firing['alertId']);
            // Every step has gone out and there are no repeats, so nothing is due.
            $this->assertSame(3, $alert['escalationStep']);
            $this->assertNull($alert['escalatesAt']);
        }, 30_000, 1_000);

        // A developer joining after the last step gets no resolution for a firing they missed.
        $lateDeveloper = $this->addMember($teamId, ['developer']);
        // The resolution goes to everyone the escalation reached.
        $this->setThreshold($monitorId, 1e15);
        $this->waitForStatus($monitorId, 'ok');
        // Each step's firing and the resolution share the alert's thread, whichever step reached the member first.
        $reference = $this->threadReference($firing['alertId']);
        foreach ([$this->getRoot()['email'], $developer, $named, $last] as $address) {
            $stepEmail = $this->getLastEmailByAddress($address, function (array $email) use ($name) {
                $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
            });
            $this->assertSame($reference, $stepEmail['headers']['references'] ?? null);
            $this->assertArrayNotHasKey('in-reply-to', $stepEmail['headers']);
            $resolvedEmail = $this->getLastEmailByAddress($address, function (array $email) use ($name) {
                $this->assertStringStartsWith('Re: [Firing] ' . $name . ' · ', $email['subject']);
            });
            $this->assertSame($reference, $resolvedEmail['headers']['in-reply-to'] ?? null);
            $this->assertSame($reference, $resolvedEmail['headers']['references'] ?? null);
        }

        $this->assertSame([], $this->emailSubjects($lateDeveloper, $name));
        // The member limited to another project heard nothing of this one, though step 3 named them.
        $this->assertSame([], $this->emailSubjects($elsewhere, $name));

        // An escalation a monitor uses stays until the monitor moves back to roles.
        $refused = $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalation['body']['$id'], $this->organizationHeaders($teamId));
        $this->assertSame(409, $refused['headers']['status-code']);
        $this->assertSame('escalation_in_use', $refused['body']['type']);
        $this->assertSame($escalation['body']['$id'], $this->getMonitorBody($monitorId)['escalationId']);

        $moved = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), ['escalationId' => '']);
        $this->assertSame(200, $moved['headers']['status-code']);
        $this->assertSame('', $moved['body']['escalationId']);
        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalation['body']['$id'], $this->organizationHeaders($teamId));
        $this->assertSame(204, $deleted['headers']['status-code']);
        $this->assertSame(404, $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalation['body']['$id'], $this->organizationHeaders($teamId))['headers']['status-code']);
    }

    public function testEscalationsBelongToTheirOrganization(): void
    {
        $teamId = $this->teamId();
        $headers = $this->organizationHeaders($teamId);

        $created = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $headers, [
            'escalationId' => 'unique()',
            'name' => 'Platform',
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
            'repeat' => 2,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame([['delay' => 0, 'roles' => ['owner'], 'userIds' => []]], $created['body']['steps']);
        $escalationId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $listed = $this->callAlerts(Client::METHOD_GET, '/organization/escalations', $headers, [
            'queries' => [Query::equal('name', ['Platform'])->toString()],
        ]);
        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertContains($escalationId, \array_column($listed['body']['escalations'], '$id'));

        // An update changes only what it names.
        $updated = $this->callAlerts(Client::METHOD_PATCH, '/organization/escalations/' . $escalationId, $headers, ['name' => 'Platform on-call']);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Platform on-call', $updated['body']['name']);
        $this->assertSame(2, $updated['body']['repeat']);
        $this->assertSame($created['body']['steps'], $updated['body']['steps']);
        $this->assertSame('Platform on-call', $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $headers)['body']['name']);

        /**
         * Test for FAILURE
         */
        // Every refusal uses one name, so listing it afterwards proves none of them was stored.
        $refusedName = 'Refused ' . \uniqid();
        $empty = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $headers, [
            'escalationId' => 'unique()',
            'name' => $refusedName,
            'steps' => [],
        ]);
        $this->assertSame(400, $empty['headers']['status-code']);

        // Steps are strict: a malformed step is refused whole, naming the step and why, rather than cleaned up and stored.
        $owner = $this->getRoot()['$id'];
        $strict = [
            'nobody to notify' => [[['delay' => 0]], 'notifies nobody'],
            'unknown role' => [[['delay' => 0, 'roles' => ['admin']]], 'does not have'],
            'negative delay' => [[['delay' => -1, 'roles' => ['owner']]], 'between 0 and'],
            'duplicate role' => [[['delay' => 0, 'roles' => ['owner', 'owner']]], 'more than once'],
            'duplicate member' => [[['delay' => 0, 'userIds' => [$owner, $owner]]], 'more than once'],
            'delay past the maximum' => [[['delay' => Escalation::MAX_DELAY + 1, 'roles' => ['owner']]], 'between 0 and'],
            'fractional delay' => [[['delay' => 1.5, 'roles' => ['owner']]], 'between 0 and'],
            'step not an object' => [[['owner']], 'must be an object'],
            'unknown key' => [[['delay' => 0, 'roles' => ['owner'], 'phone' => true]], 'unknown keys'],
            'roles as an object' => [[['delay' => 0, 'roles' => ['a' => 'owner']]], 'roles'],
        ];
        foreach ($strict as $case => [$steps, $reason]) {
            $refused = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $headers, [
                'escalationId' => 'unique()',
                'name' => $refusedName,
                'steps' => $steps,
            ]);
            $this->assertSame(400, $refused['headers']['status-code'], $case);
            $this->assertStringContainsString('`steps[0]`', (string) $refused['body']['message'], $case);
            $this->assertStringContainsString($reason, (string) $refused['body']['message'], $case);

            $rejected = $this->callAlerts(Client::METHOD_PATCH, '/organization/escalations/' . $escalationId, $headers, ['steps' => $steps]);
            $this->assertSame(400, $rejected['headers']['status-code'], $case);
            $this->assertStringContainsString('`steps[0]`', (string) $rejected['body']['message'], $case);
            $this->assertStringContainsString($reason, (string) $rejected['body']['message'], $case);
        }
        $this->assertSame($created['body']['steps'], $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $headers)['body']['steps']);

        $stranger = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $headers, [
            'escalationId' => 'unique()',
            'name' => $refusedName,
            'steps' => [['delay' => 0, 'userIds' => ['not-a-member']]],
        ]);
        $this->assertSame(400, $stranger['headers']['status-code']);
        $this->assertSame('escalation_member_not_found', $stranger['body']['type']);

        // An invited member who has not accepted yet is not notified, so an escalation cannot name them.
        $invited = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $this->consoleHeaders(), [
            'email' => 'invited-' . \uniqid() . '@localhost.test',
            'roles' => ['developer'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $invited['headers']['status-code']);
        $this->assertFalse($invited['body']['confirm']);
        $unconfirmed = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $headers, [
            'escalationId' => 'unique()',
            'name' => $refusedName,
            'steps' => [['delay' => 0, 'userIds' => [$invited['body']['userId']]]],
        ]);
        $this->assertSame(400, $unconfirmed['headers']['status-code']);
        $this->assertSame('escalation_member_not_found', $unconfirmed['body']['type']);

        $stored = $this->callAlerts(Client::METHOD_GET, '/organization/escalations', $headers, [
            'queries' => [Query::equal('name', [$refusedName])->toString()],
        ]);
        $this->assertSame(200, $stored['headers']['status-code']);
        $this->assertSame(0, $stored['body']['total']);

        // A monitor may only use an escalation its organization has.
        $monitor = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Unknown escalation',
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'escalationId' => 'missing',
        ]);
        $this->assertSame(404, $monitor['headers']['status-code']);
        $this->assertSame('escalation_not_found', $monitor['body']['type']);

        // A project API key does not reach the organization's escalations, which name its members.
        $this->assertSame(401, $this->callAlerts(Client::METHOD_GET, '/organization/escalations', $this->headers())['headers']['status-code']);
    }

    public function testEscalationIdsAreScopedToTheirOrganization(): void
    {
        $teamId = $this->teamId();
        $other = $this->createTeamFixture($this->consoleHeaders(), [
            'teamId' => 'unique()',
            'name' => 'Escalation IDs ' . \uniqid(),
        ]);
        $this->assertSame(200, $other['headers']['status-code']);
        $other = $other['body']['$id'];
        $escalationId = 'on-call-' . \uniqid();

        $created = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($other), [
            'escalationId' => $escalationId,
            'name' => 'Theirs',
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame($escalationId, $created['body']['$id']);

        /**
         * Test for SUCCESS
         */
        // Another organization's ID is neither taken nor revealed: the same ID is free here.
        $ours = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($teamId), [
            'escalationId' => $escalationId,
            'name' => 'Ours',
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(201, $ours['headers']['status-code']);
        $this->assertSame($escalationId, $ours['body']['$id']);

        // Each organization reaches only its own escalation under the shared ID.
        $read = $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $this->organizationHeaders($teamId));
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame('Ours', $read['body']['name']);
        $this->assertSame('Theirs', $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $this->organizationHeaders($other))['body']['name']);

        $listed = $this->callAlerts(Client::METHOD_GET, '/organization/escalations', $this->organizationHeaders($teamId), [
            'queries' => [Query::equal('$id', [$escalationId])->toString()],
        ]);
        $this->assertSame(200, $listed['headers']['status-code']);
        $this->assertSame(1, $listed['body']['total']);
        $this->assertSame('Ours', $listed['body']['escalations'][0]['name']);

        $page = $this->callAlerts(Client::METHOD_GET, '/organization/escalations', $this->organizationHeaders($teamId), [
            'queries' => [Query::cursorAfter(new Document(['$id' => $escalationId]))->toString()],
        ]);
        $this->assertSame(200, $page['headers']['status-code']);

        // A monitor of a project in this organization uses this organization's escalation.
        $monitor = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Scoped escalation',
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'enabled' => false,
            'escalationId' => $escalationId,
        ]);
        $this->assertSame(201, $monitor['headers']['status-code']);
        $this->assertSame($escalationId, $monitor['body']['escalationId']);

        $updated = $this->callAlerts(Client::METHOD_PATCH, '/organization/escalations/' . $escalationId, $this->organizationHeaders($teamId), ['name' => 'Ours renamed']);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($escalationId, $updated['body']['$id']);
        $this->assertSame('Theirs', $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $this->organizationHeaders($other))['body']['name']);

        /**
         * Test for FAILURE
         */
        // Within one organization an ID is still unique.
        $duplicate = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($teamId), [
            'escalationId' => $escalationId,
            'name' => 'Again',
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('escalation_already_exists', $duplicate['body']['type']);

        // This organization's monitor holds its escalation, not the other organization's.
        $inUse = $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalationId, $this->organizationHeaders($teamId));
        $this->assertSame(409, $inUse['headers']['status-code']);
        $this->assertSame('escalation_in_use', $inUse['body']['type']);
        $this->assertSame(204, $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalationId, $this->organizationHeaders($other))['headers']['status-code']);
        $this->assertSame(404, $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $this->organizationHeaders($other))['headers']['status-code']);
        $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/organization/escalations/' . $escalationId, $this->organizationHeaders($teamId))['headers']['status-code']);

        $this->assertSame(204, $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitor['body']['$id'], $this->headers())['headers']['status-code']);
        $this->assertSame(204, $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalationId, $this->organizationHeaders($teamId))['headers']['status-code']);
    }

    public function testMovedProjectMonitorsFollowTheOrganization(): void
    {
        $name = 'Moved ' . \uniqid();
        $project = $this->getProject(true);
        $projectInternalId = $this->projectInternalId($project['$id']);
        $from = $this->client->call(Client::METHOD_GET, '/projects/' . $project['$id'], $this->consoleHeaders())['body']['teamId'];

        // The monitor uses an escalation of the organization it is about to leave.
        $escalation = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($from), [
            'escalationId' => 'unique()',
            'name' => $name,
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(201, $escalation['headers']['status-code']);
        $escalationId = $escalation['body']['$id'];

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ], [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 10)->toString()],
            'enabled' => false,
            'escalationId' => $escalationId,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        $to = $this->createTeamFixture($this->consoleHeaders(), [
            'teamId' => 'unique()',
            'name' => 'Moved To ' . \uniqid(),
        ]);
        $this->assertSame(200, $to['headers']['status-code']);
        $to = $to['body']['$id'];

        $former = $this->createMember($from);
        $member = $this->createMember($to);

        // Fired, so the move has an alert to carry along too.
        $this->inCoroutine(function () use ($monitorId, $project, $projectInternalId): void {
            $platform = $this->platform();
            $this->evaluateMonitor($platform, $monitorId, 100, projectId: $project['$id']);
            $this->assertNotEmpty($platform->find('monitorAlerts', [Query::equal('projectInternalId', [$projectInternalId])]));
        });

        $moved = $this->client->call(Client::METHOD_PATCH, '/projects/' . $project['$id'] . '/team', $this->consoleHeaders(), [
            'teamId' => $to,
        ]);
        $this->assertSame(200, $moved['headers']['status-code'], \json_encode($moved['body']));

        /**
         * Test for SUCCESS
         */
        // The monitor and its alerts name the organization the project moved to.
        $this->inCoroutine(function () use ($to, $monitorId, $projectInternalId): void {
            $platform = $this->platform();
            $team = $platform->getDocument('teams', $to);
            $monitor = $platform->getDocument('monitors', Monitors::id($projectInternalId, $monitorId));
            $this->assertFalse($monitor->isEmpty());
            $this->assertSame($to, $monitor->getAttribute('teamId'));
            $this->assertSame((string) $team->getSequence(), $monitor->getAttribute('teamInternalId'));
            $alerts = $platform->find('monitorAlerts', [Query::equal('projectInternalId', [$projectInternalId])]);
            $this->assertNotEmpty($alerts);
            foreach ($alerts as $alert) {
                $this->assertSame($to, $alert->getAttribute('teamId'));
                $this->assertSame((string) $team->getSequence(), $alert->getAttribute('teamInternalId'));
            }
        });

        // A member of the new organization unsubscribes from the monitor with their link.
        $unsubscribe = new Unsubscribe([System::getEnv('_APP_OPENSSL_KEY_V1')]);
        $token = $unsubscribe->token($member['$id'], $monitorId, 'usage', $projectInternalId);
        $page = $this->unsubscribe(Client::METHOD_GET, $token);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame($name, $page['body']['monitorName']);
        $this->assertSame($project['name'], $page['body']['projectName']);
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $token)['headers']['status-code']);
        $this->assertTrue($this->unsubscribe(Client::METHOD_GET, $token)['body']['monitor']);

        /**
         * Test for FAILURE
         */
        // A member of the organization the project left reads neither the monitor's nor the project's name, and changes nothing.
        $formerToken = $unsubscribe->token($former['$id'], $monitorId, 'usage', $projectInternalId);
        $page = $this->unsubscribe(Client::METHOD_GET, $formerToken);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame('', $page['body']['monitorName']);
        $this->assertSame('', $page['body']['projectName']);
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $formerToken)['headers']['status-code']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $formerToken)['body']['monitor']);
        $this->inCoroutine(fn () => $this->assertNotContains(Monitors::id($projectInternalId, $monitorId), $this->platform()->getDocument('users', $former['$id'])->getAttribute('alertsUnsubscribed', [])));

        /**
         * Test for SUCCESS
         */
        // The organization the project left deletes its escalation: a monitor it no longer owns does
        // not hold it, and is not named to it.
        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/organization/escalations/' . $escalationId, $this->organizationHeaders($from));
        $this->assertSame(204, $deleted['headers']['status-code'], \json_encode($deleted['body']));
    }

    public function testAlertEmailsCanBeUnsubscribed(): void
    {
        $name = 'Unsubscribe ' . \uniqid();
        $root = $this->getRoot();

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // Every alert email carries one-click unsubscribe headers and an Unsubscribe link in its footer.
        $this->waitForStatus($monitorId, 'firing');
        $email = $this->getLastEmailByAddress($root['email'], function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        $this->assertSame('List-Unsubscribe=One-Click', $email['headers']['list-unsubscribe-post'] ?? null);
        $this->assertSame(1, \preg_match('#<(https?://[^>]+/v1/console/alerts/unsubscribe\?[^>]+)>#', (string) ($email['headers']['list-unsubscribe'] ?? ''), $header));
        $this->assertMatchesRegularExpression('#>Privacy</a></td>\s*<td[^>]*><div[^>]*>\|</div></td><td><a href="[^"]*/auth/alerts/unsubscribe\?token=[^"]+">Unsubscribe</a></td>#', (string) $email['html']);
        $this->assertStringNotContainsString('Stop all usage alert emails', (string) $email['html']);
        $this->assertStringContainsString('Pause this monitor', (string) $email['html']);
        \parse_str((string) \parse_url(\html_entity_decode($header[1]), PHP_URL_QUERY), $query);
        $token = (string) $query['token'];

        // Paused, so only the test evaluates it from here on.
        $this->assertSame(200, $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), ['enabled' => false])['headers']['status-code']);
        \sleep(2);

        // One click from the mail client, as RFC 8058 describes it.
        $unsubscribed = $this->client->call(Client::METHOD_POST, '/console/alerts/unsubscribe?project=console&token=' . \urlencode($token), [
            'content-type' => 'application/x-www-form-urlencoded',
        ], ['List-Unsubscribe' => 'One-Click']);
        $this->assertSame(204, $unsubscribed['headers']['status-code']);

        // The page the email links to reads what it may stop, and what is stopped already, with the token alone.
        $page = $this->unsubscribe(Client::METHOD_GET, $token);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame([
            'monitorName' => $name,
            'projectName' => $this->getProject()['name'],
            'type' => 'usage',
            'optOut' => true,
            'monitor' => true,
            'all' => false,
        ], $page['body']);

        // Another monitor, not unsubscribed from. Unsubscribing a monitor stops its pushes too.
        $other = $this->createPausedMonitor('Other ' . \uniqid());
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE], $this->ownerChannels($monitorId, $root['$id']));
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE, NOTIFICATION_TYPE_EMAIL, NOTIFICATION_TYPE_PUSH], $this->ownerChannels($other, $root['$id']));

        // The same token stops every usage alert email from the page; console notifications and pushes stay.
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $token, 'all')['headers']['status-code']);
        $this->assertTrue($this->unsubscribe(Client::METHOD_GET, $token)['body']['all']);
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE, NOTIFICATION_TYPE_PUSH], $this->ownerChannels($other, $root['$id']));

        // Undo restores each, with the same token.
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $token, 'all')['headers']['status-code']);
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE, NOTIFICATION_TYPE_EMAIL, NOTIFICATION_TYPE_PUSH], $this->ownerChannels($other, $root['$id']));
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE], $this->ownerChannels($monitorId, $root['$id']));
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $token)['headers']['status-code']);
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE, NOTIFICATION_TYPE_EMAIL, NOTIFICATION_TYPE_PUSH], $this->ownerChannels($monitorId, $root['$id']));
        $this->assertSame(['monitor' => false, 'all' => false], \array_intersect_key($this->unsubscribe(Client::METHOD_GET, $token)['body'], ['monitor' => 0, 'all' => 0]));

        // Another project's monitor of the same ID is a different monitor: unsubscribing from this one leaves it alone.
        $unsubscribe = new Unsubscribe([System::getEnv('_APP_OPENSSL_KEY_V1')]);
        $projectScope = $this->projectInternalId($this->getProject()['$id']);
        $twin = $this->getProject(true);
        $this->assertSame(201, $this->callAlerts(Client::METHOD_POST, '/monitors/usage', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $twin['$id'],
            'x-appwrite-key' => $twin['apiKey'],
        ], [
            'monitorId' => $monitorId,
            'name' => 'Twin ' . $name,
            'rules' => [Query::greaterThan('network.outbound', 10)->toString()],
            'enabled' => false,
        ])['headers']['status-code']);
        $twinToken = $unsubscribe->token($root['$id'], $monitorId, 'usage', $this->projectInternalId($twin['$id']));
        $this->assertSame('Twin ' . $name, $this->unsubscribe(Client::METHOD_GET, $twinToken)['body']['monitorName']);
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $token)['headers']['status-code']);
        $this->assertTrue($this->unsubscribe(Client::METHOD_GET, $token)['body']['monitor']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $twinToken)['body']['monitor']);
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $token)['headers']['status-code']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $token)['body']['monitor']);

        // A link sent before monitor IDs were scoped names the monitor by its chosen ID alone, and reaches the oldest monitor holding it.
        $legacy = fn (string $userId): string => (new JWT(System::getEnv('_APP_OPENSSL_KEY_V1'), 'HS256', ALERT_UNSUBSCRIBE_TTL, 0))->encode([
            'userId' => $userId,
            'monitorId' => $monitorId,
            'type' => 'usage',
            'purpose' => 'alerts_unsubscribe',
        ]);
        $page = $this->unsubscribe(Client::METHOD_GET, $legacy($root['$id']));
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame($name, $page['body']['monitorName']);
        $this->assertFalse($page['body']['monitor']);
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $legacy($root['$id']))['headers']['status-code']);
        $this->assertTrue($this->unsubscribe(Client::METHOD_GET, $token)['body']['monitor']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $twinToken)['body']['monitor']);
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE], $this->ownerChannels($monitorId, $root['$id']));
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $legacy($root['$id']))['headers']['status-code']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $token)['body']['monitor']);

        /**
         * Test for FAILURE
         */
        // For someone outside the monitor's organization, a link names no monitor and stops none, scoped or not.
        $stranger = $this->client->call(Client::METHOD_POST, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => 'unique()',
            'email' => 'stranger-' . \uniqid() . '@localhost.test',
            'password' => 'password-' . \uniqid(), // pragma: allowlist secret
        ]);
        $this->assertSame(201, $stranger['headers']['status-code']);
        $strangerId = $stranger['body']['$id'];
        foreach ([
            'legacy' => $legacy($strangerId),
            'scoped' => $unsubscribe->token($strangerId, $monitorId, 'usage', $projectScope),
        ] as $case => $foreign) {
            $page = $this->unsubscribe(Client::METHOD_GET, $foreign);
            $this->assertSame(200, $page['headers']['status-code'], $case);
            $this->assertSame('', $page['body']['monitorName'], $case);
            $this->assertSame('', $page['body']['projectName'], $case);
            $this->assertFalse($page['body']['monitor'], $case);
            $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $foreign)['headers']['status-code'], $case);
        }
        $stored = null;
        $this->withFactory(function (object $factory) use ($strangerId, &$stored): void {
            $stored = $factory->platform()->getDocument('users', $strangerId)->getAttribute('alertsUnsubscribed', []);
        });
        $this->assertSame([], $stored);

        [$head, $claims, $signature] = \explode('.', $token);
        $forged = $head . '.' . \rtrim(\strtr(\base64_encode((string) \json_encode(['monitorId' => $other] + (array) \json_decode((string) \base64_decode(\strtr($claims, '-_', '+/')), true))), '+/', '-_'), '=') . '.' . $signature;
        foreach ([
            'tampered' => $forged,
            'expired' => $unsubscribe->token($root['$id'], $monitorId, 'usage', $projectScope, \time() - ALERT_UNSUBSCRIBE_TTL - 60),
            'another secret' => (new Unsubscribe(['another-secret']))->token($root['$id'], $monitorId, 'usage', $projectScope),
            'missing' => '',
        ] as $case => $invalid) {
            foreach ([Client::METHOD_GET, Client::METHOD_POST] as $method) {
                $refused = $this->unsubscribe($method, $invalid);
                $this->assertSame(401, $refused['headers']['status-code'], $case);
                $this->assertSame('user_invalid_token', $refused['body']['type'], $case);
            }
        }
        $scope = $this->unsubscribe(Client::METHOD_POST, $token, 'everything');
        $this->assertSame(400, $scope['headers']['status-code']);
        // None of them changed anything.
        $this->assertSame([NOTIFICATION_TYPE_CONSOLE, NOTIFICATION_TYPE_EMAIL, NOTIFICATION_TYPE_PUSH], $this->ownerChannels($other, $root['$id']));
    }

    public function testProjectUsersCannotSeeMonitorsOrAlerts(): void
    {
        $projectId = $this->getProject()['$id'];
        $client = ['origin' => 'http://localhost', 'content-type' => 'application/json', 'x-appwrite-project' => $projectId];
        $email = 'end-user-' . \uniqid() . '@localhost.test';
        $password = 'password-' . \uniqid(); // pragma: allowlist secret
        $this->assertSame(201, $this->client->call(Client::METHOD_POST, '/account', $client, ['userId' => 'unique()', 'email' => $email, 'password' => $password])['headers']['status-code']);
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $client, ['email' => $email, 'password' => $password]);
        $this->assertSame(201, $session['headers']['status-code']);
        $client['cookie'] = 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId];

        // A monitor that fires, so the realtime check below has an event to miss.
        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }
        $user = $this->getWebsocket(['account', 'documents', 'files'], ['origin' => 'http://localhost', 'cookie' => $client['cookie']], $projectId, timeout: 5);
        $this->assertSame('connected', \json_decode($user->receive(), true)['type']);
        $console = $this->getWebsocket(['console'], ['origin' => 'http://localhost', 'cookie' => 'a_session_console=' . $this->getRoot()['session']], 'console', timeout: 5);
        $this->assertSame('connected', \json_decode($console->receive(), true)['type']);

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Realtime ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];
        $firing = $this->waitForStatus($monitorId, 'firing');
        $event = 'monitors.' . $monitorId . '.alerts.' . $firing['alertId'] . '.create';

        /**
         * Test for SUCCESS
         */
        // The console's members get the alert live...
        $message = $this->receiveUntilEvent($console, fn (array $message): bool => \in_array($event, $message['data']['events'] ?? [], true));
        $this->assertSame($firing['alertId'], $message['data']['payload']['$id']);
        $console->close();

        /**
         * Test for FAILURE
         */
        // ...the project's own users never do.
        while (true) {
            try {
                $frame = \json_decode($user->receive(), true);
            } catch (TimeoutException) {
                break;
            }
            $this->assertNotContains($event, $frame['data']['events'] ?? [], 'A project user received an alert over realtime.');
        }
        $user->close();

        // Nor can they read monitors or alerts over the API.
        foreach (['/monitors', '/monitors/' . $monitorId, '/alerts', '/alerts/' . $firing['alertId']] as $path) {
            $response = $this->callAlerts(Client::METHOD_GET, $path, $client);
            $this->assertSame(401, $response['headers']['status-code'], $path);
        }
        $this->assertSame(401, $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $client)['headers']['status-code']);
        $this->assertSame('firing', $this->getMonitorBody($monitorId)['status']);
    }

    public function testUnsubscribeLinkOutlivesItsMonitor(): void
    {
        $root = $this->getRoot()['$id'];
        $monitorId = $this->createPausedMonitor('Deleted later ' . \uniqid());
        $token = (new Unsubscribe([System::getEnv('_APP_OPENSSL_KEY_V1')]))->token($root, $monitorId, 'usage', $this->projectInternalId($this->getProject()['$id']));
        $this->assertSame(204, $this->unsubscribe(Client::METHOD_POST, $token, 'all')['headers']['status-code']);

        $this->assertSame(204, $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $this->headers())['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        // The email outlives the monitor: its link still shows and undoes the type-wide opt-out.
        $page = $this->unsubscribe(Client::METHOD_GET, $token);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame('', $page['body']['monitorName']);
        $this->assertSame('usage', $page['body']['type']);
        $this->assertTrue($page['body']['optOut']);
        $this->assertTrue($page['body']['all']);

        $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $token, 'all')['headers']['status-code']);
        $this->assertFalse($this->unsubscribe(Client::METHOD_GET, $token)['body']['all']);
    }

    public function testConcurrentUnsubscribesAllHold(): void
    {
        $root = $this->getRoot()['$id'];
        $unsubscribe = new Unsubscribe([System::getEnv('_APP_OPENSSL_KEY_V1')]);
        $projectScope = $this->projectInternalId($this->getProject()['$id']);
        $monitorIds = \array_map(fn (int $i) => $this->createPausedMonitor('Concurrent ' . $i . ' ' . \uniqid()), \range(1, 12));
        // Each is stored under the ID the server keeps the monitor by.
        $entries = \array_map(fn (string $monitorId) => Monitors::id($projectScope, $monitorId), $monitorIds);

        /**
         * Test for SUCCESS
         */
        // Every opt-out sent at once is kept, none overwriting another.
        $multi = \curl_multi_init();
        $handles = [];
        foreach ($monitorIds as $monitorId) {
            $handle = \curl_init('http://appwrite.test/v1/console/alerts/unsubscribe?project=console');
            \curl_setopt_array($handle, [
                CURLOPT_POST => true,
                CURLOPT_HTTPHEADER => ['content-type: application/json', 'x-appwrite-project: console'],
                CURLOPT_POSTFIELDS => \json_encode(['token' => $unsubscribe->token($root, $monitorId, 'usage', $projectScope)]),
                CURLOPT_RETURNTRANSFER => true,
            ]);
            \curl_multi_add_handle($multi, $handle);
            $handles[] = $handle;
        }
        do {
            \curl_multi_exec($multi, $running);
            \curl_multi_select($multi);
        } while ($running > 0);
        foreach ($handles as $handle) {
            $this->assertSame(204, \curl_getinfo($handle, CURLINFO_RESPONSE_CODE));
            \curl_multi_remove_handle($multi, $handle);
        }
        \curl_multi_close($multi);

        $stored = [];
        $this->withFactory(function (object $factory) use ($root, &$stored): void {
            $stored = $factory->platform()->getDocument('users', $root)->getAttribute('alertsUnsubscribed', []);
        });
        $this->assertSame([], \array_values(\array_diff($entries, $stored)), 'An unsubscribe sent alongside others was lost.');

        // And resumed at once, every one of them goes.
        foreach ($monitorIds as $monitorId) {
            $this->assertSame(204, $this->unsubscribe(Client::METHOD_DELETE, $unsubscribe->token($root, $monitorId, 'usage', $projectScope))['headers']['status-code']);
        }
        $this->withFactory(function (object $factory) use ($root, &$stored): void {
            $stored = $factory->platform()->getDocument('users', $root)->getAttribute('alertsUnsubscribed', []);
        });
        $this->assertSame([], \array_values(\array_intersect($entries, $stored)));
    }

    public function testTransferredProjectAlertsItsNewOrganizationsOwners(): void
    {
        $console = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
        $project = $this->getProject(true);
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];
        $name = 'Transferred ' . \uniqid();

        // Created before the transfer, and paused until it, so it cannot fire for the old organization.
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $headers, [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
            'enabled' => false,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        // The destination has an owner the source organization does not.
        $destination = $this->createTeamFixture($console, [
            'teamId' => 'unique()',
            'name' => 'Destination ' . \uniqid(),
        ]);
        $this->assertSame(200, $destination['headers']['status-code']);
        $teamId = $destination['body']['$id'];

        $email = 'owner-' . \uniqid() . '@localhost.test';
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $console, [
            'email' => $email,
            'roles' => ['owner'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);
        $invite = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($email, function (array $email) {
            $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? ''));
        })['html']);
        $confirmed = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membership['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => $invite['userId'],
            'secret' => $invite['secret'],
        ]);
        $this->assertSame(200, $confirmed['headers']['status-code']);

        $transferred = $this->client->call(Client::METHOD_PATCH, '/projects/' . $project['$id'] . '/team', $console, [
            'teamId' => $teamId,
        ]);
        $this->assertSame(200, $transferred['headers']['status-code']);
        $this->assertSame($teamId, $transferred['body']['teamId']);

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $headers)['headers']['status-code']);
        }

        $resumed = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $headers, ['enabled' => true]);
        $this->assertSame(200, $resumed['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $this->waitForStatus($monitorId, 'firing', $headers);

        $alert = $this->getLastEmailByAddress($email, function (array $email) use ($name) {
            $this->assertStringStartsWith('[Firing] ' . $name . ' · ', $email['subject']);
        });
        // The alert names the organization the project moved to.
        $this->assertStringContainsString($destination['body']['name'], (string) $alert['html']);
    }

    public function testEachFiringOpensAnAlertThatOutlivesItsMonitor(): void
    {
        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'History ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'cooldown' => 300,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $first = $this->waitForStatus($monitorId, 'firing')['alertId'];
        $this->setThreshold($monitorId, 1e15);
        $this->waitForStatus($monitorId, 'ok');
        $this->setThreshold($monitorId, 0);
        $second = $this->waitForStatus($monitorId, 'firing')['alertId'];

        // A new firing is a new alert; the first one stays resolved.
        $this->assertNotSame($first, $second);
        $this->assertSame('resolved', $this->getAlert($first)['status']);

        $alerts = $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::orderAsc('$createdAt')->toString(),
        ]);
        $this->assertSame(2, $alerts['total']);
        $this->assertSame([$first, $second], \array_column($alerts['alerts'], '$id'));
        $this->assertSame(['resolved', 'firing'], \array_column($alerts['alerts'], 'status'));

        $resolved = $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('status', ['resolved'])->toString(),
        ]);
        $this->assertSame([$first], \array_column($resolved['alerts'], '$id'));

        // Deleting the monitor resolves the alert it was firing and keeps its history.
        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $kept = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()]);
        $this->assertSame(2, $kept['total']);
        $this->assertSame(['resolved', 'resolved'], \array_column($kept['alerts'], 'status'));
        $this->assertNotNull($this->getAlert($second)['resolvedAt']);

        // Maintenance removes resolved alerts once they are older than the retention.
        $retention = (int) System::getEnv('_APP_MAINTENANCE_RETENTION_ALERTS', '7776000');
        $this->withFactory(function (object $factory) use ($first, $retention): void {
            $factory->platform()->updateDocument('monitorAlerts', $first, new Document([
                'resolvedAt' => DateTime::addSeconds(new \DateTime(), -$retention - 3600),
            ]));
        });

        $stdout = '';
        $stderr = '';
        $code = Console::execute((new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'), '', $stdout, $stderr);
        $this->assertSame(0, $code, "Maintenance command failed with code {$code}: {$stderr} ({$stdout})");

        $this->assertEventually(function () use ($first) {
            $gone = $this->callAlerts(Client::METHOD_GET, '/alerts/' . $first, $this->headers());
            $this->assertSame(404, $gone['headers']['status-code']);
        }, 30_000, 1_000);
        $this->assertSame($second, $this->getAlert($second)['$id']);

        /**
         * Test for FAILURE
         */
        $missing = $this->callAlerts(Client::METHOD_GET, '/alerts/missing', $this->headers());
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('alert_not_found', $missing['body']['type']);

        $other = $this->getProject(true);
        $foreign = $this->callAlerts(Client::METHOD_GET, '/alerts/' . $first, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $other['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ]);
        $this->assertSame(404, $foreign['headers']['status-code']);
    }

    public function testOverlappingEvaluationsOpenOneAlert(): void
    {
        $monitorId = $this->createPausedMonitor('Overlapping ' . \uniqid());

        /**
         * Test for SUCCESS
         */
        $errors = [];
        $this->inCoroutine(function () use ($monitorId, &$errors): void {
            // Neither evaluation opens its alert until both have read the monitor
            // and found none open, as when two workers evaluate it at once.
            $barrier = new Channel(1);
            $arrivals = 0;
            $group = new WaitGroup();
            for ($i = 0; $i < 2; $i++) {
                $group->add();
                Coroutine::create(function () use ($monitorId, $barrier, &$arrivals, &$errors, $group): void {
                    try {
                        $held = $this->heldPlatform(function () use ($barrier, &$arrivals): void {
                            if (++$arrivals === 1) {
                                $barrier->pop(10);
                            } else {
                                $barrier->push(true);
                            }
                        });

                        $this->evaluateMonitor($held, $monitorId, 20);
                    } catch (\Throwable $error) {
                        $errors[] = $error;
                    } finally {
                        $group->done();
                    }
                });
            }
            $group->wait(30);
        });
        $this->assertSame([], \array_map(fn (\Throwable $error) => $error->getMessage(), $errors));

        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
        $this->assertSame('firing', $monitor['status']);
        $alerts = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()]);
        $this->assertSame(1, $alerts['total']);
        $this->assertSame([$monitor['alertId']], \array_column($alerts['alerts'], '$id'));
        $this->assertSame(['firing'], \array_column($alerts['alerts'], 'status'));

        // Recovering resolves the one alert, leaving nothing firing.
        $this->inCoroutine(fn () => $this->evaluateMonitor($this->platform(), $monitorId, 0));

        $alerts = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()]);
        $this->assertSame(['resolved'], \array_column($alerts['alerts'], 'status'));
    }

    public function testStaleEvaluationLeavesAResolvedFiringAlone(): void
    {
        $monitorId = $this->createPausedMonitor('Stale ' . \uniqid());

        /**
         * Test for SUCCESS
         */
        $errors = [];
        $this->inCoroutine(function () use ($monitorId, &$errors): void {
            // One evaluation reads the monitor and, before it opens its alert, another
            // opens that alert and a third resolves it.
            $arrived = new Channel(1);
            $release = new Channel(1);
            $group = new WaitGroup();
            $group->add();
            Coroutine::create(function () use ($monitorId, $arrived, $release, &$errors, $group): void {
                try {
                    $held = $this->heldPlatform(function () use ($arrived, $release): void {
                        $arrived->push(true);
                        $release->pop(30);
                    });
                    $this->evaluateMonitor($held, $monitorId, 20);
                } catch (\Throwable $error) {
                    $errors[] = $error;
                } finally {
                    $group->done();
                }
            });

            $arrived->pop(30);
            $this->evaluateMonitor($this->platform(), $monitorId, 20);
            $this->evaluateMonitor($this->platform(), $monitorId, 0);
            $release->push(true);
            $group->wait(30);
        });
        $this->assertSame([], \array_map(fn (\Throwable $error) => $error->getMessage(), $errors));

        // The late evaluation neither reopens the firing nor points the monitor at its resolved alert.
        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
        $this->assertSame('ok', $monitor['status']);
        $this->assertSame('', $monitor['alertId']);
        $alerts = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()]);
        $this->assertSame(['resolved'], \array_column($alerts['alerts'], 'status'));
    }

    public function testUnannouncedAlertResolvesWithItsMonitor(): void
    {
        $monitorId = $this->createPausedMonitor('Unannounced ' . \uniqid());

        /**
         * Test for SUCCESS
         */
        // The queue refuses the announcement: the alert is open, and the monitor keeps its old state.
        $this->assertSame('The notification for the alert was not accepted by the queue.', $this->evaluateRefused($monitorId));

        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
        $this->assertSame('ok', $monitor['status']);
        $this->assertSame('', $monitor['alertId']);
        $opened = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()])['alerts'];
        $this->assertSame(['firing'], \array_column($opened, 'status'));
        $this->assertSame([0], \array_column($opened, 'notifications'));

        // Usage recovers before the evaluation is retried.
        $this->inCoroutine(fn () => $this->evaluateMonitor($this->platform(), $monitorId, 0));

        $alert = $this->getAlert($opened[0]['$id']);
        $this->assertSame('resolved', $alert['status']);
        $this->assertNotNull($alert['resolvedAt']);
        $this->assertSame('ok', $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body']['status']);

        // Deleting the monitor resolves an alert it opened but never announced as well.
        $this->evaluateRefused($monitorId);
        $this->assertCount(1, $this->listAlertBodies([
            Query::equal('monitorId', [$monitorId])->toString(),
            Query::equal('status', ['firing'])->toString(),
        ])['alerts']);

        $deleted = $this->callAlerts(Client::METHOD_DELETE, '/monitors/' . $monitorId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $alerts = $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()]);
        $this->assertSame(2, $alerts['total']);
        $this->assertSame(['resolved', 'resolved'], \array_column($alerts['alerts'], 'status'));
    }

    public function testCooldownHoldsBackTeamNotificationsButNotEvents(): void
    {
        $webhook = $this->createAlertWebhook();
        $name = 'Flapping ' . \uniqid();

        for ($i = 0; $i < 5; $i++) {
            $this->assertSame(200, $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 0)->toString()],
            'window' => 3600,
            'cooldown' => 3600,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // The first firing and its resolution reach the team.
        $this->waitForStatus($monitorId, 'firing');
        $this->waitForEvent($webhook['path'], $monitorId, 'firing');
        $this->setThreshold($monitorId, 1e15);
        $this->waitForStatus($monitorId, 'ok');
        $this->waitForEvent($webhook['path'], $monitorId, 'resolved');

        // Firing again inside the cooldown is not sent to the team, and neither is its resolution...
        $this->setThreshold($monitorId, 0);
        $refiring = $this->waitForStatus($monitorId, 'firing');
        $this->setThreshold($monitorId, 1e15);
        $resolved = $this->waitForStatus($monitorId, 'ok');
        $this->assertSame($refiring['triggeredAt'], $resolved['triggeredAt']);

        // ...while every change is still an event.
        $this->assertEventually(function () use ($webhook, $monitorId) {
            $this->assertSame(['firing', 'resolved', 'firing', 'resolved'], $this->eventStatuses($webhook['path'], $monitorId));
        }, 60_000, 1_000);

        // Give the notifications worker time to deliver anything that was queued.
        \sleep(10);
        $this->assertSame(['firing' => 1, 'resolved' => 1], $this->teamNotifications($name));
    }

    public function testFiringThatOutlastsItsCooldownIsAnnounced(): void
    {
        // The test evaluates a paused monitor itself, at the times it chooses, so
        // the five-minute minimum cooldown passes without waiting for it.
        $monitorId = $this->createPausedMonitor('Sustained ' . \uniqid());
        $root = $this->getRoot()['$id'];
        $at = new \DateTimeImmutable();
        $sent = fn (array $messages): int => \count(\array_filter($messages, fn (NotificationMessage $message) => \in_array($root, \array_column($message->recipients, 'resourceId'), true)));

        /**
         * Test for SUCCESS
         */
        $this->inCoroutine(function () use ($monitorId, $at, $sent): void {
            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $at);
            $this->assertSame(1, $sent($messages), 'The first firing is announced.');

            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, 0, messages: $messages, now: $at->modify('+60 seconds'));
            $this->assertSame(1, $sent($messages), 'Its resolution is announced.');

            // Firing again inside the cooldown is held back from the team...
            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $at->modify('+120 seconds'));
            $this->assertSame(0, $sent($messages), 'A firing inside the cooldown was announced.');
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $at->modify('+240 seconds'));
            $this->assertSame(0, $sent($messages));

            // ...and announced by the first evaluation after the cooldown, while it still fires.
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $at->modify('+301 seconds'));
            $this->assertSame(1, $sent($messages), 'The firing that outlasted the cooldown was not announced.');
        });

        $monitor = $this->getMonitorBody($monitorId);
        $this->assertSame('firing', $monitor['status']);
        $this->assertSame(1, $this->getAlert($monitor['alertId'])['notifications']);
    }

    public function testAcknowledgedAlertStaysQuietWhenCooldownExpires(): void
    {
        $monitorId = $this->createPausedMonitor('Acknowledged in cooldown ' . \uniqid());
        $escalation = $this->callAlerts(Client::METHOD_POST, '/organization/escalations', $this->organizationHeaders($this->teamId()), [
            'escalationId' => 'unique()',
            'name' => 'Responders',
            'steps' => [['delay' => 0, 'roles' => ['owner']]],
        ]);
        $this->assertSame(201, $escalation['headers']['status-code']);
        $updated = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), ['escalationId' => $escalation['body']['$id']]);
        $this->assertSame(200, $updated['headers']['status-code']);

        $now = new \DateTimeImmutable();
        $this->inCoroutine(function () use ($monitorId, $now): void {
            $db = $this->platform();
            $this->evaluateMonitor($db, $monitorId, 20, now: $now);
            $this->evaluateMonitor($db, $monitorId, 0, now: $now->modify('+60 seconds'));
            $this->evaluateMonitor($db, $monitorId, 20, now: $now->modify('+120 seconds'));
        });
        $alertId = $this->getMonitorBody($monitorId)['alertId'];
        $this->updateAlert($alertId, true);
        $this->inCoroutine(function () use ($monitorId, $now): void {
            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $now->modify('+301 seconds'));
            $this->assertSame([], $messages);
        });
        $alert = $this->getAlert($alertId);
        $this->assertSame(0, $alert['escalationStep']);
        $this->assertNull($alert['escalatesAt']);
        $this->assertNotNull($this->updateAlert($alertId, false)['escalatesAt']);
    }

    public function testPausedMonitorIsNotEvaluatedUntilResumed(): void
    {
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Paused ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 1e15)->toString()],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $evaluated = $this->waitForEvaluation($monitorId, null);

        $paused = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), ['enabled' => false]);
        $this->assertSame(200, $paused['headers']['status-code']);
        // Let an evaluation already queued before the pause finish first.
        \sleep(2);
        $before = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body']['evaluatedAt'];

        // Several evaluation intervals pass without the paused monitor being checked.
        \sleep(20);
        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
        $this->assertSame($before, $monitor['evaluatedAt']);

        $resumed = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), ['enabled' => true]);
        $this->assertSame(200, $resumed['headers']['status-code']);
        $this->assertNotSame($evaluated, $this->waitForEvaluation($monitorId, $monitor['evaluatedAt']));
    }

    public function testDocumentsDBReadsReachTheirDatabaseMonitor(): void
    {
        // DocumentsDB reports reads as documentsdb.databases.operations.reads, so
        // a monitor on a DocumentsDB database must read that series, not the TablesDB one.
        $database = $this->client->call(Client::METHOD_POST, '/documentsdb', $this->headers(), [
            'databaseId' => 'unique()',
            'name' => 'Catalog',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $collection = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $databaseId . '/collections', $this->headers(), [
            'collectionId' => 'unique()',
            'name' => 'Products',
            'documentSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);
        $documents = '/documentsdb/' . $databaseId . '/collections/' . $collection['body']['$id'] . '/documents';

        $document = $this->client->call(Client::METHOD_POST, $documents, $this->headers(), [
            'documentId' => 'unique()',
            'data' => ['sku' => 'A1'],
        ]);
        $this->assertSame(201, $document['headers']['status-code']);

        for ($i = 0; $i < 3; $i++) {
            $this->assertSame(200, $this->client->call(Client::METHOD_GET, $documents . '/' . $document['body']['$id'], $this->headers())['headers']['status-code']);
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Catalog reads',
            'rules' => [
                Query::greaterThan('databases.operations.reads', 0)->toString(),
                Query::equal('resourceType', ['database'])->toString(),
                Query::equal('resourceId', [$databaseId])->toString(),
            ],
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $firing = $this->waitForStatus($created['body']['$id'], 'firing');
        $this->assertGreaterThanOrEqual(3, $firing['value']);
    }

    /**
     * Every metric a usage monitor accepts, written by its real writer in the
     * shape that writer records it, then read back by the alerts worker for a
     * monitor on each scope the metric supports. Producers build their usage
     * through the same listener, context or publisher calls as production, and
     * the rows reach ClickHouse through the StatsUsage and StatsResources
     * workers and the realtime concurrency sampler. The usage goes to a tenant
     * of its own, so the expected values are exact.
     *
     * Each case that a plausible wrong dimension would break is also read with
     * that dimension, and must then miss: the test cannot pass on a meter that
     * filters where the writer does not record.
     */
    public function testEveryMetricReadsWhatItsWriterRecords(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        $projectId = $this->getProject()['$id'];
        $resources = $this->createWatchedResources();
        $tenant = (string) \random_int(1_000_000_000, 9_999_999_999);
        $cases = [];
        $errors = [];

        // A monitor per case, created through the API before the coroutine the workers run in.
        $monitors = ['lag' => $this->createScopedMonitor(METRIC_NETWORK_REQUESTS, 'project', '')];
        foreach ($this->metricCases($resources, []) as $case => $expectation) {
            $monitors[$case] = $this->createScopedMonitor($expectation['metric'], $expectation['resourceType'], $expectation['resourceId']);
        }

        $this->inCoroutine(function () use ($projectId, $resources, $tenant, $monitors, &$cases, &$errors): void {
            try {
                global $register, $container;
                $authorization = new Authorization();
                $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);
                $authorization->skip(function () use ($factory, $container, $projectId, $resources, $tenant, $monitors, &$cases): void {
                    $platform = $factory->platform();
                    $project = $platform->getDocument('projects', $projectId);
                    $dbForProject = $factory->project($project);
                    /** @var Connection $connection */
                    $connection = $container->get('usageConnection');
                    // The project as the workers see it, but writing to a tenant of its own.
                    $isolated = new Document(['$sequence' => $tenant] + $project->getArrayCopy());

                    $written = new \DateTimeImmutable();
                    $this->writeEvents($project, $isolated, $resources, $dbForProject, $connection);
                    $gauges = $this->writeGauges($project, $isolated, $resources, $factory, $dbForProject, $platform, $connection);
                    $cases = $this->metricCases($resources, $gauges);

                    $worker = new class () extends Alerts {
                        public function read(Document $monitor, Document $project, Database $dbForProject, Connection $connection, \DateTimeImmutable $now): ?float
                        {
                            return $this->measure($monitor, $project, $dbForProject, $connection, $now);
                        }
                    };
                    // Evaluated once the lag has passed over everything written, as the scheduler would.
                    $lag = $this->usageLag();
                    $later = (new \DateTimeImmutable())->add(new \DateInterval('PT' . ($lag + 1) . 'S'));

                    // Usage still inside the lag is not read yet: evaluated as it is written, there is nothing to compare.
                    $projectScope = (string) $project->getSequence();
                    $requests = $platform->getDocument('monitors', Monitors::id($projectScope, $monitors['lag']));
                    $cases['lag'] = ['early' => $worker->read($requests, $isolated, $dbForProject, $connection, $written), 'late' => $worker->read($requests, $isolated, $dbForProject, $connection, $later)];

                    foreach ($cases as $case => &$expectation) {
                        if ($case === 'lag') {
                            continue;
                        }
                        $monitor = $platform->getDocument('monitors', Monitors::id($projectScope, $monitors[$case]));
                        $expectation['measured'] = $worker->read($monitor, $isolated, $dbForProject, $connection, $later);

                        if (isset($expectation['wrong'])) {
                            $registry = Config::getParam('alerts', []);
                            $scope = &$registry['metrics'][$expectation['metric']]['resources'][$expectation['resourceType']];
                            $scope = $expectation['wrong']($scope);
                            unset($scope);
                            $engine = $expectation['resourceType'] === 'database' ? (string) $dbForProject->getDocument('databases', $expectation['resourceId'])->getAttribute('type', '') : '';
                            $expectation['misread'] = (new Meter(new Tenant($connection->getUsage(), $tenant), $registry, $lag))->measure($monitor, $later, $engine);
                        }
                    }
                    unset($expectation);
                });
            } catch (\Throwable $error) {
                $errors[] = $error;
            }
        });

        if ($errors !== []) {
            throw $errors[0];
        }

        $alerts = Config::getParam('alerts', []);
        foreach ($alerts['metrics'] as $metric => $definition) {
            foreach (\array_keys($definition['resources']) as $resourceType) {
                $this->assertArrayHasKey("{$metric} on {$resourceType}", $cases, 'Every metric and scope a monitor accepts is proven against its writer');
            }
        }

        if ($this->usageLag() > 0) {
            $this->assertNull($cases['lag']['early'], 'Requests written inside the lag are not read yet');
        }
        $this->assertEqualsWithDelta(2.0, $cases['lag']['late'], 0.001, 'Requests are read once the lag has passed');
        unset($cases['lag']);

        /**
         * Test for SUCCESS
         */
        foreach ($cases as $case => $expectation) {
            // A reading of 0 still proves the scope: with no rows in its dimension the meter reads null.
            $this->assertNotNull($expectation['expected'], "{$case}: the writer recorded a reading. Storage rows: " . \json_encode($expectation['recorded']));
            $this->assertNotNull($expectation['measured'], "{$case}: the meter found the writer's rows");
            $this->assertEqualsWithDelta($expectation['expected'], $expectation['measured'], 0.001, $case);
            if (isset($expectation['wrong'])) {
                $misread = $expectation['misread'];
                $this->assertTrue($misread === null || \abs($misread - $expectation['expected']) > 0.001, "{$case}: reading it in another dimension must miss, read " . \var_export($misread, true));
            }
        }
    }

    /**
     * Without usage recorded for its window a monitor is not compared: an idle
     * project reads no data, not 0, so a `lessThan` monitor does not fire on it.
     * Once usage below the threshold is recorded, it does.
     */
    public function testMonitorWithoutUsageIsNotCompared(): void
    {
        if (System::getEnv('_APP_USAGE_STATS', 'enabled') === 'disabled') {
            $this->markTestSkipped('Usage stats are disabled on this stack');
        }

        // Nothing in this project sends messages, so the metric has no rows.
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Too few failures ' . \uniqid(),
            'rules' => [Query::lessThan(METRIC_MESSAGES_FAILED, 5)->toString()],
            'window' => 3600,
            'cooldown' => 300,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $first = $this->waitForEvaluation($monitorId, null);
        $this->waitForEvaluation($monitorId, $first);
        $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
        $this->assertSame('ok', $monitor['status']);
        $this->assertNull($monitor['value'], 'Evaluated without data, the monitor has no reading');
        $this->assertSame(0, $this->listAlertBodies([Query::equal('monitorId', [$monitorId])->toString()])['total']);

        // One failure, recorded where the messaging worker records it, before the lag.
        $at = (new \DateTimeImmutable())->sub(new \DateInterval('PT' . ($this->usageLag() + 30) . 'S'));
        $this->inCoroutine(function () use ($at): void {
            global $container;
            $project = $this->platform()->getDocument('projects', $this->getProject()['$id']);
            $usage = (new UsageContext())
                ->setResource(METRIC_MESSAGES_RESOURCE_TYPE)
                ->setResourceId(Id::unique())
                ->setResourceInternalId('1')
                ->addMetric(METRIC_MESSAGES_FAILED, 1);
            $stats = new StatsUsage();
            $stats->action(
                new Message(['pid' => \uniqid(), 'queue' => 'stats-usage', 'timestamp' => \time(), 'payload' => ['timestamp' => \gmdate('Y-m-d H:i:s', $at->getTimestamp())] + (new UsageMessage($project, $usage->getMetrics()))->toArray()]),
                ProjectContext::fromDocument($project),
                $container->get('usageConnection'),
            );
            // StatsUsage writes its batch on a timer.
            Coroutine::sleep(7);
        });

        $firing = $this->waitForStatus($monitorId, 'firing');
        $this->assertEqualsWithDelta(1.0, $firing['value'], 0.001);
    }

    /**
     * Deleting a bucket deletes the monitors scoped to it, resolving the alert
     * one has open and keeping it in the history.
     */
    public function testDeletingAResourceDeletesItsMonitors(): void
    {
        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $this->headers(), [
            'bucketId' => Id::unique(),
            'name' => 'Short-lived',
            'fileSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $bucketId = $bucket['body']['$id'];

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => 'Bucket storage ' . \uniqid(),
            'rules' => [
                Query::greaterThan(METRIC_STORAGE, 10)->toString(),
                Query::equal('resourceType', ['bucket'])->toString(),
                Query::equal('resourceId', [$bucketId])->toString(),
            ],
            'cooldown' => 300,
            'enabled' => false,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];
        $messages = [];
        $this->inCoroutine(function () use ($monitorId, &$messages): void {
            $platform = $this->platform();
            global $register;
            $dbForProject = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization(false))->project($platform->getDocument('projects', $this->getProject()['$id']));
            $this->evaluateMonitor($platform, $monitorId, 20, messages: $messages, dbForProject: $dbForProject);
        });
        $alertId = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body']['alertId'];
        $this->assertNotEmpty($alertId);
        $this->assertSame('firing', $this->getAlert($alertId)['status']);
        // The email names the watched resource by its type and name, not its raw type and ID.
        $this->assertNotEmpty($messages);
        $body = $messages[0]->body;
        $this->assertMatchesRegularExpression('#<td[^>]*>Bucket</td><td[^>]*>Short-lived</td>#', $body);
        $this->assertStringNotContainsString('bucket ' . $bucketId, \strtolower($body));

        $deleted = $this->client->call(Client::METHOD_DELETE, '/storage/buckets/' . $bucketId, $this->headers());
        $this->assertSame(204, $deleted['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $this->assertEventually(function () use ($monitorId) {
            $this->assertSame(404, $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['headers']['status-code']);
        }, self::TIMEOUT_MS, 1_000);
        $alert = $this->getAlert($alertId);
        $this->assertSame('resolved', $alert['status']);
        $this->assertNotNull($alert['resolvedAt']);
    }

    /**
     * The resources monitors are scoped to: a bucket holding a file, a TablesDB
     * database with a row and a DocumentsDB database with a collection, a
     * function, a site, and users, one of them active this month.
     *
     * @return array<string, string> resource IDs by kind
     */
    private function createWatchedResources(): array
    {
        $headers = $this->headers();

        $bucket = $this->client->call(Client::METHOD_POST, '/storage/buckets', $headers, [
            'bucketId' => Id::unique(),
            'name' => 'Watched',
            'fileSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $bucket['headers']['status-code']);
        $file = $this->client->call(Client::METHOD_POST, '/storage/buckets/' . $bucket['body']['$id'] . '/files', ['content-type' => 'multipart/form-data'] + $headers, [
            'fileId' => Id::unique(),
            'file' => new \CURLFile((string) \realpath(__DIR__ . '/../../../resources/logo.png'), 'image/png', 'logo.png'),
        ]);
        $this->assertSame(201, $file['headers']['status-code']);

        $tables = $this->client->call(Client::METHOD_POST, '/tablesdb', $headers, ['databaseId' => Id::unique(), 'name' => 'Ledger']);
        $this->assertSame(201, $tables['headers']['status-code']);
        $table = $this->client->call(Client::METHOD_POST, '/tablesdb/' . $tables['body']['$id'] . '/tables', $headers, [
            'tableId' => Id::unique(),
            'name' => 'Entries',
            'rowSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $table['headers']['status-code']);
        // A row, so the table has pages for the sweep to measure.
        $entries = '/tablesdb/' . $tables['body']['$id'] . '/tables/' . $table['body']['$id'];
        $column = $this->client->call(Client::METHOD_POST, $entries . '/columns/integer', $headers, ['key' => 'amount', 'required' => true]);
        $this->assertSame(202, $column['headers']['status-code']);
        $this->assertEventually(function () use ($entries, $headers) {
            $column = $this->client->call(Client::METHOD_GET, $entries . '/columns/amount', $headers);
            $this->assertSame('available', $column['body']['status'] ?? null);
        });
        $row = $this->client->call(Client::METHOD_POST, $entries . '/rows', $headers, ['rowId' => Id::unique(), 'data' => ['amount' => 1]]);
        $this->assertSame(201, $row['headers']['status-code']);

        $documents = $this->client->call(Client::METHOD_POST, '/documentsdb', $headers, ['databaseId' => Id::unique(), 'name' => 'Catalog']);
        $this->assertSame(201, $documents['headers']['status-code']);
        $collection = $this->client->call(Client::METHOD_POST, '/documentsdb/' . $documents['body']['$id'] . '/collections', $headers, [
            'collectionId' => Id::unique(),
            'name' => 'Products',
            'documentSecurity' => false,
            'permissions' => [],
        ]);
        $this->assertSame(201, $collection['headers']['status-code']);

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Watched',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);
        $this->assertSame(201, $function['headers']['status-code']);

        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => Id::unique(),
            'name' => 'Watched',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
        ]);
        $this->assertSame(201, $site['headers']['status-code']);

        $user = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => \uniqid() . '@watched.test',
            'password' => 'password-watched',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        return [
            'bucket' => $bucket['body']['$id'],
            'tablesdb' => $tables['body']['$id'],
            'documentsdb' => $documents['body']['$id'],
            'function' => $function['body']['$id'],
            'site' => $site['body']['$id'],
            'user' => $user['body']['$id'],
        ];
    }

    /**
     * Publishes the usage each event metric's producer publishes, through the
     * StatsUsage worker, and samples realtime concurrency from its deltas.
     *
     * @param array<string, string> $resources
     */
    private function writeEvents(Document $project, Document $isolated, array $resources, Database $dbForProject, Connection $connection): void
    {
        $messages = [];
        $publisher = $this->createStub(UsagePublisher::class);
        $publisher->method('enqueue')->willReturnCallback(function (UsageMessage $message) use (&$messages): bool {
            $messages[] = $message->toArray();

            return true;
        });
        $listener = new UsageListener();
        $function = $dbForProject->getDocument('functions', $resources['function']);
        $site = $dbForProject->getDocument('sites', $resources['site'])->setAttribute('adapter', 'ssr');
        $request = function (int $inbound, int $outbound): array {
            $request = $this->createStub(Request::class);
            $request->method('getSize')->willReturn($inbound);
            $response = $this->createStub(Response::class);
            $response->method('getSize')->willReturn($outbound);

            return [$request, $response];
        };
        $publish = function (UsageContext $usage) use ($project, &$messages): void {
            $messages[] = (new UsageMessage($project, $usage->getMetrics()))->toArray();
        };

        // An API request: the listener meters it, the api shutdown fills the project in.
        [$apiRequest, $apiResponse] = $request(100, 1000);
        $api = new UsageContext();
        $listener->handle(new RequestCompleted($project->getArrayCopy(), $apiRequest, $apiResponse), $publisher, $api);
        $api->fillMissingResource('project', $project->getId(), (string) $project->getSequence());
        $publish($api);

        // A request the router served from a site.
        [$siteRequest, $siteResponse] = $request(200, 2000);
        $siteTraffic = new UsageContext();
        $listener->handle(new RequestCompleted($project->getArrayCopy(), $siteRequest, $siteResponse, ['resourceType' => 'sites', 'resourceInternalId' => (string) $site->getSequence()]), $publisher, $siteTraffic);
        $publish($siteTraffic);

        // Two function executions and one SSR site execution.
        foreach ([[$function, 'functions', 1.5], [$function, 'functions', 1.5], [$site, 'sites', 2.0]] as [$resource, $type, $duration]) {
            $listener->handle(new ExecutionCompleted(
                execution: ['resourceType' => $type, 'resourceInternalId' => (string) $resource->getSequence(), 'duration' => $duration],
                project: $project->getArrayCopy(),
                spec: ['memory' => 512, 'cpus' => 1],
                resource: $resource->getArrayCopy(),
            ), $publisher, new UsageContext());
        }

        // A two-second build each for the function and the site, on the default specification.
        foreach ([[$function, 'functions'], [$site, 'sites']] as [$resource, $type]) {
            BuildUsage::publish(new UsageContext(), (clone $resource)->setAttribute('buildSpecification', APP_COMPUTE_SPECIFICATION_DEFAULT), new Document([
                'resourceType' => $type,
                'status' => 'ready',
                'buildDuration' => 2,
                'buildStartedAt' => DateTime::now(),
                'buildSize' => 1024,
            ]), $project, $publisher);
        }

        // The videos worker settles one rendition and fails another, three seconds of encoding each.
        foreach ([METRIC_RENDITIONS_SUCCESS, METRIC_RENDITIONS_FAILED] as $outcome) {
            $publish((new UsageContext())
                ->setService('videos')
                ->setResource('video')
                ->setResourceInternalId('1')
                ->addMetric($outcome, 1)
                ->addMetric(METRIC_RENDITIONS, 1)
                ->addMetric(METRIC_VIDEOS_STORAGE, 2048)
                ->addMetric(METRIC_RENDITIONS_COMPUTE, 3000)
                ->addMetric(METRIC_EXECUTIONS_MB_SECONDS, 3072));
        }

        // Document and row routes meter operations on their database, under its engine's name.
        foreach ([['tablesdb', '', 5, 2], ['documentsdb', DATABASE_TYPE_DOCUMENTSDB . '.', 3, 1]] as [$kind, $prefix, $reads, $writes]) {
            $database = $dbForProject->getDocument('databases', $resources[$kind]);
            $publish((new UsageContext())
                ->setResource('database')
                ->setResourceId($database->getId())
                ->setResourceInternalId((string) $database->getSequence())
                ->addMetric($prefix . METRIC_DATABASES_OPERATIONS_READS, $reads)
                ->addMetric($prefix . METRIC_DATABASES_OPERATIONS_WRITES, $writes));
        }

        // The webhooks worker, per delivery.
        foreach ([METRIC_WEBHOOKS_SENT, METRIC_WEBHOOKS_SENT, METRIC_WEBHOOKS_SENT, METRIC_WEBHOOKS_FAILED] as $outcome) {
            $publish((new UsageContext())->setResource('webhook')->setResourceInternalId('1')->addMetric($outcome, 1));
        }

        // The messaging worker, per batch.
        $publish((new UsageContext())
            ->setResource(METRIC_MESSAGES_RESOURCE_TYPE)
            ->setResourceId(Id::unique())
            ->setResourceInternalId('1')
            ->addMetric(METRIC_MESSAGES_SENT, 5)
            ->addMetric(METRIC_MESSAGES_FAILED, 2)
            ->addMetric(\str_replace('{type}', MESSAGE_TYPE_SMS, METRIC_MESSAGES_TYPE_SENT), 5));

        // Request-scoped metrics: a phone OTP and two screenshots.
        foreach ([[METRIC_AUTH_METHOD_PHONE, 1], [METRIC_AVATARS_SCREENSHOTS_GENERATED, 2]] as [$metric, $value]) {
            $publish((new UsageContext())->addMetric($metric, $value)->fillMissingResource('project', $project->getId(), (string) $project->getSequence()));
        }

        // Realtime messages and their bytes, as triggerStats publishes them.
        $publish((new UsageContext())
            ->addMetric(METRIC_REALTIME_CONNECTIONS_MESSAGES_SENT, 4)
            ->addMetric(METRIC_REALTIME_INBOUND, 120)
            ->addMetric(METRIC_REALTIME_OUTBOUND, 480));

        // Realtime opens and closes, as triggerStats publishes them, inside the
        // last bucket the concurrency sampler has closed.
        $closed = \intdiv(\time() - REALTIME_CONCURRENCY_LAG_SECONDS, 300) * 300;
        $deltas = [];
        foreach ([1, 1, 1, -1] as $delta) {
            $deltas[] = ['timestamp' => \gmdate('Y-m-d H:i:s', $closed - 150)] + (new UsageMessage($project, (new UsageContext())->addMetric(METRIC_REALTIME_CONNECTIONS, $delta)->getMetrics()))->toArray();
        }

        $stats = new StatsUsage();
        foreach ([...$messages, ...$deltas] as $payload) {
            $stats->action(new Message(['pid' => \uniqid(), 'queue' => 'stats-usage', 'timestamp' => \time(), 'payload' => $payload]), new ProjectContext(id: $project->getId(), sequence: $isolated->getSequence()), $connection);
        }
        // StatsUsage writes its batch on a timer.
        Coroutine::sleep(7);

        // The stats-resources task samples every tenant; this one sees only the test's.
        $tenant = $isolated->getSequence();
        $scoped = new class ($connection->getUsage()->getAdapter(), $tenant) extends Usage {
            public function __construct(Adapter $adapter, private readonly string $tenant)
            {
                parent::__construct($adapter);
            }

            public function findAcrossTenants(array $queries = [], ?string $type = null): array
            {
                return \array_map(fn (Metric $row): Metric => $row->setAttribute('tenant', $this->tenant), $this->find($this->tenant, $queries, $type));
            }
        };
        $this->assertGreaterThan(0, (new Concurrency())->sample($scoped), 'The concurrency sampler writes a level for the test tenant');
    }

    /**
     * Runs the resource sweep over the project and writes its gauges to the
     * isolated tenant, as the stats-resources worker does.
     *
     * @param array<string, string> $resources
     * @return list<array<string, mixed>> the gauges the sweep recorded
     */
    private function writeGauges(Document $project, Document $isolated, array $resources, object $factory, Database $dbForProject, Database $platform, Connection $connection): array
    {
        // An active user, so monthly active users has someone to count.
        foreach ($dbForProject->find('users', [Query::limit(1)]) as $user) {
            $dbForProject->updateDocument('users', $user->getId(), new Document(['accessedAt' => DateTime::now()]));
        }

        // A deployment each for the function and the site, so their storage has bytes to report.
        foreach ([['functions', $resources['function']], ['sites', $resources['site']]] as [$collection, $resourceId]) {
            $resource = $dbForProject->getDocument($collection, $resourceId);
            $dbForProject->createDocument('deployments', new Document([
                '$id' => Id::unique(),
                'resourceType' => $collection,
                'resourceId' => $resource->getId(),
                'resourceInternalId' => (string) $resource->getSequence(),
                'type' => 'manual',
                'sourceSize' => 4096,
                'buildSize' => 1024,
            ]));
        }

        $getDatabasesDB = fn (Document $database): Database => $factory->tenant(
            $database->getAttribute('database', '') === '' ? new Document(['database' => $project->getAttribute('database', '')] + $database->getArrayCopy()) : $database,
            $project,
        );

        $sweep = new class () extends StatsResources {
            /**
             * @return array<int, array<string, mixed>>
             */
            public function sweep(Document $project, Database $dbForProject, Database $platform, callable $getDatabasesDB): array
            {
                return $this->count($project, $dbForProject, $platform, $getDatabasesDB);
            }
        };
        $gauges = $sweep->sweep($project, $dbForProject, $platform, $getDatabasesDB);

        $sweep->action(
            new Message(['pid' => \uniqid(), 'queue' => 'stats-resources', 'timestamp' => \time(), 'payload' => (new StatsResourcesMessage($isolated, $gauges))->toArray()]),
            $isolated,
            $dbForProject,
            $platform,
            $getDatabasesDB,
            $connection,
        );

        return $gauges;
    }

    /**
     * What each metric must read on each scope: the totals of the usage
     * {@see writeEvents} published, and for gauges the reading the sweep
     * recorded for that scope. `wrong` rewrites the scope into a dimension the
     * writer does not record.
     *
     * @param array<string, string> $resources
     * @param list<array<string, mixed>> $gauges
     * @return array<string, array{metric: string, resourceType: string, resourceId: string, expected: ?float, recorded: list<array<string, mixed>>, wrong?: \Closure(array<string, mixed>): array<string, mixed>}>
     */
    private function metricCases(array $resources, array $gauges): array
    {
        // The sweep's reading for a scope, or null when it recorded none.
        $gauge = function (string $metric, ?string $resourceType = null, ?string $resourceId = null) use ($gauges): ?float {
            foreach ($gauges as $row) {
                if ($row['metric'] === $metric && ($row['resourceType'] ?? null) === $resourceType && ($resourceId === null || ($row['resourceId'] ?? null) === $resourceId)) {
                    return (float) $row['value'];
                }
            }

            return null;
        };
        $sum = static fn (?float ...$readings): ?float => \in_array(null, $readings, true) ? null : \array_sum($readings);
        $project = $this->getProject()['$id'];
        $sms = \str_replace('{type}', MESSAGE_TYPE_SMS, METRIC_MESSAGES_TYPE_SENT);
        // The sweep records gauges by public ID only; events carry both IDs, so they go wrong by a resource type the writer never records.
        $byInternalId = static fn (array $scope): array => ['id' => 'resourceInternalId'] + $scope;
        $plural = static fn (array $scope): array => ['resourceType' => $scope['resourceType'] . 's'] + $scope;
        $taggedProject = static fn (array $scope): array => ['resourceType' => 'project'] + $scope;
        $oneEngine = static fn (array $scope): array => ['engines' => false] + $scope;
        $databaseStorage = $sum($gauge(METRIC_DATABASES_STORAGE, 'project'), $gauge(METRIC_DATABASES_STORAGE_DOCUMENTSDB, 'project'), $gauge(METRIC_DATABASES_STORAGE_VECTORSDB, 'project'));
        $collections = $sum($gauge(METRIC_COLLECTIONS, 'project'), $gauge(METRIC_COLLECTIONS_DOCUMENTSDB, 'project'), $gauge(METRIC_COLLECTIONS_VECTORSDB, 'project'));
        $documents = $sum($gauge(METRIC_DOCUMENTS, 'project'), $gauge(METRIC_DOCUMENTS_DOCUMENTSDB, 'project'), $gauge(METRIC_DOCUMENTS_VECTORSDB, 'project'));
        // A two-second build on the default specification, and the encoding of two renditions.
        $specification = Config::getParam('specifications')[APP_COMPUTE_SPECIFICATION_DEFAULT];
        $build = (int) ($specification['memory'] * 2 * (int) $specification['cpus']);
        $encoding = 1024 * 3 * 2;

        $cases = [
            [METRIC_NETWORK_REQUESTS, 'project', '', 2, $taggedProject],
            [METRIC_NETWORK_INBOUND, 'project', '', 300, $taggedProject],
            [METRIC_NETWORK_OUTBOUND, 'project', '', 3000, $taggedProject],
            ['network.bandwidth', 'project', '', 300 + 3000],
            [METRIC_EXECUTIONS, 'project', '', 3],
            [METRIC_EXECUTIONS, 'function', $resources['function'], 2, $plural],
            [METRIC_EXECUTIONS, 'site', $resources['site'], 1, $plural],
            [METRIC_EXECUTIONS_MB_SECONDS, 'project', '', 768 * 2 + 1024 + $encoding],
            [METRIC_EXECUTIONS_MB_SECONDS, 'function', $resources['function'], 768 * 2],
            [METRIC_EXECUTIONS_MB_SECONDS, 'site', $resources['site'], 1024],
            [\str_replace('{resourceType}', 'functions', METRIC_RESOURCE_TYPE_EXECUTIONS), 'project', '', 2],
            [\str_replace('{resourceType}', 'sites', METRIC_RESOURCE_TYPE_EXECUTIONS), 'project', '', 1],
            ['compute.mbSeconds', 'project', '', 768 * 2 + 1024 + $encoding + $build * 2],
            ['functions.mbSeconds', 'project', '', 768 * 2 + $build],
            ['sites.mbSeconds', 'project', '', 1024 + $build],
            [METRIC_REALTIME_CONNECTIONS, 'project', '', 2, $taggedProject],
            [METRIC_REALTIME_CONNECTIONS_MESSAGES_SENT, 'project', '', 4],
            ['realtime.bandwidth', 'project', '', 120 + 480],
            [METRIC_WEBHOOKS_SENT, 'project', '', 3],
            [METRIC_WEBHOOKS_FAILED, 'project', '', 1],
            [METRIC_WEBHOOKS, 'project', '', $gauge(METRIC_WEBHOOKS), $taggedProject],
            [METRIC_MAU, 'project', '', $gauge(METRIC_MAU), $taggedProject],
            [METRIC_AUTH_METHOD_PHONE, 'project', '', 1],
            // The isolated tenant has no earlier users reading, so every user counts as signed up in the window.
            [METRIC_USERS, 'project', '', $gauge(METRIC_USERS), $taggedProject],
            [METRIC_DATABASES_OPERATIONS_READS, 'project', '', 8, $oneEngine],
            [METRIC_DATABASES_OPERATIONS_READS, 'database', $resources['tablesdb'], 5, $plural],
            [METRIC_DATABASES_OPERATIONS_READS, 'database', $resources['documentsdb'], 3, $oneEngine],
            [METRIC_DATABASES_OPERATIONS_WRITES, 'project', '', 3, $oneEngine],
            [METRIC_DATABASES_OPERATIONS_WRITES, 'database', $resources['tablesdb'], 2, $plural],
            [METRIC_COLLECTIONS, 'project', '', $collections],
            [METRIC_COLLECTIONS, 'database', $resources['tablesdb'], $gauge(METRIC_COLLECTIONS, 'database', $resources['tablesdb']), $byInternalId],
            [METRIC_DOCUMENTS, 'project', '', $documents],
            [METRIC_DOCUMENTS, 'database', $resources['tablesdb'], $gauge(METRIC_DOCUMENTS, 'database', $resources['tablesdb']), $byInternalId],
            [METRIC_DATABASES_STORAGE, 'project', '', $databaseStorage],
            [METRIC_DATABASES_STORAGE, 'database', $resources['tablesdb'], $gauge(METRIC_DATABASES_STORAGE, 'database', $resources['tablesdb']), $byInternalId],
            [METRIC_STORAGE, 'project', '', $sum($gauge(METRIC_FILES_STORAGE, 'project', $project), $databaseStorage, $gauge(METRIC_DEPLOYMENTS_STORAGE, 'deployment', $project), $gauge(METRIC_BUILDS_STORAGE, 'build', $project))],
            [METRIC_STORAGE, 'bucket', $resources['bucket'], $gauge(METRIC_STORAGE, 'bucket', $resources['bucket']), $byInternalId],
            [METRIC_STORAGE, 'database', $resources['tablesdb'], $gauge(METRIC_STORAGE, 'database', $resources['tablesdb'])],
            [METRIC_STORAGE, 'function', $resources['function'], $gauge(METRIC_STORAGE, 'function', $resources['function'])],
            [METRIC_STORAGE, 'site', $resources['site'], $gauge(METRIC_STORAGE, 'site', $resources['site'])],
            [METRIC_FILES_STORAGE, 'project', '', $gauge(METRIC_FILES_STORAGE, 'project', $project)],
            [METRIC_MESSAGES_SENT, 'project', '', 5],
            [$sms, 'project', '', 5],
            [METRIC_MESSAGES_FAILED, 'project', '', 2],
            [METRIC_TOPICS, 'project', '', $gauge(METRIC_TOPICS), $taggedProject],
            [METRIC_AVATARS_SCREENSHOTS_GENERATED, 'project', '', 2],
            [METRIC_RENDITIONS_SUCCESS, 'project', '', 1],
            [METRIC_RENDITIONS_FAILED, 'project', '', 1],
            ['videos.mbSeconds', 'project', '', $encoding, $taggedProject],
            [METRIC_VIDEOS, 'project', '', $gauge(METRIC_VIDEOS), $taggedProject],
            [METRIC_VIDEOS_STORAGE, 'project', '', $gauge(METRIC_VIDEOS_STORAGE, 'project', $project)],
        ];

        $expectations = [];
        foreach ($cases as $case) {
            [$metric, $resourceType, $resourceId, $expected] = $case;
            $suffix = $resourceType === 'database' && $resourceId === $resources['documentsdb'] ? ' (documentsdb)' : '';
            $expectations["{$metric} on {$resourceType}{$suffix}"] = [
                'metric' => $metric,
                'resourceType' => $resourceType,
                'resourceId' => $resourceId,
                'expected' => $expected === null ? null : (float) $expected,
                // The sweep's database rows, to show why one is missing.
                'recorded' => \array_values(\array_filter($gauges, static fn (array $row): bool => \str_contains((string) $row['metric'], 'storage'))),
            ] + (isset($case[4]) ? ['wrong' => $case[4]] : []);
        }

        return $expectations;
    }

    /**
     * The lag the alerts worker reads usage behind, as it reads it.
     */
    private function usageLag(): int
    {
        $lag = System::getEnv('_APP_ALERTS_USAGE_LAG', '');

        return \is_numeric($lag) ? (int) $lag : ALERTS_USAGE_LAG_SECONDS;
    }

    /**
     * A paused monitor on one metric and scope, so the scheduler leaves it to the test.
     */
    private function createScopedMonitor(string $metric, string $resourceType, string $resourceId): string
    {
        $rules = [Query::greaterThan($metric, 0)->toString()];
        if ($resourceType !== 'project') {
            $rules[] = Query::equal('resourceType', [$resourceType])->toString();
            $rules[] = Query::equal('resourceId', [$resourceId])->toString();
        }

        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => "{$metric} on {$resourceType}",
            'rules' => $rules,
            'window' => 3600,
            'enabled' => false,
        ]);
        $this->assertSame(201, $created['headers']['status-code'], "{$metric} on {$resourceType}: " . \json_encode($created['body']));

        return $created['body']['$id'];
    }

    /**
     * @param callable(object): void $callback receives the registered `databaseFactory`, whose class an edition may replace
     */
    private function withFactory(callable $callback): void
    {
        $this->inCoroutine(function () use ($callback): void {
            global $register;
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization);

            $authorization->skip(fn () => $callback($factory));
        });
    }

    private function inCoroutine(callable $callback): void
    {
        if (Coroutine::getCid() >= 0) {
            $callback();
        } else {
            run($callback);
        }
    }

    /**
     * The platform database as the alerts worker sees it, with authorization off.
     */
    private function platform(): Database
    {
        global $register;

        return $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), new Authorization(false))->platform();
    }

    /**
     * The platform database, calling `$beforeAlertCreate` each time an alert is about to be created.
     */
    private function heldPlatform(callable $beforeAlertCreate): Database
    {
        $platform = $this->platform();
        $held = self::getStubBuilder(Database::class)
            ->disableOriginalConstructor()
            ->onlyMethods(['getDocument', 'findOne', 'find', 'createDocument', 'updateDocument'])
            ->getStub();
        $held->method('getDocument')->willReturnCallback(fn (mixed ...$arguments): Document => $platform->getDocument(...$arguments));
        $held->method('findOne')->willReturnCallback(fn (mixed ...$arguments): Document => $platform->findOne(...$arguments));
        $held->method('find')->willReturnCallback(fn (mixed ...$arguments): array => $platform->find(...$arguments));
        $held->method('updateDocument')->willReturnCallback(fn (mixed ...$arguments): Document => $platform->updateDocument(...$arguments));
        $held->method('createDocument')->willReturnCallback(function (string $collection, Document $document) use ($platform, $beforeAlertCreate): Document {
            if ($collection === 'monitorAlerts') {
                $beforeAlertCreate();
            }

            return $platform->createDocument($collection, $document);
        });

        return $held;
    }

    /**
     * A paused monitor the scheduler leaves alone, so only the test evaluates it.
     */
    private function createPausedMonitor(string $name): string
    {
        $created = $this->callAlerts(Client::METHOD_POST, '/monitors/usage', $this->headers(), [
            'monitorId' => 'unique()',
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 10)->toString()],
            'cooldown' => 300,
            'enabled' => false,
        ]);
        $this->assertSame(201, $created['headers']['status-code']);

        return $created['body']['$id'];
    }

    /**
     * The project's internal ID, which scopes its monitors' IDs and their unsubscribe tokens.
     */
    private function projectInternalId(string $projectId): string
    {
        $sequence = '';
        $this->withFactory(function (object $factory) use ($projectId, &$sequence): void {
            $sequence = (string) $factory->platform()->getDocument('projects', $projectId)->getSequence();
        });

        return $sequence;
    }

    /**
     * Runs the alerts worker's evaluation of the monitor against a measured value,
     * with a queue that accepts or refuses its announcements.
     */
    /**
     * @param list<NotificationMessage> $messages receives what the evaluation published
     * @param string|null $projectId the monitor's project, the test project when null
     */
    private function evaluateMonitor(Database $dbForPlatform, string $monitorId, float $value, bool $accepted = true, array &$messages = [], ?\DateTimeImmutable $now = null, ?Database $dbForProject = null, ?string $projectId = null): void
    {
        $publisher = $this->createStub(NotificationPublisher::class);
        $publisher->method('enqueue')->willReturnCallback(function (NotificationMessage $message) use ($accepted, &$messages): bool {
            $messages[] = $message;

            return $accepted;
        });

        $evaluator = new class () extends Alerts {
            public function evaluateNow(Document $monitor, Document $project, float $value, Database $dbForPlatform, NotificationPublisher $publisher, \DateTimeImmutable $now, ?Database $dbForProject): void
            {
                $events = new MockPublisher();
                $realtime = new class () extends Realtime {
                    public function trigger(): string|bool
                    {
                        return true;
                    }
                };

                $this->evaluate($monitor, $project, $value, $now, $dbForPlatform, $publisher, new Event($events), new Webhook($events), new FunctionPublisher($events, new Queue(Event::FUNCTIONS_QUEUE_NAME)), $realtime, [], $dbForProject);
            }
        };

        $project = $dbForPlatform->getDocument('projects', $projectId ?? $this->getProject()['$id']);
        $evaluator->evaluateNow(
            $dbForPlatform->getDocument('monitors', Monitors::id((string) $project->getSequence(), $monitorId)),
            $project,
            $value,
            $dbForPlatform,
            $publisher,
            $now ?? new \DateTimeImmutable(),
            $dbForProject,
        );
    }

    /**
     * Evaluates the monitor as firing while the queue refuses the announcement.
     *
     * @return string the error the evaluation failed with
     */
    private function evaluateRefused(string $monitorId): string
    {
        $message = '';
        $this->inCoroutine(function () use ($monitorId, &$message): void {
            try {
                $this->evaluateMonitor($this->platform(), $monitorId, 20, false);
            } catch (\RuntimeException $error) {
                $message = $error->getMessage();
            }
        });

        return $message;
    }

    /**
     * @return array<string, mixed>
     */
    private function getAlert(string $alertId): array
    {
        $response = $this->callAlerts(Client::METHOD_GET, '/alerts/' . $alertId, $this->headers());
        $this->assertSame(200, $response['headers']['status-code']);

        return $response['body'];
    }

    /**
     * @param array<string> $queries
     * @return array<string, mixed>
     */
    private function listAlertBodies(array $queries): array
    {
        $response = $this->callAlerts(Client::METHOD_GET, '/alerts', $this->headers(), ['queries' => $queries]);
        $this->assertSame(200, $response['headers']['status-code']);

        return $response['body'];
    }

    /**
     * @param array<string, string>|null $headers
     * @return array<string, mixed>
     */
    private function updateAlert(string $alertId, bool $acknowledged, ?array $headers = null): array
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/alerts/' . $alertId, $headers ?? $this->headers(), ['acknowledged' => $acknowledged]);
        $this->assertSame(200, $response['headers']['status-code'], \json_encode($response['body']));

        return $response['body'];
    }

    private function setThreshold(string $monitorId, float|int $threshold): void
    {
        $response = $this->callAlerts(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), [
            'rules' => [Query::greaterThan('network.outbound', $threshold)->toString()],
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
    }

    /**
     * @return array<string, mixed>
     */
    private function waitForStatus(string $monitorId, string $status, ?array $headers = null): array
    {
        $monitor = [];
        $headers ??= $this->headers();
        $this->assertEventually(function () use ($monitorId, $status, $headers, &$monitor) {
            $response = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($status, $response['body']['status'], 'Monitor ' . $monitorId . ' last evaluated as ' . \json_encode($response['body']));
            $monitor = $response['body'];
        }, self::TIMEOUT_MS, 2_000);

        return $monitor;
    }

    /**
     * Waits for the monitor to be evaluated after `$after` (any evaluation when null).
     */
    private function waitForEvaluation(string $monitorId, ?string $after): string
    {
        $evaluatedAt = '';
        $this->assertEventually(function () use ($monitorId, $after, &$evaluatedAt) {
            $monitor = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers())['body'];
            $this->assertNotNull($monitor['evaluatedAt']);
            $this->assertNotSame($after, $monitor['evaluatedAt']);
            $evaluatedAt = $monitor['evaluatedAt'];
        }, self::TIMEOUT_MS, 1_000);

        return $evaluatedAt;
    }

    /**
     * @return array<string, string>
     */
    private function consoleHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ];
    }

    /**
     * Invites a console user to the organization with `$roles` and confirms them:
     * a new one, or the one signed up with `$email`, who accepts with the `$session` headers
     * they are signed in with (accepting signed out takes their password away).
     *
     * @param list<string> $roles
     * @param array<string, string> $session
     * @return string the member's email
     */
    private function addMember(string $teamId, array $roles, ?string $email = null, array $session = []): string
    {
        $email ??= 'member-' . \uniqid() . '@localhost.test';
        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $this->consoleHeaders(), [
            'email' => $email,
            'roles' => $roles,
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);
        $invite = $this->extractQueryParamsFromEmailLink($this->getLastEmailByAddress($email, function (array $email) {
            $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? ''));
        })['html']);
        $confirmed = $this->client->call(Client::METHOD_PATCH, '/teams/' . $teamId . '/memberships/' . $membership['body']['$id'] . '/status', $session ?: [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => $invite['userId'],
            'secret' => $invite['secret'],
        ]);
        $this->assertSame(200, $confirmed['headers']['status-code']);

        return $email;
    }

    /**
     * The console session acting on the organization `$teamId`.
     *
     * @return array<string, string>
     */
    private function organizationHeaders(string $teamId): array
    {
        return [...$this->consoleHeaders(), 'x-appwrite-organization' => $teamId];
    }

    /**
     * The user ID of the organization's member signed up with `$email`.
     */
    private function memberId(string $teamId, string $email): string
    {
        $memberships = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $this->consoleHeaders(), [
            'queries' => [Query::limit(100)->toString()],
        ]);
        $this->assertSame(200, $memberships['headers']['status-code']);
        $userIds = \array_column(\array_filter($memberships['body']['memberships'], fn (array $membership) => $membership['userEmail'] === $email), 'userId');
        $this->assertCount(1, $userIds, $email);

        return \reset($userIds);
    }

    private function teamId(): string
    {
        return $this->client->call(Client::METHOD_GET, '/projects/' . $this->getProject()['$id'], $this->consoleHeaders())['body']['teamId'];
    }

    /**
     * Signs a new console user up with `$password`.
     *
     * @return array{'$id': string, email: string}
     */
    private function createConsoleUser(string $password): array
    {
        $email = 'devices-' . \uniqid() . '@localhost.test';
        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => 'unique()',
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        return ['$id' => $user['body']['$id'], 'email' => $email];
    }

    /**
     * Signs the console user in again, as a phone does, and registers the phone's push token.
     *
     * @return array{headers: array<string, string>, targetId: string, token: string}
     */
    private function createDevice(string $email, string $password, string $token): array
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ];
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code'], \json_encode($session['body']));
        $headers['cookie'] = 'a_session_console=' . $session['cookies']['a_session_console'];

        $target = $this->client->call(Client::METHOD_POST, '/account/targets/push', $headers, [
            'targetId' => 'unique()',
            'identifier' => $token,
        ]);
        $this->assertSame(201, $target['headers']['status-code'], \json_encode($target['body']));

        return ['headers' => $headers, 'targetId' => $target['body']['$id'], 'token' => $token];
    }

    /**
     * A new console user who joins the organization as an owner from a signed-in phone,
     * with `$prefs` as the alert push prefs of their account.
     *
     * @param array<string, mixed>|null $prefs
     * @return array{'$id': string, email: string, password: string, device: array{headers: array<string, string>, targetId: string, token: string}}
     */
    private function createMember(string $teamId, ?array $prefs = null): array
    {
        $password = 'password-' . \uniqid(); // pragma: allowlist secret
        $user = $this->createConsoleUser($password);
        $device = $this->createDevice($user['email'], $password, \bin2hex(\random_bytes(32)));
        // Accepted while signed in: accepting signed out proves the email and revokes the password.
        $this->addMember($teamId, ['owner'], $user['email'], $device['headers']);

        if ($prefs !== null) {
            $updated = $this->client->call(Client::METHOD_PATCH, '/account/prefs', $device['headers'], ['prefs' => ['beep' => $prefs]]);
            $this->assertSame(200, $updated['headers']['status-code'], \json_encode($updated['body']));
        }

        return [...$user, 'password' => $password, 'device' => $device];
    }

    /**
     * The pushes the mock push service received for `$token` with `$tag`, or with no tag when it is null, oldest first.
     *
     * @return list<array<string, mixed>>
     */
    private function pushes(string $token, ?string $tag): array
    {
        $pushes = [];
        // The .env points APNs and FCM at separate mock paths, so each push says which service carried it.
        foreach ([PushService::APNS->value => '/mock-push', PushService::FCM->value => '/mock-fcm'] as $service => $path) {
            foreach (\json_decode((string) \file_get_contents('http://request-catcher-webhook:5000/__find_request__?url=' . \urlencode($path)), true) ?: [] as $request) {
                $push = \json_decode($request['data'] ?? '{}', true) ?: [];
                if (\in_array($token, $push['to'] ?? [], true) && ($push['tag'] ?? $push['data']['tag'] ?? null) === $tag) {
                    $pushes[] = [...$push, 'service' => $service];
                }
            }
        }

        return $pushes;
    }

    /**
     * Waits for a push to `$token` with `$tag`, of an alert with `$status` when one is given.
     *
     * @param (callable(array<string, mixed>): bool)|null $match
     * @return array<string, mixed>
     */
    private function waitForPush(string $token, ?string $tag, ?string $status, ?callable $match = null): array
    {
        $found = [];
        $this->assertEventually(function () use ($token, $tag, $status, $match, &$found) {
            $pushes = \array_values(\array_filter(
                $this->pushes($token, $tag),
                fn (array $push) => ($status === null || ($push['data']['status'] ?? null) === $status) && ($match === null || $match($push)),
            ));
            $this->assertNotEmpty($pushes, "No push with tag {$tag} reached {$token}");
            $found = \end($pushes);
        }, 60_000, 1_000);

        return $found;
    }

    /**
     * Evaluates the paused monitor in-process against `$value`, and runs the notifications
     * worker `$times` over the push recipients among `$userIds`, as a redelivery would.
     *
     * @param list<string> $userIds
     */
    private function deliverPushes(string $monitorId, array $userIds, float $value, \DateTimeImmutable $at, int $times = 1): void
    {
        $this->inCoroutine(function () use ($monitorId, $userIds, $value, $at, $times): void {
            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, $value, messages: $messages, now: $at);

            $publicHostname = new PublicHostname(new PublicInternet(), new FixedLookup());
            $adapters = [];
            foreach (PushService::cases() as $service) {
                $adapter = (new Provider(new NoTelemetry(), $publicHostname))->internalPush($service);
                $this->assertInstanceOf(PushAdapter::class, $adapter, $service->variable() . ' is not set');
                $adapters[$service->value] = $adapter;
            }
            $project = $this->platform()->getDocument('projects', $this->getProject()['$id']);

            foreach ($messages as $message) {
                $payload = $message->toArray();
                $payload['recipients'] = \array_values(\array_filter(
                    $payload['recipients'],
                    fn (array $recipient) => $recipient['channel'] === NOTIFICATION_TYPE_PUSH && \in_array($recipient['resourceId'], $userIds, true),
                ));
                if ($payload['recipients'] === []) {
                    continue;
                }

                for ($i = 0; $i < $times; $i++) {
                    (new Notifications())->action(
                        new Message(['pid' => 'pid', 'queue' => 'v1-notifications', 'timestamp' => \time(), 'payload' => $payload]),
                        $project,
                        new Registry(),
                        $this->platform(),
                        [],
                        new HttpClient(new CurlAdapter()),
                        $publicHostname,
                        new NoTelemetry(),
                        $adapters,
                    );
                }
            }
        });
    }

    /**
     * Subjects of the alert emails `$address` received for the monitor named `$name`.
     *
     * @return list<string>
     */
    private function emailSubjects(string $address, string $name): array
    {
        $subjects = [];
        foreach (\json_decode((string) \file_get_contents('http://maildev:1080/email'), true) ?: [] as $email) {
            $to = \array_column($email['to'] ?? [], 'address');
            if (\in_array($address, $to, true) && \str_contains((string) ($email['subject'] ?? ''), ' ' . $name . ' · ')) {
                $subjects[] = (string) $email['subject'];
            }
        }

        return $subjects;
    }

    /**
     * Posts or deletes an unsubscribe with `$token`, as the console page does.
     *
     * @return array<string, mixed>
     */
    private function unsubscribe(string $method, string $token, ?string $scope = null): array
    {
        return $this->client->call($method, '/console/alerts/unsubscribe', [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], ['token' => $token] + ($scope === null ? [] : ['scope' => $scope]));
    }

    /**
     * The channels the alerts worker sends the user when the paused monitor
     * fires and resolves, evaluated in-process.
     *
     * @return list<string>
     */
    private function ownerChannels(string $monitorId, string $userId): array
    {
        $channels = [];
        $this->inCoroutine(function () use ($monitorId, $userId, &$channels): void {
            // Each check runs a day after the last, so the cooldown never holds the firing back.
            $at = new \DateTimeImmutable('+' . (++$this->checks) . ' days');
            $messages = [];
            $this->evaluateMonitor($this->platform(), $monitorId, 20, messages: $messages, now: $at);
            $this->evaluateMonitor($this->platform(), $monitorId, 0, messages: $messages, now: $at->modify('+1 minute'));
            foreach ($messages as $message) {
                foreach ($message->recipients as $recipient) {
                    if (($recipient['resourceId'] ?? '') === $userId) {
                        $channels[] = $recipient['channel'];
                    }
                }
            }
        });
        $channels = \array_values(\array_unique($channels));
        \sort($channels);

        return $channels;
    }

    /**
     * @return array<string, mixed>
     */
    private function getMonitorBody(string $monitorId): array
    {
        $response = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers());
        $this->assertSame(200, $response['headers']['status-code']);

        return $response['body'];
    }

    /**
     * A project webhook on `$events`, by default the firing and resolved ones, posting to a path of its own.
     *
     * @param list<string> $events
     * @return array{path: string, url: string, secret: string}
     */
    private function createAlertWebhook(array $events = ['monitors.*.alerts.*.create', 'monitors.*.alerts.*.update']): array
    {
        $path = '/alerts/' . \uniqid();
        $url = 'http://request-catcher-webhook:5000' . $path;
        $webhook = $this->client->call(Client::METHOD_POST, '/webhooks', $this->headers(), [
            'webhookId' => 'unique()',
            'name' => 'Alerts ' . $path,
            'events' => $events,
            'url' => $url,
            'tls' => false,
        ]);
        $this->assertSame(201, $webhook['headers']['status-code'], \json_encode($webhook['body']));

        return ['path' => $path, 'url' => $url, 'secret' => $webhook['body']['secret']];
    }

    /**
     * Alert statuses the monitor's events delivered to `$path`, oldest first. Every
     * webhook of the project gets every monitor's events, so they are told apart by the alert.
     * Delivery is at least once, so a repeat of an alert's `$id` and `status` is skipped, as a receiver would.
     *
     * @return list<string|null>
     */
    private function eventStatuses(string $path, string $monitorId): array
    {
        $statuses = [];
        $seen = [];
        foreach (\json_decode((string) \file_get_contents('http://request-catcher-webhook:5000/__find_request__?url=' . \urlencode($path)), true) ?: [] as $request) {
            $alert = \json_decode($request['data'] ?? '{}', true);
            if (($alert['monitorId'] ?? null) !== $monitorId) {
                continue;
            }

            $key = ($alert['$id'] ?? '') . ':' . ($alert['status'] ?? '');
            if (isset($seen[$key])) {
                continue;
            }

            $seen[$key] = true;
            $statuses[] = $alert['status'] ?? null;
        }

        return $statuses;
    }

    /**
     * Waits for the `$count`th event of the monitor's alerts with `$status` to reach `$path`.
     *
     * @return array<string, mixed> the request the catcher recorded, with its raw `body` and decoded `data`
     */
    /**
     * The delivery to `$path` of the alert's `$change` event, once it arrives.
     *
     * @return array<string, mixed>
     */
    private function waitForAcknowledgement(string $path, string $alertId, bool $acknowledged): array
    {
        $delivery = $this->getLastRequestForProject(
            $this->getProject()['$id'],
            self::REQUEST_TYPE_WEBHOOK,
            ['url' => $path],
            60,
            1_000,
            function (array $request) use ($alertId, $acknowledged) {
                $this->assertSame($alertId, $request['data']['$id'] ?? null);
                $this->assertContains('monitors.*.alerts.*.update', \explode(',', (string) ($request['headers']['X-Appwrite-Webhook-Events'] ?? '')));
                $this->assertSame($acknowledged, ($request['data']['acknowledgedAt'] ?? null) !== null);
            },
        );
        $this->assertNotSame([], $delivery, 'No ' . ($acknowledged ? 'acknowledgement' : 'undo') . " of alert {$alertId} reached {$path}");

        return $delivery;
    }

    private function waitForEvent(string $path, string $monitorId, string $status, int $count = 1): array
    {
        $this->assertEventually(function () use ($path, $monitorId, $status, $count) {
            $this->assertGreaterThanOrEqual($count, \count(\array_keys($this->eventStatuses($path, $monitorId), $status, true)), "No '{$status}' event of monitor {$monitorId} reached {$path}");
        }, 60_000, 1_000);

        return $this->getLastRequestForProject(
            $this->getProject()['$id'],
            self::REQUEST_TYPE_WEBHOOK,
            ['url' => $path],
            0,
            0,
            function (array $request) use ($monitorId, $status) {
                $this->assertSame($monitorId, $request['data']['monitorId'] ?? null);
                $this->assertSame($status, $request['data']['status'] ?? null);
            },
        );
    }

    /**
     * The message every email of the alert `$alertId` references, which mail clients thread them by.
     */
    private function threadReference(string $alertId): string
    {
        $address = System::getEnv('_APP_SYSTEM_EMAIL_ADDRESS', 'team@localhost.test');

        return '<alert.' . $alertId . '@' . \substr($address, (int) \strrpos($address, '@') + 1) . '>';
    }

    /**
     * How many firing and resolved notices of the monitor named `$name` the
     * organization's owner was sent, counted by email: the console keeps one
     * notification per alert, which each notice updates.
     *
     * @return array{firing: int, resolved: int}
     */
    private function teamNotifications(string $name): array
    {
        $subjects = $this->emailSubjects($this->getRoot()['email'], $name);

        return [
            'firing' => \count(\array_filter($subjects, fn (string $subject) => \str_starts_with($subject, '[Firing] ' . $name . ' · '))),
            'resolved' => \count(\array_filter($subjects, fn (string $subject) => \str_starts_with($subject, 'Re: [Firing] ' . $name . ' · '))),
        ];
    }

    /**
     * The owner's console notifications for the project about the monitor named `$name`.
     *
     * @return list<array<string, mixed>>
     */
    private function bellNotifications(string $name): array
    {
        return \array_values(\array_filter($this->bell(), fn (array $notification) => \str_contains($notification['title'], ' ' . $name . ' · ')));
    }

    /**
     * The organization owner's console notifications for the project, newest first.
     *
     * @return array<int, array<string, mixed>>
     */
    private function bell(): array
    {
        $bell = $this->client->call(Client::METHOD_GET, '/notifications', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
        ], [
            'queries' => [
                Query::equal('projectId', [$this->getProject()['$id']])->toString(),
                Query::orderDesc('$createdAt')->toString(),
                Query::limit(100)->toString(),
            ],
        ]);
        $this->assertSame(200, $bell['headers']['status-code']);

        return $bell['body']['notifications'];
    }
}
