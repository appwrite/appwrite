<?php

namespace Tests\E2E\Services\Alerts;

use Tests\E2E\Client;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\System\System;

trait AlertsBase
{
    public function testCreateUsageMonitor(): void
    {
        $name = 'Egress spike ' . \uniqid();
        $monitorId = 'egress-' . \uniqid();

        $created = $this->createMonitor([
            'monitorId' => $monitorId,
            'name' => $name,
            'rules' => [Query::greaterThan('network.outbound', 2.5e9)->toString()],
            'window' => 600,
            'cooldown' => 1800,
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(201, $created['headers']['status-code']);
        // The ID a project chose is the ID it reads back, whatever the server stores it under.
        $this->assertSame($monitorId, $created['body']['$id']);
        // A monitor only decides when to fire; delivery is up to project events and the team's notifications.
        $this->assertArrayNotHasKey('channels', $created['body']);
        $this->assertArrayNotHasKey('webhookUrl', $created['body']);
        $this->assertArrayNotHasKey('webhookSecret', $created['body']);

        $monitor = $this->getMonitor($monitorId);
        $this->assertSame(200, $monitor['headers']['status-code']);
        $this->assertSame($monitorId, $monitor['body']['$id']);
        $this->assertSame($name, $monitor['body']['name']);
        $this->assertSame('usage', $monitor['body']['type']);
        $this->assertSame($this->getProject()['$id'], $monitor['body']['projectId']);
        $this->assertSame('project', $monitor['body']['resourceType']);
        $this->assertSame($this->getProject()['$id'], $monitor['body']['resourceId']);
        $this->assertSame([Query::greaterThan('network.outbound', 2.5e9)->toString()], $monitor['body']['rules']);
        $this->assertSame(600, $monitor['body']['window']);
        $this->assertSame(1800, $monitor['body']['cooldown']);
        $this->assertTrue($monitor['body']['enabled']);
        $this->assertSame(['owner'], $monitor['body']['notify']);
        $this->assertSame('warning', $monitor['body']['severity']);
        $this->assertArrayNotHasKey('critical', $monitor['body']);
        $this->assertSame('ok', $monitor['body']['status']);
        $this->assertSame('', $monitor['body']['alertId']);
        $this->assertNull($monitor['body']['evaluatedAt']);
        $this->assertNull($monitor['body']['triggeredAt']);
    }

    public function testCreateDatabaseScopedMonitor(): void
    {
        $database = $this->client->call(Client::METHOD_POST, '/databases', $this->headers(), [
            'databaseId' => 'unique()',
            'name' => 'Monitored database',
        ]);
        $this->assertSame(201, $database['headers']['status-code']);
        $databaseId = $database['body']['$id'];

        $created = $this->createMonitor([
            'rules' => [
                Query::greaterThan('databases.operations.reads', 1000)->toString(),
                Query::equal('resourceType', ['database'])->toString(),
                Query::equal('resourceId', [$databaseId])->toString(),
            ],
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(201, $created['headers']['status-code']);
        $this->assertSame('database', $created['body']['resourceType']);
        $this->assertSame($databaseId, $created['body']['resourceId']);

        $list = $this->listMonitors([
            Query::equal('type', ['usage'])->toString(),
            Query::equal('resourceType', ['database'])->toString(),
            Query::equal('resourceId', [$databaseId])->toString(),
        ]);
        $this->assertSame(1, $list['body']['total']);
        $this->assertSame($created['body']['$id'], $list['body']['monitors'][0]['$id']);
    }

    public function testCreateMonitorFailures(): void
    {
        $before = $this->listMonitors()['body']['total'];

        /**
         * Test for FAILURE
         */
        $failures = [
            'metric not recorded for the resource' => [[
                Query::greaterThan('network.inbound', 1)->toString(),
                Query::equal('resourceType', ['bucket'])->toString(),
                Query::equal('resourceId', ['anything'])->toString(),
            ], "not recorded for resource type 'bucket'"],
            'unknown metric' => [[Query::greaterThan('functions.builds', 1)->toString()], 'which is not a metric'],
            'no comparison' => [[Query::equal('resourceType', ['bucket'])->toString()], 'needs one rule comparing a metric'],
            'two comparisons' => [[Query::greaterThan('files.storage', 1)->toString(), Query::lessThan('files.storage', 9)->toString()], 'one metric comparison'],
            'unsupported method' => [[Query::between('files.storage', 1, 2)->toString()], "uses 'between'"],
            'resource without its ID' => [[Query::greaterThan('databases.storage', 1)->toString(), Query::equal('resourceType', ['database'])->toString()], "A rule on 'resourceId' is required"],
            'not a query' => [['greaterThan(files.storage)'], 'is not a valid query'],
        ];
        foreach ($failures as $case => [$rules, $message]) {
            $refused = $this->createMonitor(['rules' => $rules]);
            $this->assertSame(400, $refused['headers']['status-code'], $case);
            $this->assertSame('monitor_rules_invalid', $refused['body']['type'], $case);
            $this->assertStringContainsString($message, $refused['body']['message'], $case);
        }

        $missing = $this->createMonitor(['rules' => [
            Query::greaterThan('storage', 1)->toString(),
            Query::equal('resourceType', ['bucket'])->toString(),
            Query::equal('resourceId', ['missing'])->toString(),
        ]]);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('monitor_resource_not_found', $missing['body']['type']);

        $window = $this->createMonitor(['window' => 59]);
        $this->assertSame(400, $window['headers']['status-code']);

        // Events report every change; the cooldown only spaces out the team's emails, at least five minutes apart.
        $cooldown = $this->createMonitor(['cooldown' => 0]);
        $this->assertSame(400, $cooldown['headers']['status-code']);

        // `notify` is a plain string array, so the server is what keeps it to organization roles.
        $role = $this->createMonitor(['notify' => ['guests']]);
        $this->assertSame(400, $role['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $role['body']['type']);

        $casing = $this->createMonitor(['notify' => ['Owner']]);
        $this->assertSame(400, $casing['headers']['status-code']);

        $escalation = $this->createMonitor(['escalationId' => '!bad']);
        $this->assertSame(400, $escalation['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $escalation['body']['type']);
        $this->assertStringContainsString('Valid chars', $escalation['body']['message']);

        $this->assertSame($before, $this->listMonitors()['body']['total']);

        $first = $this->createMonitor();
        $this->assertSame(201, $first['headers']['status-code']);

        $duplicate = $this->createMonitor(['monitorId' => $first['body']['$id'], 'name' => 'Duplicate']);
        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('monitor_already_exists', $duplicate['body']['type']);
        $this->assertSame($first['body']['name'], $this->getMonitor($first['body']['$id'])['body']['name']);

        $this->assertSame($before + 1, $this->listMonitors()['body']['total']);
    }

    public function testUpdateUsageMonitor(): void
    {
        $created = $this->createMonitor(['name' => 'Before', 'cooldown' => 900]);
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        $updated = $this->updateMonitor($monitorId, [
            'rules' => [Query::lessThanEqual('files.storage', 42)->toString()],
            'enabled' => false,
            'notify' => ['owner', 'developer'],
            'severity' => 'critical',
        ]);

        /**
         * Test for SUCCESS
         */
        $this->assertSame(200, $updated['headers']['status-code']);

        $monitor = $this->getMonitor($monitorId);
        $this->assertSame([Query::lessThanEqual('files.storage', 42)->toString()], $monitor['body']['rules']);
        $this->assertFalse($monitor['body']['enabled']);
        $this->assertSame(['owner', 'developer'], $monitor['body']['notify']);
        $this->assertSame('critical', $monitor['body']['severity']);
        $this->assertSame('Before', $monitor['body']['name']);
        $this->assertSame(900, $monitor['body']['cooldown']);

        $renamed = $this->updateMonitor($monitorId, ['name' => 'After ' . $monitorId]);
        $this->assertSame(200, $renamed['headers']['status-code']);

        // A PATCH sending only the name changes the name and keeps every field left out.
        $monitor = $this->getMonitor($monitorId);
        $this->assertSame('After ' . $monitorId, $monitor['body']['name']);
        $this->assertSame([Query::lessThanEqual('files.storage', 42)->toString()], $monitor['body']['rules']);
        $this->assertFalse($monitor['body']['enabled']);
        $this->assertSame(['owner', 'developer'], $monitor['body']['notify']);
        $this->assertSame('critical', $monitor['body']['severity']);
        $this->assertSame(900, $monitor['body']['cooldown']);
        $this->assertSame('', $monitor['body']['escalationId']);

        // An explicit null means the same as leaving the field out: the stored value stays.
        $nulls = $this->updateMonitor($monitorId, ['severity' => null, 'escalationId' => null, 'notify' => null, 'cooldown' => null]);
        $this->assertSame(200, $nulls['headers']['status-code']);
        $monitor = $this->getMonitor($monitorId);
        $this->assertSame('critical', $monitor['body']['severity']);
        $this->assertSame('', $monitor['body']['escalationId']);
        $this->assertSame(['owner', 'developer'], $monitor['body']['notify']);
        $this->assertSame(900, $monitor['body']['cooldown']);
        $this->assertSame('After ' . $monitorId, $monitor['body']['name']);

        $found = $this->listMonitors([Query::search('search', 'After ' . $monitorId)->toString()]);
        $this->assertSame([$monitorId], \array_column($found['body']['monitors'], '$id'));
        $this->assertSame('critical', $found['body']['monitors'][0]['severity']);
        $critical = $this->listMonitors([
            Query::search('search', 'After ' . $monitorId)->toString(),
            Query::equal('severity', ['critical'])->toString(),
        ]);
        $this->assertSame([$monitorId], \array_column($critical['body']['monitors'], '$id'));
        $warning = $this->listMonitors([
            Query::search('search', 'After ' . $monitorId)->toString(),
            Query::equal('severity', ['warning'])->toString(),
        ]);
        $this->assertSame([], $warning['body']['monitors']);

        // Clients on 2.7.x still send and read the `critical` flag `severity` replaced.
        $legacy = \array_merge($this->headers(), ['x-appwrite-response-format' => '2.7.0']);
        $older = $this->client->call(Client::METHOD_POST, '/monitors/usage', $legacy, [
            'monitorId' => 'unique()',
            'name' => 'Legacy ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 1000000)->toString()],
            'critical' => true,
        ]);
        $this->assertSame(201, $older['headers']['status-code']);
        $this->assertTrue($older['body']['critical']);
        $this->assertSame('critical', $this->getMonitor($older['body']['$id'])['body']['severity']);

        // Any `critical` other than true is dropped, so an older client cannot downgrade the severity.
        $kept = $this->client->call(Client::METHOD_PATCH, '/monitors/usage/' . $older['body']['$id'], $legacy, ['critical' => false]);
        $this->assertSame(200, $kept['headers']['status-code']);
        $this->assertTrue($kept['body']['critical']);
        $this->assertSame('critical', $this->getMonitor($older['body']['$id'])['body']['severity']);

        $raised = $this->createMonitor(['severity' => 'info']);
        $this->assertFalse($this->callAlerts(Client::METHOD_GET, '/monitors/' . $raised['body']['$id'], $legacy)['body']['critical']);
        $raised = $this->client->call(Client::METHOD_PATCH, '/monitors/usage/' . $raised['body']['$id'], $legacy, ['critical' => true]);
        $this->assertSame(200, $raised['headers']['status-code']);
        $this->assertTrue($raised['body']['critical']);
        $this->assertSame('critical', $this->getMonitor($raised['body']['$id'])['body']['severity']);

        // 2.8.0 clients get the current shape, with no `critical` flag.
        $current = \array_merge($this->headers(), ['x-appwrite-response-format' => '2.8.0']);
        $response = $this->callAlerts(Client::METHOD_GET, '/monitors/' . $raised['body']['$id'], $current);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('critical', $response['body']['severity']);
        $this->assertArrayNotHasKey('critical', $response['body']);

        /**
         * Test for FAILURE
         */
        $outside = $this->updateMonitor($monitorId, ['rules' => [
            Query::greaterThan('network.inbound', 1)->toString(),
            Query::equal('resourceType', ['bucket'])->toString(),
            Query::equal('resourceId', ['anything'])->toString(),
        ]]);
        $this->assertSame(400, $outside['headers']['status-code']);
        $this->assertSame('monitor_rules_invalid', $outside['body']['type']);

        $monitor = $this->getMonitor($monitorId);
        $this->assertSame('project', $monitor['body']['resourceType']);
        $this->assertSame([Query::lessThanEqual('files.storage', 42)->toString()], $monitor['body']['rules']);

        $cooldown = $this->updateMonitor($monitorId, ['cooldown' => 299]);
        $this->assertSame(400, $cooldown['headers']['status-code']);

        $role = $this->updateMonitor($monitorId, ['notify' => ['owner', 'users']]);
        $this->assertSame(400, $role['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $role['body']['type']);
        $this->assertSame(['owner', 'developer'], $this->getMonitor($monitorId)['body']['notify']);

        $escalation = $this->updateMonitor($monitorId, ['escalationId' => '!bad']);
        $this->assertSame(400, $escalation['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $escalation['body']['type']);
        $this->assertStringContainsString('Valid chars', $escalation['body']['message']);
        $this->assertSame('', $this->getMonitor($monitorId)['body']['escalationId']);

        $silenced = $this->updateMonitor($monitorId, ['notify' => []]);
        $this->assertSame([], $silenced['body']['notify']);

        $missing = $this->updateMonitor('missing', ['name' => 'Missing']);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('monitor_not_found', $missing['body']['type']);
    }

    public function testDeleteMonitor(): void
    {
        $created = $this->createMonitor();
        $this->assertSame(201, $created['headers']['status-code']);
        $monitorId = $created['body']['$id'];

        $deleted = $this->client->call(Client::METHOD_DELETE, '/monitors/' . $monitorId, $this->headers());

        /**
         * Test for SUCCESS
         */
        $this->assertSame(204, $deleted['headers']['status-code']);

        $monitor = $this->getMonitor($monitorId);
        $this->assertSame(404, $monitor['headers']['status-code']);
        $this->assertSame('monitor_not_found', $monitor['body']['type']);

        /**
         * Test for FAILURE
         */
        $again = $this->client->call(Client::METHOD_DELETE, '/monitors/' . $monitorId, $this->headers());
        $this->assertSame(404, $again['headers']['status-code']);
    }

    public function testListMonitors(): void
    {
        $name = 'Listed ' . \uniqid();
        $firstId = 'listed-' . \uniqid();
        $first = $this->createMonitor(['monitorId' => $firstId, 'name' => $name . ' one']);
        $second = $this->createMonitor(['name' => $name . ' two', 'rules' => [Query::greaterThan('files.storage', 1)->toString()], 'enabled' => false]);
        $this->assertSame(201, $first['headers']['status-code']);
        $this->assertSame(201, $second['headers']['status-code']);
        $this->assertSame($firstId, $first['body']['$id']);

        /**
         * Test for SUCCESS
         */
        $searched = $this->listMonitors([Query::search('search', $name)->toString()]);
        $this->assertSame(200, $searched['headers']['status-code']);
        $this->assertSame(2, $searched['body']['total']);

        $filtered = $this->listMonitors([
            Query::search('search', $name)->toString(),
            Query::equal('enabled', [false])->toString(),
        ]);
        $this->assertSame([$second['body']['$id']], \array_column($filtered['body']['monitors'], '$id'));

        $paged = $this->listMonitors([
            Query::search('search', $name)->toString(),
            Query::orderAsc('$sequence')->toString(),
            Query::cursorAfter(new Document(['$id' => $first['body']['$id']]))->toString(),
        ]);
        $this->assertSame([$second['body']['$id']], \array_column($paged['body']['monitors'], '$id'));

        // Filters and cursors take the chosen ID, not the one the server stores it under.
        $byId = $this->listMonitors([Query::equal('$id', [$firstId])->toString()]);
        $this->assertSame(200, $byId['headers']['status-code']);
        $this->assertSame(1, $byId['body']['total']);
        $this->assertSame([$firstId], \array_column($byId['body']['monitors'], '$id'));
        $this->assertSame($name . ' one', $byId['body']['monitors'][0]['name']);

        $after = $this->listMonitors([
            Query::search('search', $name)->toString(),
            Query::cursorAfter(new Document(['$id' => $firstId]))->toString(),
        ]);
        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertSame([$second['body']['$id']], \array_column($after['body']['monitors'], '$id'));

        $untotaled = $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers(), [
            'queries' => [Query::search('search', $name)->toString()],
            'total' => false,
        ]);
        $this->assertSame(0, $untotaled['body']['total']);
        $this->assertCount(2, $untotaled['body']['monitors']);

        /**
         * Test for FAILURE
         */
        $unknown = $this->listMonitors([Query::equal('channels', ['email'])->toString()]);
        $this->assertSame(400, $unknown['headers']['status-code']);

        // A monitor's metric lives in its rules, so it is not a filter.
        $metric = $this->listMonitors([Query::equal('metric', ['network.outbound'])->toString()]);
        $this->assertSame(400, $metric['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $metric['body']['type']);
        $this->assertStringContainsString('metric', (string) $metric['body']['message']);

        $cursor = $this->listMonitors([Query::cursorAfter(new Document(['$id' => 'missing']))->toString()]);
        $this->assertSame(400, $cursor['headers']['status-code']);
    }

    /**
     * Read requests of monitors, alerts and escalations go straight to Rust when the Rust endpoint is set.
     *
     * @param array<string, mixed> $headers
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    protected function callAlerts(string $method, string $path, array $headers, array $params = []): array
    {
        $rust = System::getEnv('_APP_E2E_RUST_ENDPOINT', '');
        if ($rust === '') {
            return $this->client->call($method, $path, $headers, $params);
        }

        $headers['host'] = (string) \parse_url($this->endpoint, PHP_URL_HOST);
        // A declined request must fail here instead of being served by the PHP fallback.
        $headers['x-appwrite-fallback'] = '1';
        $this->client->setEndpoint($rust);
        try {
            return $this->client->call($method, $path, $headers, $params);
        } finally {
            $this->client->setEndpoint($this->endpoint);
        }
    }

    /**
     * @return array<string, string>
     */
    protected function headers(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    protected function createMonitor(array $params = []): array
    {
        return $this->client->call(Client::METHOD_POST, '/monitors/usage', $this->headers(), \array_merge([
            'monitorId' => 'unique()',
            'name' => 'Monitor ' . \uniqid(),
            'rules' => [Query::greaterThan('network.outbound', 1000000)->toString()],
        ], $params));
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    protected function updateMonitor(string $monitorId, array $params): array
    {
        return $this->client->call(Client::METHOD_PATCH, '/monitors/usage/' . $monitorId, $this->headers(), $params);
    }

    /**
     * @return array<string, mixed>
     */
    protected function getMonitor(string $monitorId): array
    {
        return $this->callAlerts(Client::METHOD_GET, '/monitors/' . $monitorId, $this->headers());
    }

    /**
     * @param array<string> $queries
     * @return array<string, mixed>
     */
    protected function listMonitors(array $queries = []): array
    {
        return $this->callAlerts(Client::METHOD_GET, '/monitors', $this->headers(), [
            'queries' => $queries,
        ]);
    }

    /**
     * @param array<string> $queries
     * @return array<string, mixed>
     */
    protected function listAlerts(array $queries = []): array
    {
        return $this->callAlerts(Client::METHOD_GET, '/alerts', $this->headers(), [
            'queries' => $queries,
        ]);
    }
}
