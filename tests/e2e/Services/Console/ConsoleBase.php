<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Console;

use Appwrite\Platform\Modules\Project\Http\Project\OAuth2\Base as OAuth2Base;
use Tests\E2E\Client;
use Utopia\Config\Config;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Locale\Locale;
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

    public function testGetConsoleResource(): void
    {
        $projectId = $this->getProject()['$id'];
        if ($projectId !== 'console' && $this->getSide() === 'server') {
            $this->assertTakenRuleDomain($projectId);
        }

        $headers = $this->consoleReadHeaders(\array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $path = '/console/resources';
        $domain = \uniqid('available-') . '.example.com';
        $response = $this->client->call(Client::METHOD_GET, $path, $headers, ['type' => 'rules', 'value' => $domain]);

        if ($projectId !== 'console') {
            $this->assertSame(401, $response['headers']['status-code']);
            return;
        }

        $this->assertSame(204, $response['headers']['status-code']);
        foreach ([
            ['type' => 'rules', 'value' => 'https://example.com'],
            ['type' => 'rules', 'value' => \str_repeat('a', 257)],
            ['type' => 'unknown', 'value' => $domain],
            ['type' => 'rules'],
            ['value' => $domain],
        ] as $params) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers, $params);
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }
    }

    private function assertTakenRuleDomain(string $projectId): void
    {
        // Keep fixture writes on PHP while the Console read targets Rust.
        $fixture = clone $this->client;
        $session = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ];
        $admin = $session + ['x-appwrite-project' => $projectId, 'x-appwrite-mode' => 'admin'];
        $domain = \uniqid('taken-') . '.custom.localhost';
        $rule = $fixture->call(Client::METHOD_POST, '/proxy/rules/api', $admin, ['domain' => $domain]);
        $this->assertSame(201, $rule['headers']['status-code']);

        try {
            $headers = $this->consoleReadHeaders($session + ['x-appwrite-project' => 'console']);
            $response = $this->client->call(Client::METHOD_GET, '/console/resources', $headers, [
                'type' => 'rules',
                'value' => $domain,
            ]);
            $this->assertSame(409, $response['headers']['status-code']);
            $this->assertSame('resource_already_exists', $response['body']['type']);
        } finally {
            $deleted = $fixture->call(Client::METHOD_DELETE, '/proxy/rules/' . $rule['body']['$id'], $admin);
            $this->assertSame(204, $deleted['headers']['status-code']);
        }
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

    public function testListOAuth2ProviderPages(): void
    {
        $headers = $this->consoleReadHeaders([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);
        $path = '/console/oauth2-providers';
        $all = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $all['headers']['status-code']);

        $actions = OAuth2Base::getProviderActions();
        $expected = [];
        foreach (Config::getParam('oAuthProviders') as $id => $config) {
            if (isset($actions[$id]) && ($config['enabled'] ?? false) && !($config['mock'] ?? false)) {
                $expected[] = $id;
            }
        }
        $this->assertSame($expected, \array_column($all['body']['oAuth2Providers'], '$id'));
        $this->assertSame(\count($expected), $all['body']['total']);
        foreach ($all['body']['oAuth2Providers'] as $provider) {
            $this->assertNotEmpty($provider['parameters']);
            foreach ($provider['parameters'] as $parameter) {
                $this->assertSame(['$id', 'name', 'example', 'hint', 'type', 'values', 'max'], \array_keys($parameter));
            }
        }

        $queries = [Query::orderAsc('$id')->toString(), Query::limit(2)->toString()];
        $first = $this->client->call(Client::METHOD_GET, $path, $headers, ['queries' => $queries]);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertCount(2, $first['body']['oAuth2Providers']);
        [$start, $next] = $first['body']['oAuth2Providers'];

        $page = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'total' => false,
            'queries' => [...$queries, Query::cursorAfter(new Document(['$id' => $start['$id']]))->toString()],
        ]);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame(0, $page['body']['total']);
        $this->assertSame($next, $page['body']['oAuth2Providers'][0]);

        $missing = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [Query::cursorAfter(new Document(['$id' => \uniqid('missing')]))->toString()],
        ]);
        $this->assertSame(400, $missing['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $missing['body']['type']);
    }

    public function testGetDefaultEmailTemplate(): void
    {
        $headers = $this->consoleReadHeaders([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);
        $path = '/console/templates/email/';
        $french = new Locale('fr');
        $french->setFallback('en');
        foreach (Config::getParam('locale-templates')['email'] as $templateId) {
            $response = $this->client->call(Client::METHOD_GET, $path . $templateId, $headers, ['locale' => 'fr']);
            $this->assertSame(200, $response['headers']['status-code'], $templateId);
            $body = $response['body'];
            $this->assertSame($templateId, $body['templateId']);
            $this->assertSame('fr', $body['locale']);
            $this->assertSame($french->getText("emails.{$templateId}.subject"), $body['subject']);
            $this->assertNotEmpty($body['message']);
            foreach (['senderName', 'senderEmail', 'replyToEmail', 'replyToName'] as $field) {
                $this->assertSame('', $body[$field]);
            }
            if ($templateId === 'magicSession') {
                $this->assertStringContainsString('{{redirect}}', $body['message']);
                $this->assertStringNotContainsString('{{securityPhrase}}', $body['message']);
            }
        }

        $default = $this->client->call(Client::METHOD_GET, $path . 'verification', $headers);
        $this->assertSame(200, $default['headers']['status-code']);
        $this->assertSame(System::getEnv('_APP_LOCALE', 'en'), $default['body']['locale']);

        foreach (['unknown' => [], 'verification' => ['locale' => 'invalid']] as $templateId => $query) {
            $invalid = $this->client->call(Client::METHOD_GET, $path . $templateId, $headers, $query);
            $this->assertSame(400, $invalid['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $invalid['body']['type']);
        }
    }
}
