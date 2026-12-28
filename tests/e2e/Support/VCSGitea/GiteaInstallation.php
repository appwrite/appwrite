<?php

declare(strict_types=1);

namespace Tests\E2E\Support\VCSGitea;

use Tests\E2E\Client;
use Utopia\System\System;

/**
 * Connects a project to the Gitea of the `gitea` profile, the way a user does in the Console.
 */
trait GiteaInstallation
{
    // Admin user created by gitea-bootstrap (docker-compose.override.yml, `gitea` profile)
    private const GITEA_USERNAME = 'appwrite';
    private const GITEA_PASSWORD = 'password';

    private array $giteaCookies = [];

    /**
     * Walk the full OAuth2 dance against the local Gitea and return the
     * resulting installation, asserting every hop on the way.
     */
    private function createInstallationHelper(?string $projectId = null, ?array $headers = null, string $username = self::GITEA_USERNAME, string $password = self::GITEA_PASSWORD, bool $redirects = true): array
    {
        $projectId ??= $this->getProject()['$id'];
        $headers ??= $this->getHeaders();
        $consoleUrl = $this->settingsUrl($projectId);
        $callbackQuery = $this->authorizeGiteaHelper($projectId, $headers, $username, $password, $redirects);

        $callback = $this->client->call(Client::METHOD_GET, '/vcs/gitea/callback', \array_merge([
            'x-appwrite-project' => $projectId,
        ], $headers), [
            'code' => $callbackQuery['code'],
            'state' => $callbackQuery['state'],
        ], true, false);

        $this->assertEquals(301, $callback['headers']['status-code']);
        $this->assertEquals($consoleUrl, $callback['headers']['location'] ?? '');

        $installations = $this->client->call(Client::METHOD_GET, '/vcs/installations', \array_merge([
            'x-appwrite-project' => $projectId,
        ], $headers));

        $this->assertEquals(200, $installations['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $installations['body']['total']);

        foreach ($installations['body']['installations'] as $installation) {
            if ($installation['provider'] === 'gitea') {
                return $installation;
            }
        }

        $this->fail('Gitea installation not found in listInstallations.');
    }

    /**
     * Start a Gitea authorization and grant it, up to the redirect to the callback, without completing it.
     *
     * @param array<string, string> $headers
     * @return array{code: string, state: string}
     */
    private function authorizeGiteaHelper(string $projectId, array $headers, string $username = self::GITEA_USERNAME, string $password = self::GITEA_PASSWORD, bool $redirects = true): array
    {
        // Each dance starts from a fresh jar; Gitea reuses session cookies, so
        // a stale jar would silently keep the previous user logged in.
        /** @var array<string, string> $cookies */
        $cookies = [];
        $this->giteaCookies = $cookies;
        $consoleUrl = $this->settingsUrl($projectId);

        $authorize = $this->client->call(Client::METHOD_GET, '/vcs/gitea/authorize', \array_merge([
            'x-appwrite-project' => $projectId,
        ], $headers), $redirects ? [
            'success' => $consoleUrl,
            'failure' => $consoleUrl,
        ] : [], true, false);

        $this->assertEquals(301, $authorize['headers']['status-code']);

        $loginUrl = $authorize['headers']['location'] ?? '';
        $this->assertStringContainsString('/login/oauth/authorize', (string) $loginUrl);

        $query = [];
        \parse_str(\parse_url($loginUrl, PHP_URL_QUERY) ?: '', $query);
        $this->assertNotEmpty($query['client_id'] ?? '');
        $this->assertNotEmpty($query['redirect_uri'] ?? '');
        $this->assertNotEmpty($query['state'] ?? '');
        $this->assertSame('code', $query['response_type'] ?? '');

        // Location targets the browser-facing endpoint, unreachable in-container; reuse only its path and query
        $gitea = new Client();
        $gitea->setEndpoint(System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000'));

        $this->giteaCallHelper($gitea, Client::METHOD_GET, '/user/login');
        $this->assertNotEmpty($this->giteaCookies['_csrf'] ?? '', 'Gitea did not issue a CSRF cookie.');

        $login = $this->giteaCallHelper($gitea, Client::METHOD_POST, '/user/login', [
            '_csrf' => $this->giteaCookies['_csrf'],
            'user_name' => $username,
            'password' => $password,
        ]);
        $this->assertContains($login['headers']['status-code'], [302, 303], 'Gitea login failed.');
        $this->assertNotEmpty($this->giteaCookies['i_like_gitea'] ?? '', 'Gitea did not issue a session cookie.');

        // Gitea stores client_id, state and redirect_uri in the session here; the grant must match them
        $authorizePath = \parse_url($loginUrl, PHP_URL_PATH) . '?' . \parse_url($loginUrl, PHP_URL_QUERY);
        // Gitea fails when two processes create the first grant of a user and app at once
        $lock = \fopen(\sys_get_temp_dir() . '/gitea-grant.lock', 'c');
        \flock($lock, LOCK_EX);
        $consent = $this->giteaCallHelper($gitea, Client::METHOD_GET, $authorizePath);

        if (\in_array($consent['headers']['status-code'], [302, 303])) {
            // Already granted: Gitea redirects straight back with a code
            $redirect = $consent['headers']['location'] ?? '';
        } else {
            $this->assertEquals(200, $consent['headers']['status-code']);

            $grant = $this->giteaCallHelper($gitea, Client::METHOD_POST, '/login/oauth/grant', [
                '_csrf' => $this->giteaCookies['_csrf'],
                'client_id' => $query['client_id'],
                'state' => $query['state'],
                'scope' => $query['scope'] ?? '',
                'nonce' => '',
                'redirect_uri' => $query['redirect_uri'],
            ]);
            $this->assertEquals(303, $grant['headers']['status-code']);

            $redirect = $grant['headers']['location'] ?? '';
        }
        \flock($lock, LOCK_UN);

        $this->assertStringContainsString('/v1/vcs/gitea/callback', (string) $redirect);

        $callbackQuery = [];
        \parse_str(\parse_url($redirect, PHP_URL_QUERY) ?: '', $callbackQuery);
        $this->assertNotEmpty($callbackQuery['code'] ?? '');
        $this->assertNotEmpty($callbackQuery['state'] ?? '');

        return ['code' => (string) $callbackQuery['code'], 'state' => (string) $callbackQuery['state']];
    }

    // Client does not persist cookies between calls, so carry them manually and never follow redirects
    private function giteaCallHelper(Client $gitea, string $method, string $path, array $params = []): array
    {
        $headers = [];

        if (!empty($this->giteaCookies)) {
            $headers['cookie'] = \implode('; ', \array_map(
                fn (string $name) => $name . '=' . $this->giteaCookies[$name],
                \array_keys($this->giteaCookies)
            ));
        }

        if ($method !== Client::METHOD_GET) {
            $headers['content-type'] = 'application/x-www-form-urlencoded';
        }

        $response = $gitea->call($method, $path, $headers, $params, false, false);

        $this->giteaCookies = \array_merge($this->giteaCookies, $response['cookies']);

        return $response;
    }

    private function giteaApiHelper(string $method, string $path, array $params = [], string $username = self::GITEA_USERNAME): array
    {
        $gitea = new Client();
        $gitea->setEndpoint(System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000'));

        return $gitea->call($method, $path, [
            'content-type' => 'application/json',
            'authorization' => 'Basic ' . \base64_encode($username . ':' . self::GITEA_PASSWORD),
        ], $params);
    }

    private function settingsUrl(string $projectId): string
    {
        return "http://localhost/projects/{$projectId}/settings";
    }

    private function createGiteaUserHelper(string $username, string $password): void
    {
        $response = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/admin/users', [
            'username' => $username,
            'email' => $username . '@localhost.test',
            'password' => $password,
            // Defaults to true, which redirects the OAuth2 authorize to the change-password page
            'must_change_password' => false,
        ]);

        // 422 means the user survived a previous run; the Gitea volume persists.
        $this->assertContains($response['headers']['status-code'], [201, 422], \json_encode($response['body']));
    }
}
