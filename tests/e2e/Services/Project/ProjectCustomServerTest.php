<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Project;

use Appwrite\Extend\Exception;
use Appwrite\Tests\Async\Exceptions\Critical;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

final class ProjectCustomServerTest extends Scope
{
    use ProjectBase;
    use ProjectCustom;
    use SideServer;

    public function testGetProjectLegacyFormatHidesSecrets(): void
    {
        $projectHeaders = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $webhook = $this->client->call(Client::METHOD_POST, '/webhooks', $projectHeaders, [
            'webhookId' => Id::unique(),
            'name' => 'Legacy Format Webhook',
            'events' => ['teams.*'],
            'url' => 'http://request-catcher-webhook:5000/',
            'authUsername' => 'user',
            'authPassword' => 'legacy-format-password',
            'secret' => 'legacy-format-signature',
        ]);

        $this->assertSame(201, $webhook['headers']['status-code']);
        $webhookId = $webhook['body']['$id'];

        $reader = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $projectHeaders, [
            'scopes' => ['project.read'],
            'duration' => 900,
        ]);

        $this->assertSame(201, $reader['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $project = $this->client->call(Client::METHOD_GET, '/project', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $reader['body']['secret'],
            'x-appwrite-response-format' => '1.9.4',
        ]);

        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertNotEmpty($project['body']['keys']);
        $this->assertSame([''], \array_unique(\array_column($project['body']['keys'], 'secret')));

        $webhooks = \array_column($project['body']['webhooks'], null, '$id');
        $this->assertArrayHasKey($webhookId, $webhooks);
        $this->assertSame('user', $webhooks[$webhookId]['authUsername']);
        $this->assertSame('', $webhooks[$webhookId]['authPassword']);
        $this->assertSame('', $webhooks[$webhookId]['secret']);

        // A caller that can manage keys still receives their secrets
        $project = $this->client->call(Client::METHOD_GET, '/project', \array_merge($projectHeaders, [
            'x-appwrite-response-format' => '1.9.4',
        ]));

        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertContains($this->getProject()['apiKey'], \array_column($project['body']['keys'], 'secret'));

        $webhooks = \array_column($project['body']['webhooks'], null, '$id');
        $this->assertSame('', $webhooks[$webhookId]['authPassword']);
        $this->assertSame('', $webhooks[$webhookId]['secret']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/webhooks/' . $webhookId, $projectHeaders);

        $this->assertSame(204, $delete['headers']['status-code']);
    }

    private string $passwordPolicy = '';

    /**
     * @return array<string, array{string}>
     */
    public static function passwordDenyListPolicies(): array
    {
        return [
            'password-dictionary' => ['password-dictionary'],
            'password-personal-data' => ['password-personal-data'],
        ];
    }

    private function passwordPolicy(): string
    {
        return $this->passwordPolicy;
    }

    #[DataProvider('passwordDenyListPolicies')]
    public function testPasswordDenyListCreationAndUpdates(string $policy): void
    {
        $this->passwordPolicy = $policy;

        $this->withPasswordDenyList(function (): void {
            $blocked = $this->blockedPassword();
            $this->setDenyList(false);

            foreach (['/account', '/users'] as $path) {
                $headers = $path === '/account' ? $this->passwordClientHeaders() : $this->passwordServerHeaders();
                $params = ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $blocked];
                $created = $this->client->call(Client::METHOD_POST, $path, $headers, $params);
                $this->assertSame(201, $created['headers']['status-code']);

                $this->setDenyList(true);
                $response = $this->client->call(Client::METHOD_POST, $path, $headers, array_replace($params, ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test']));
                $this->assertPasswordRejected($response);

                $session = $this->passwordSession($params['email'], $blocked);
                $sessionHeaders = $this->passwordSessionHeaders($session);
                $updatePath = $path === '/account' ? '/account/password' : '/users/' . $params['userId'] . '/password';
                $updateHeaders = $path === '/account' ? $sessionHeaders : $headers;
                $before = $this->client->call(Client::METHOD_GET, '/users/' . $params['userId'], $this->passwordServerHeaders())['body']['passwordUpdate'];

                $response = $this->client->call(Client::METHOD_PATCH, $updatePath, $updateHeaders, ['password' => $blocked, 'oldPassword' => $blocked]);
                $this->assertPasswordRejected($response);
                $after = $this->client->call(Client::METHOD_GET, '/users/' . $params['userId'], $this->passwordServerHeaders());
                $this->assertSame($before, $after['body']['passwordUpdate']);
                $this->passwordSession($params['email'], $blocked);

                foreach (['email' => Id::unique() . '@localhost.test', 'phone' => $this->passwordPhone()] as $field => $value) {
                    $response = $this->client->call(Client::METHOD_PATCH, '/account/' . $field, $sessionHeaders, [$field => $value, 'password' => $blocked]);
                    $this->assertSame(200, $response['headers']['status-code']);
                    $this->assertSame($value, $response['body'][$field]);
                    $params[$field] = $value;
                }

                $allowed = $this->passwordPolicy() === 'password-dictionary' ? 'MyAcmeDefault123!' : 'Allowed-' . Id::unique();
                $response = $this->client->call(Client::METHOD_PATCH, $updatePath, $updateHeaders, ['password' => $allowed, 'oldPassword' => $blocked]);
                $this->assertSame(200, $response['headers']['status-code']);
                $response = $this->client->call(Client::METHOD_PATCH, $updatePath, $updateHeaders, ['password' => $blocked, 'oldPassword' => $allowed]);
                $this->assertPasswordRejected($response);
                $this->passwordSession($params['email'], $allowed);
                $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->passwordServerHeaders(), ['email' => $params['email'], 'password' => $blocked]);
                $this->assertSame(401, $response['headers']['status-code']);
                $response = $this->client->call(Client::METHOD_POST, $path, $headers, ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $allowed]);
                $this->assertSame(201, $response['headers']['status-code']);
                $this->setDenyList(false);
            }
        });
    }

    #[DataProvider('passwordDenyListPolicies')]
    public function testPasswordDenyListFirstPassword(string $policy): void
    {
        $this->passwordPolicy = $policy;

        $this->withPasswordDenyList(function (): void {
            foreach (['email', 'phone'] as $field) {
                $session = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', $this->passwordClientHeaders());
                $this->assertSame(201, $session['headers']['status-code']);
                $headers = $this->passwordSessionHeaders($session);
                $value = $field === 'email' ? Id::unique() . '@localhost.test' : $this->passwordPhone();
                $params = [$field => $value, 'password' => $this->blockedPassword()];

                $response = $this->client->call(Client::METHOD_PATCH, '/account/' . $field, $headers, $params);
                $this->assertPasswordRejected($response);
                $account = $this->client->call(Client::METHOD_GET, '/account', $headers);
                $this->assertSame(200, $account['headers']['status-code']);
                $this->assertEmpty($account['body']['passwordUpdate']);
                $this->assertEmpty($account['body'][$field]);

                $params['password'] = 'Allowed-' . Id::unique();
                $response = $this->client->call(Client::METHOD_PATCH, '/account/' . $field, $headers, $params);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertNotEmpty($response['body']['passwordUpdate']);
                $this->assertSame($value, $response['body'][$field]);
            }
        });
    }

    #[DataProvider('passwordDenyListPolicies')]
    public function testPasswordDenyListRecovery(string $policy): void
    {
        $this->passwordPolicy = $policy;

        $this->withPasswordDenyList(function (): void {
            foreach (['/account/recovery', '/account/recovery/otp'] as $path) {
                $userId = Id::unique();
                $email = Id::unique() . '@localhost.test';
                $name = 'Profile-' . Id::unique();
                $phone = $this->passwordPhone();
                $password = 'Original-' . Id::unique();
                $created = $this->client->call(Client::METHOD_POST, '/users', $this->passwordServerHeaders(), ['userId' => $userId, 'email' => $email, 'phone' => $phone, 'name' => $name, 'password' => $password]);
                $this->assertSame(201, $created['headers']['status-code']);
                $before = $created['body']['passwordUpdate'];
                $recovery = $this->client->call(Client::METHOD_POST, $path, $this->passwordClientHeaders(), ['email' => $email, 'url' => 'http://localhost/recovery']);
                $this->assertSame(201, $recovery['headers']['status-code']);
                $mail = $this->getLastEmailByAddress($email);
                $secret = '';
                if ($path === '/account/recovery') {
                    $secret = $this->extractQueryParamsFromEmailLink($mail['html'])['secret'];
                } else {
                    foreach (explode(' ', str_replace(["\r", "\n", "\t"], ' ', $mail['text'])) as $word) {
                        if (strlen($word) === 6 && ctype_digit($word)) {
                            $secret = $word;
                            break;
                        }
                    }
                }
                $this->assertNotEmpty($secret);
                $idKey = $path === '/account/recovery' ? 'userId' : 'tokenId';

                $rejected = [$this->blockedPassword()];
                if ($this->passwordPolicy() === 'password-personal-data') {
                    foreach ([$userId, $email, explode('@', $email)[0], $name, $phone, substr($phone, 1)] as $field) {
                        $rejected[] = 'Prefix-' . strtoupper($field) . '-Suffix';
                    }
                    $invalid = $this->client->call(Client::METHOD_PUT, $path, $this->passwordClientHeaders(), [$idKey => $userId, 'secret' => 'invalid', 'password' => 'Prefix-' . $name]);
                    $this->assertSame(401, $invalid['headers']['status-code']);
                    $this->assertSame('user_invalid_token', $invalid['body']['type']);
                }

                foreach ($rejected as $blocked) {
                    $response = $this->client->call(Client::METHOD_PUT, $path, $this->passwordClientHeaders(), [$idKey => $userId, 'secret' => $secret, 'password' => $blocked]);
                    $this->assertPasswordRejected($response);
                    $user = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $this->passwordServerHeaders());
                    $this->assertSame($before, $user['body']['passwordUpdate']);
                    $this->passwordSession($email, $password);
                }

                $allowed = 'Recovered-' . Id::unique();
                $response = $this->client->call(Client::METHOD_PUT, $path, $this->passwordClientHeaders(), [$idKey => $userId, 'secret' => $secret, 'password' => $allowed]);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->passwordSession($email, $allowed);
                $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->passwordServerHeaders(), ['email' => $email, 'password' => $password]);
                $this->assertSame(401, $response['headers']['status-code']);
                $response = $this->client->call(Client::METHOD_PUT, $path, $this->passwordClientHeaders(), [$idKey => $userId, 'secret' => $secret, 'password' => 'Another-' . Id::unique()]);
                $this->assertSame(401, $response['headers']['status-code']);
                $this->assertSame('user_invalid_token', $response['body']['type']);
            }
        });
    }

    #[DataProvider('passwordDenyListPolicies')]
    public function testPasswordDenyListPasswordlessAndImportedHashes(string $policy): void
    {
        $this->passwordPolicy = $policy;

        $this->withPasswordDenyList(function (): void {
            $created = $this->client->call(Client::METHOD_POST, '/users', $this->passwordServerHeaders(), ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test']);
            $this->assertSame(201, $created['headers']['status-code']);
            $this->assertEmpty($created['body']['passwordUpdate']);

            $password = 'Imported-' . Id::unique();
            $hash = hash('sha256', $password);
            $term = substr($hash, 0, 8);
            $this->setDenyList(true, [$term, $hash]);
            $email = Id::unique() . '@localhost.test';
            $created = $this->client->call(Client::METHOD_POST, '/users/sha', $this->passwordServerHeaders(), ['userId' => Id::unique(), 'email' => $email, 'password' => $hash, 'passwordVersion' => 'sha256']);
            $this->assertSame(201, $created['headers']['status-code']);
            $this->passwordSession($email, $password);

            if ($this->passwordPolicy() === 'password-personal-data') {
                $created = $this->client->call(Client::METHOD_POST, '/users/sha', $this->passwordServerHeaders(), ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $hash, 'passwordVersion' => 'sha256', 'name' => $term]);
                $this->assertPasswordRejected($created);
            }
        });
    }

    #[DataProvider('passwordDenyListPolicies')]
    public function testPasswordDenyListIsolation(string $policy): void
    {
        $this->passwordPolicy = $policy;

        $this->withPasswordDenyList(function (): void {
            $policy = $this->passwordPolicy();
            $other = $policy === 'password-dictionary' ? 'password-personal-data' : 'password-dictionary';
            $this->setDenyList(false);
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $other, $this->passwordServerHeaders(), ['enabled' => true, 'denyList' => ['IndependentTerm']]);
            $this->assertSame(200, $response['headers']['status-code']);
            $response = $this->client->call(Client::METHOD_POST, '/users', $this->passwordServerHeaders(), ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $this->blockedPassword()]);
            $this->assertSame(201, $response['headers']['status-code']);
            $this->setDenyList(true);
            $response = $this->client->call(Client::METHOD_GET, '/project/policies/' . $other, $this->passwordServerHeaders());
            $this->assertSame(['IndependentTerm'], $response['body']['denyList']);

            $project = $this->getProject(true);
            $headers = array_replace($this->passwordServerHeaders(), ['x-appwrite-project' => $project['$id'], 'x-appwrite-key' => $project['apiKey']]);
            $response = $this->client->call(Client::METHOD_GET, '/project/policies/' . $policy, $headers);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame([], $response['body']['denyList']);
            $response = $this->client->call(Client::METHOD_POST, '/users', $headers, ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $this->blockedPassword()]);
            $this->assertSame(201, $response['headers']['status-code']);
            $response = $this->client->call(Client::METHOD_POST, '/users', $this->passwordServerHeaders(), ['userId' => Id::unique(), 'email' => Id::unique() . '@localhost.test', 'password' => $this->blockedPassword()]);
            $this->assertPasswordRejected($response);
        });
    }

    private function withPasswordDenyList(callable $test): void
    {
        $settings = [
            'password-dictionary' => ['enabled' => false, 'denyList' => []],
            'password-personal-data' => ['enabled' => false, 'denyList' => []],
            'password-strength' => ['min' => 8, 'uppercase' => false, 'lowercase' => false, 'number' => false, 'symbols' => false],
            'password-history' => ['total' => null],
            'password-pwned' => ['enabled' => false, 'sessions' => false, 'users' => false],
            'password-rotation' => ['enabled' => false],
            'session-invalidation' => ['enabled' => false],
        ];
        $original = [];
        foreach ($settings as $policy => $params) {
            $response = $this->client->call(Client::METHOD_GET, '/project/policies/' . $policy, $this->passwordServerHeaders());
            $this->assertSame(200, $response['headers']['status-code']);
            $original[$policy] = array_intersect_key($response['body'], $params);
            if ($policy === 'password-history' && $original[$policy]['total'] === 0) {
                $original[$policy]['total'] = null;
            }
        }

        try {
            foreach ($settings as $policy => $params) {
                $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $this->passwordServerHeaders(), $params);
                $this->assertSame(200, $response['headers']['status-code'], $policy . ': ' . json_encode($response['body']));
            }
            $this->setDenyList(true);
            $test();
        } finally {
            foreach ($original as $policy => $params) {
                $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $this->passwordServerHeaders(), $params);
                $this->assertSame(200, $response['headers']['status-code']);
            }
        }
    }

    private function setDenyList(bool $enabled, ?array $denyList = null): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $this->passwordPolicy(), $this->passwordServerHeaders(), ['enabled' => $enabled, 'denyList' => $denyList ?? ($this->passwordPolicy() === 'password-dictionary' ? ['AcmeDefault123!'] : ['appwrite'])]);
        $this->assertSame(200, $response['headers']['status-code']);
    }

    private function blockedPassword(): string
    {
        return $this->passwordPolicy() === 'password-dictionary' ? 'AcmeDefault123!' : 'MyAppWrite2026!';
    }

    private function assertPasswordRejected(array $response): void
    {
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame($this->passwordPolicy() === 'password-dictionary' ? 'general_argument_invalid' : 'password_personal_data', $response['body']['type']);
    }

    private function passwordSession(string $email, string $password): array
    {
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->passwordClientHeaders(), ['email' => $email, 'password' => $password]);
        $this->assertSame(201, $response['headers']['status-code']);

        return $response;
    }

    private function passwordSessionHeaders(array $session): array
    {
        $cookie = 'a_session_' . $this->getProject()['$id'];

        return array_merge($this->passwordClientHeaders(), ['cookie' => $cookie . '=' . $session['cookies'][$cookie]]);
    }

    private function passwordServerHeaders(): array
    {
        return array_merge($this->passwordClientHeaders(), $this->getHeaders());
    }

    private function passwordClientHeaders(): array
    {
        return ['origin' => 'http://localhost', 'content-type' => 'application/json', 'x-appwrite-project' => $this->getProject()['$id']];
    }

    private function passwordPhone(): string
    {
        return '+1202' . (string) random_int(1000000, 9999999);
    }

    public function testPasswordDictionaryAndPersonalDataWriteScopes(): void
    {
        $headers = $this->buildHeaders();
        $readKey = $this->getNewKey(['project.policies.read']);
        $readHeaders = array_replace($headers, ['x-appwrite-key' => $readKey]);

        foreach (['password-dictionary', 'password-personal-data'] as $policy) {
            $path = '/project/policies/' . $policy;
            $before = $this->getPolicy($policy)['body'];
            $response = $this->client->call(Client::METHOD_PATCH, $path, $readHeaders, ['enabled' => true, 'denyList' => ['blocked']]);
            $this->assertSame(401, $response['headers']['status-code']);
            $this->assertSame(Exception::GENERAL_UNAUTHORIZED_SCOPE, $response['body']['type']);
            $this->assertSame($before, $this->getPolicy($policy)['body']);

            foreach (['policies.write', 'project.policies.write'] as $scope) {
                $writeHeaders = array_replace($headers, ['x-appwrite-key' => $this->getNewKey([$scope])]);
                try {
                    $response = $this->client->call(Client::METHOD_PATCH, $path, $writeHeaders, ['enabled' => true, 'denyList' => ['blocked']]);
                    $this->assertSame(200, $response['headers']['status-code']);
                    $this->assertSame(['blocked'], $this->getPolicy($policy)['body']['denyList']);
                } finally {
                    $this->client->call(Client::METHOD_PATCH, $path, $headers, ['enabled' => $before['enabled'], 'denyList' => $before['denyList']]);
                }
            }
        }
    }

    public function testUpdatePasswordRotationPolicyWithoutScope(): void
    {
        $path = '/projects/' . $this->getProject()['$id'] . '/keys';
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ];
        $key = $this->client->call(Client::METHOD_POST, $path, $headers, [
            'keyId' => Id::unique(),
            'name' => 'Read policies',
            'scopes' => ['project.policies.read'],
        ]);
        $this->assertSame(201, $key['headers']['status-code']);

        try {
            $serverHeaders = $this->buildHeaders();
            $serverHeaders['x-appwrite-key'] = $key['body']['secret'];
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $serverHeaders, [
                'enabled' => true,
                'maxAge' => 2592000,
            ]);

            $this->assertSame(401, $response['headers']['status-code']);
            $this->assertSame(Exception::GENERAL_UNAUTHORIZED_SCOPE, $response['body']['type']);
        } finally {
            $this->client->call(Client::METHOD_DELETE, $path . '/' . $key['body']['$id'], $headers);
        }
    }

    public function testPasswordPersonalDataPolicyRejectsNullPassword(): void
    {
        $this->updatePasswordPersonalDataPolicy(true);

        try {
            // An explicit null password is checked against personal data rather than treated as an empty password
            $response = $this->client->call(Client::METHOD_POST, '/users', $this->buildHeaders(), [
                'userId' => Id::unique(),
                'email' => \uniqid() . '@example.com',
                'password' => null,
            ]);

            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame(Exception::USER_PASSWORD_PERSONAL_DATA, $response['body']['type']);
        } finally {
            $this->updatePasswordPersonalDataPolicy(false);
        }
    }

    public function testUpdateVariableDescriptionKeepsResourcesLive(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $variable = $this->createVariable(ID::unique(), 'STRIPE_KEY', 'sk_test', false);
        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Created after the variable, so both start live
        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => ID::unique(),
            'name' => 'Description Live Function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
        ]);
        $this->assertSame(201, $function['headers']['status-code']);
        $this->assertTrue($function['body']['live']);
        $functionId = $function['body']['$id'];

        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => ID::unique(),
            'name' => 'Description Live Site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './',
            'fallbackFile' => '',
        ]);
        $this->assertSame(201, $site['headers']['status-code']);
        $this->assertTrue($site['body']['live']);
        $siteId = $site['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $updated = $this->updateVariable($variableId, description: 'Rotated quarterly');
        $this->assertSame(200, $updated['headers']['status-code']);

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $headers);
        $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, $headers);
        $this->assertTrue($function['body']['live']);
        $this->assertTrue($site['body']['live']);

        $updated = $this->updateVariable($variableId, value: 'sk_live');
        $this->assertSame(200, $updated['headers']['status-code']);

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $headers);
        $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, $headers);
        $this->assertFalse($function['body']['live']);
        $this->assertFalse($site['body']['live']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, $headers);
        $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId, $headers);
        $this->deleteVariable($variableId);
    }

    /**
     * Test that project variables are available in function build and runtime.
     */
    public function testProjectVariableInFunction(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        // 1. Create a project variable
        $variable = $this->createVariable(
            Id::unique(),
            'GLOBAL_VARIABLE',
            'Project Variable Value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // 2. Create a function with build commands that echo the variable
        $function = $this->client->call(Client::METHOD_POST, '/functions', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'functionId' => Id::unique(),
            'name' => 'Project Variable Test',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'execute' => ['any'],
            // Timeout is a single budget covering container prepare, launch,
            // cold start and the handler, so a loaded runner can spend it all
            // before the function runs.
            'timeout' => 60,
            'commands' => 'echo $GLOBAL_VARIABLE',
        ]);

        $this->assertSame(201, $function['headers']['status-code']);
        $functionId = $function['body']['$id'];

        // 3. Deploy the function (basic function reads GLOBAL_VARIABLE from env)
        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'code' => $this->packageCode('functions', 'basic'),
            'activate' => true,
        ]);

        $this->assertSame(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'] ?? '';

        // 4. Wait for deployment to be ready and activated
        $this->assertEventually(function () use ($projectId, $apiKey, $functionId, $deploymentId) {
            $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);

            $status = $deployment['body']['status'] ?? '';
            if ($status === 'failed') {
                throw new Critical('Deployment build failed: ' . ($deployment['body']['buildLogs'] ?? 'no logs'));
            }

            $this->assertSame('ready', $status, 'Deployment status is not ready');
        }, 120000, 500);

        $this->assertEventually(function () use ($projectId, $apiKey, $functionId, $deploymentId) {
            $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);
            $this->assertSame($deploymentId, $function['body']['deploymentId'] ?? '');
        }, 120000, 500);

        // 5. Verify the project variable was available during build. Log
        // callbacks stream asynchronously, so the echoed line can land in
        // buildLogs shortly after the deployment turns ready.
        $this->assertEventually(function () use ($projectId, $apiKey, $functionId, $deploymentId) {
            $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);
            $this->assertSame(200, $deployment['headers']['status-code']);
            $this->assertStringContainsString('Project Variable Value', (string) $deployment['body']['buildLogs']);
        }, 30000, 500);

        // 6. Execute the function and verify the project variable is in runtime output
        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'async' => false,
        ]);

        $this->assertSame(201, $execution['headers']['status-code']);
        $this->assertSame('completed', $execution['body']['status']);
        $this->assertSame(200, $execution['body']['responseStatusCode']);
        $output = json_decode($execution['body']['responseBody'], true);
        $this->assertSame('Project Variable Value', $output['GLOBAL_VARIABLE']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, '/functions/' . $functionId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->deleteVariable($variableId);
    }

    /**
     * Test that project variables are available in site build and SSR runtime.
     */
    public function testProjectVariableInSite(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        // 1. Create a project variable. Not secret: secret values are masked in build logs,
        // and this test reads the value back from them.
        $variable = $this->createVariable(
            Id::unique(),
            'name',
            'ProjectVarTest',
            false,
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // 2. Create a site
        $site = $this->client->call(Client::METHOD_POST, '/sites', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'siteId' => Id::unique(),
            'name' => 'Project Variable Astro Site',
            'framework' => 'astro',
            'adapter' => 'ssr',
            'buildRuntime' => 'node-22',
            'outputDirectory' => './dist',
            'buildCommand' => 'echo $name && npm run build',
            'installCommand' => 'npm ci',
            'fallbackFile' => '',
        ]);

        $this->assertSame(201, $site['headers']['status-code']);
        $siteId = $site['body']['$id'];

        // 3. Setup domain for proxy access
        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'domain' => Id::unique() . '.' . $sitesDomain,
            'siteId' => $siteId,
        ]);

        $this->assertSame(201, $rule['headers']['status-code']);

        // 4. Deploy the site (astro site reads import.meta.env.name)
        $deployment = $this->client->call(Client::METHOD_POST, '/sites/' . $siteId . '/deployments', [
            'content-type' => 'multipart/form-data',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ], [
            'code' => $this->packageCode('sites', 'astro'),
            'activate' => 'true',
        ]);

        $this->assertSame(202, $deployment['headers']['status-code']);
        $deploymentId = $deployment['body']['$id'] ?? '';

        // 5. Wait for deployment to be ready and activated
        $this->assertEventually(function () use ($projectId, $apiKey, $siteId, $deploymentId) {
            $deployment = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);

            $status = $deployment['body']['status'] ?? '';
            if ($status === 'failed') {
                throw new Critical('Site deployment failed: ' . json_encode($deployment['body'], JSON_PRETTY_PRINT));
            }

            $this->assertSame('ready', $status, 'Deployment status is not ready');
        }, 120000, 500);

        $this->assertEventually(function () use ($projectId, $apiKey, $siteId, $deploymentId) {
            $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ]);
            $this->assertSame($deploymentId, $site['body']['deploymentId'] ?? '');
        }, 120000, 500);

        // 6. Verify the project variable was available during build
        $deployment = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->assertSame(200, $deployment['headers']['status-code']);
        $this->assertStringContainsString('ProjectVarTest', (string) $deployment['body']['buildLogs']);

        // 7. Get the domain and access the site
        $rules = $this->client->call(Client::METHOD_GET, '/proxy/rules', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('deploymentResourceId', [$siteId])->toString(),
                Query::equal('trigger', ['manual'])->toString(),
                Query::equal('type', ['deployment'])->toString(),
            ],
        ]);

        $this->assertSame(200, $rules['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, \count($rules['body']['rules']));
        $domain = $rules['body']['rules'][0]['domain'];

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://' . $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Env variable is ProjectVarTest', (string) $response['body']);
        $this->assertStringNotContainsString('Variable not found', (string) $response['body']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ]);
        $this->deleteVariable($variableId);
    }

    public function testAuthMethodsIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        // Public headers carry no session / api key — this forces the shared
        // auth init to actually evaluate the auth-method gate (it is bypassed
        // for privileged / app users).
        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $setAuthMethod = function (string $methodId, bool $enabled) use ($serverHeaders): void {
            $response = $this->client->call(
                Client::METHOD_PATCH,
                '/project/auth-methods/' . $methodId,
                $serverHeaders,
                ['enabled' => $enabled]
            );
            $this->assertSame(200, $response['headers']['status-code'], 'Failed to toggle ' . $methodId);
        };

        $methods = ['email-password', 'magic-url', 'email-otp', 'anonymous', 'invites', 'jwt', 'phone'];

        // Step 1 — Disable every auth method up front.
        foreach ($methods as $methodId) {
            $setAuthMethod($methodId, false);
        }

        $assertBlocked = function (array $response, string $context): void {
            $this->assertSame(501, $response['headers']['status-code'], $context . ' should be blocked with 501');
            $this->assertSame('user_auth_method_unsupported', $response['body']['type'] ?? '', $context . ' should return user_auth_method_unsupported');
        };

        $assertNotBlocked = function (array $response, string $context): void {
            $this->assertNotSame(501, $response['headers']['status-code'], $context . ' should not be blocked after enabling');
            $this->assertNotSame('user_auth_method_unsupported', $response['body']['type'] ?? '', $context . ' should not return user_auth_method_unsupported after enabling');
        };

        $email = 'auth_methods_' . \uniqid() . '@localhost.test';
        $password = 'password1234';

        // Step 2 — anonymous session creation.
        $anonymousAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', $publicHeaders);

        $assertBlocked($anonymousAttempt(), 'Anonymous session (disabled)');
        $setAuthMethod('anonymous', true);
        $response = $anonymousAttempt();
        $assertNotBlocked($response, 'Anonymous session (enabled)');
        $this->assertSame(201, $response['headers']['status-code']);

        // Step 3 — email/password account creation.
        $createAccount = fn () => $this->client->call(Client::METHOD_POST, '/account', $publicHeaders, [
            'userId'   => Id::unique(),
            'email'    => $email,
            'password' => $password,
            'name'     => 'Auth Methods User',
        ]);

        $assertBlocked($createAccount(), 'Account creation (email-password disabled)');
        $setAuthMethod('email-password', true);
        $response = $createAccount();
        $assertNotBlocked($response, 'Account creation (email-password enabled)');
        $this->assertSame(201, $response['headers']['status-code']);
        $userId = $response['body']['$id'];

        // Step 4 — email/password session creation (still gated by email-password).
        // Disable momentarily to prove the session endpoint is gated too.
        $setAuthMethod('email-password', false);
        $emailSessionAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
            'email'    => $email,
            'password' => $password,
        ]);

        $assertBlocked($emailSessionAttempt(), 'Email/password session (disabled)');
        $setAuthMethod('email-password', true);
        $response = $emailSessionAttempt();
        $assertNotBlocked($response, 'Email/password session (enabled)');
        $this->assertSame(201, $response['headers']['status-code']);
        $sessionSecret = $response['cookies']['a_session_' . $projectId] ?? '';
        $this->assertNotEmpty($sessionSecret, 'Expected a session cookie after email/password login');

        // Step 5 — email OTP token.
        $emailOtpAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/tokens/email', $publicHeaders, [
            'userId' => $userId,
            'email'  => $email,
        ]);

        $assertBlocked($emailOtpAttempt(), 'Email OTP (disabled)');
        $setAuthMethod('email-otp', true);
        $response = $emailOtpAttempt();
        $assertNotBlocked($response, 'Email OTP (enabled)');
        $this->assertSame(201, $response['headers']['status-code']);

        // Step 6 — magic URL token.
        $magicUrlAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', $publicHeaders, [
            'userId' => Id::unique(),
            'email'  => 'magic_' . \uniqid() . '@localhost.test',
        ]);

        $assertBlocked($magicUrlAttempt(), 'Magic URL (disabled)');
        $setAuthMethod('magic-url', true);
        $response = $magicUrlAttempt();
        $assertNotBlocked($response, 'Magic URL (enabled)');
        $this->assertSame(201, $response['headers']['status-code']);

        // Step 7 — phone token. After enabling the auth method the endpoint may
        // still fail for provider reasons — we only assert that the auth-method
        // gate stops fighting us.
        $phoneAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $publicHeaders, [
            'userId' => Id::unique(),
            'phone'  => '+14155550199',
        ]);

        $assertBlocked($phoneAttempt(), 'Phone token (disabled)');
        $setAuthMethod('phone', true);
        $assertNotBlocked($phoneAttempt(), 'Phone token (enabled)');

        // Step 8 — team invites. Needs an existing team; the session user
        // isn't a team owner, so we don't assert on 201 here — the gate itself
        // is what's under test and any non-501 proves it was lifted.
        $teamResponse = $this->client->call(Client::METHOD_POST, '/teams', $serverHeaders, [
            'teamId' => Id::unique(),
            'name'   => 'Auth Methods Team',
        ]);
        $this->assertSame(201, $teamResponse['headers']['status-code']);
        $teamId = $teamResponse['body']['$id'];

        $inviteHeaders = \array_merge($publicHeaders, [
            'cookie' => 'a_session_' . $projectId . '=' . $sessionSecret,
        ]);
        $inviteAttempt = fn () => $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $inviteHeaders, [
            'email' => 'invitee_' . \uniqid() . '@localhost.test',
            'roles' => ['developer'],
            'url'   => 'http://localhost/join',
        ]);

        $assertBlocked($inviteAttempt(), 'Team invite (disabled)');
        $setAuthMethod('invites', true);
        $assertNotBlocked($inviteAttempt(), 'Team invite (enabled)');

        // Step 9 — JWT creation. Requires an active session.
        $sessionHeaders = \array_merge($publicHeaders, [
            'cookie' => 'a_session_' . $projectId . '=' . $sessionSecret,
        ]);
        $jwtAttempt = fn () => $this->client->call(Client::METHOD_POST, '/account/jwts', $sessionHeaders);

        $assertBlocked($jwtAttempt(), 'JWT (disabled)');
        $setAuthMethod('jwt', true);
        $response = $jwtAttempt();
        $assertNotBlocked($response, 'JWT (enabled)');
        $this->assertSame(201, $response['headers']['status-code']);

        // Step 10 — End goal: GET /v1/account returns 200 using the session we
        // built via the (now enabled) email-password flow.
        $response = $this->client->call(Client::METHOD_GET, '/account', $sessionHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($userId, $response['body']['$id']);
        $this->assertSame($email, $response['body']['email']);
    }

    public function testMockPhoneSessionIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        // Step 1: Configure two mock phones with distinct OTPs.
        $phoneA = '+1' . \random_int(2000000000, 9999999999);
        $phoneB = '+1' . \random_int(2000000000, 9999999999);
        $otpA = '111111';
        $otpB = '222222';

        $mockA = $this->client->call(Client::METHOD_POST, '/project/mock-phones', $serverHeaders, [
            'number' => $phoneA,
            'otp' => $otpA,
        ]);
        $this->assertSame(201, $mockA['headers']['status-code']);
        $this->assertSame($phoneA, $mockA['body']['number']);
        $this->assertSame($otpA, $mockA['body']['otp']);

        $mockB = $this->client->call(Client::METHOD_POST, '/project/mock-phones', $serverHeaders, [
            'number' => $phoneB,
            'otp' => $otpB,
        ]);
        $this->assertSame(201, $mockB['headers']['status-code']);
        $this->assertSame($phoneB, $mockB['body']['number']);
        $this->assertSame($otpB, $mockB['body']['otp']);

        // Step 2 (Phone A): sign-in flow that also creates the user (userId = unique()).
        $userIdA = Id::unique();
        $tokenA = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $clientHeaders, [
            'userId' => $userIdA,
            'phone' => $phoneA,
        ]);
        $this->assertSame(201, $tokenA['headers']['status-code']);
        $this->assertNotEmpty($userIdA);

        // Arbitrary wrong OTP must be rejected.
        $wrongA = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdA,
            'secret' => '999999',
        ]);
        $this->assertSame(401, $wrongA['headers']['status-code']);

        // Phone B's OTP must not unlock Phone A's user — proves OTPs are scoped to the mock record.
        $crossA = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdA,
            'secret' => $otpB,
        ]);
        $this->assertSame(401, $crossA['headers']['status-code']);

        // Correct mock OTP establishes the session.
        $sessionA = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdA,
            'secret' => $otpA,
        ]);
        $this->assertSame(201, $sessionA['headers']['status-code']);
        $this->assertNotEmpty($sessionA['cookies']['a_session_' . $projectId] ?? null);
        $cookieA = $sessionA['cookies']['a_session_' . $projectId];

        // GET /account using the session confirms identity.
        $accountA = $this->client->call(Client::METHOD_GET, '/account', \array_merge($clientHeaders, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookieA,
        ]));
        $this->assertSame(200, $accountA['headers']['status-code']);
        $this->assertSame($userIdA, $accountA['body']['$id']);
        $this->assertSame($phoneA, $accountA['body']['phone']);
        $this->assertTrue($accountA['body']['phoneVerification']);

        // Step 3 (Phone B): pre-create the user server-side, then sign in with the mock OTP.
        $precreated = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'phone' => $phoneB,
        ]);
        $this->assertSame(201, $precreated['headers']['status-code']);
        $userIdB = $precreated['body']['$id'];
        $this->assertSame($phoneB, $precreated['body']['phone']);

        $tokenB = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $clientHeaders, [
            'userId' => $userIdB,
            'phone' => $phoneB,
        ]);
        $this->assertSame(201, $tokenB['headers']['status-code']);
        // An existing account's token carries the token's ID, never the account's
        $this->assertSame($tokenB['body']['$id'], $tokenB['body']['userId']);

        // Arbitrary wrong OTP must be rejected.
        $wrongB = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdB,
            'secret' => '000000',
        ]);
        $this->assertSame(401, $wrongB['headers']['status-code']);

        // Phone A's OTP must not unlock Phone B's user.
        $crossB = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdB,
            'secret' => $otpA,
        ]);
        $this->assertSame(401, $crossB['headers']['status-code']);

        // Correct mock OTP establishes the session.
        $sessionB = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userIdB,
            'secret' => $otpB,
        ]);
        $this->assertSame(201, $sessionB['headers']['status-code']);
        $this->assertNotEmpty($sessionB['cookies']['a_session_' . $projectId] ?? null);
        $cookieB = $sessionB['cookies']['a_session_' . $projectId];

        // GET /account using the session confirms identity.
        $accountB = $this->client->call(Client::METHOD_GET, '/account', \array_merge($clientHeaders, [
            'cookie' => 'a_session_' . $projectId . '=' . $cookieB,
        ]));
        $this->assertSame(200, $accountB['headers']['status-code']);
        $this->assertSame($userIdB, $accountB['body']['$id']);
        $this->assertSame($phoneB, $accountB['body']['phone']);
        $this->assertTrue($accountB['body']['phoneVerification']);

        // Cross-check: the two flows produced distinct users.
        $this->assertNotSame($userIdA, $userIdB);
        $this->assertNotSame($accountA['body']['phone'], $accountB['body']['phone']);

        // Cleanup mock phone config to avoid polluting project state for later tests.
        $this->client->call(Client::METHOD_DELETE, '/project/mock-phones/' . \urlencode($phoneA), $serverHeaders);
        $this->client->call(Client::METHOD_DELETE, '/project/mock-phones/' . \urlencode($phoneB), $serverHeaders);
    }

    public function testMockPhoneSessionWithSessionsKey(): void
    {
        $projectId = $this->getProject()['$id'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $sessionsHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['sessions.write']),
        ];

        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $phone = '+1' . \random_int(2000000000, 9999999999);
        $otp = '333333';

        $mock = $this->client->call(Client::METHOD_POST, '/project/mock-phones', $serverHeaders, [
            'number' => $phone,
            'otp' => $otp,
        ]);
        $this->assertSame(201, $mock['headers']['status-code']);

        /**
         * Test for SUCCESS
         */
        $userId = Id::unique();
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $sessionsHeaders, [
            'userId' => $userId,
            'phone' => $phone,
        ]);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertSame('', $token['body']['secret']);

        // The phone owner still signs in with the code delivered to the phone.
        $session = $this->client->call(Client::METHOD_PUT, '/account/sessions/phone', $clientHeaders, [
            'userId' => $userId,
            'secret' => $otp,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $this->assertSame($userId, $session['body']['userId']);

        // Keys with users.write can already mint tokens, so they still receive the secret.
        $token = $this->client->call(Client::METHOD_POST, '/account/tokens/phone', $serverHeaders, [
            'userId' => $userId,
            'phone' => $phone,
        ]);
        $this->assertSame(201, $token['headers']['status-code']);
        $this->assertNotEmpty($token['body']['secret']);

        $this->client->call(Client::METHOD_DELETE, '/project/mock-phones/' . \urlencode($phone), $serverHeaders);
    }

    public function testGitHubOAuthIntegration(): void
    {
        $clientId = \getenv('_TESTS_OAUTH2_GITHUB_CLIENT_ID');
        $clientSecret = \getenv('_TESTS_OAUTH2_GITHUB_CLIENT_SECRET');

        if (empty($clientId) || empty($clientSecret)) {
            $this->markTestSkipped('GitHub OAuth2 credentials not configured (_TESTS_OAUTH2_GITHUB_CLIENT_ID, _TESTS_OAUTH2_GITHUB_CLIENT_SECRET)');
        }

        $consoleHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => 'console',
            'x-appwrite-response-format' => '1.9.4',
        ];

        // Step 1: Create new organization (team)
        $team = $this->createTeamFixture($consoleHeaders, [
            'teamId' => Id::unique(),
            'name' => 'GitHub OAuth Org ' . uniqid(),
        ]);
        $this->assertSame(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        // Step 2: Create new project
        $project = $this->client->call(Client::METHOD_POST, '/projects', $consoleHeaders, [
            'projectId' => 'githuboauthapp', // Must be this ID, its used in redirect URL set in GitHub app configuration
            'name' => 'GitHub OAuth Project',
            'teamId' => $teamId,
            'region' => System::getEnv('_APP_REGION', 'default'),
        ]);
        $this->assertSame(201, $project['headers']['status-code']);
        $newProjectId = $project['body']['$id'];

        // Step 3: Configure GitHub provider on the new project via PATCH /v1/project/oauth2/github
        $newProjectAdminHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-project' => $newProjectId,
            'x-appwrite-mode' => 'admin',
        ];

        $configResponse = $this->client->call(Client::METHOD_PATCH, '/project/oauth2/github', $newProjectAdminHeaders, [
            'clientId' => $clientId,
            'clientSecret' => $clientSecret,
            'enabled' => true,
        ]);
        $this->assertSame(200, $configResponse['headers']['status-code']);
        $this->assertTrue($configResponse['body']['enabled']);
        $this->assertSame($clientId, $configResponse['body']['clientId']);

        // Step 4: Verify OAuth provider is enabled via GET /v1/projects/:projectId
        $projectDetails = $this->client->call(Client::METHOD_GET, '/projects/' . $newProjectId, $consoleHeaders);
        $this->assertSame(200, $projectDetails['headers']['status-code']);

        $githubProvider = null;
        foreach ($projectDetails['body']['oAuthProviders'] as $provider) {
            if ($provider['key'] === 'github') {
                $githubProvider = $provider;
                break;
            }
        }
        $this->assertNotNull($githubProvider, 'GitHub OAuth provider not found in project details');
        $this->assertTrue($githubProvider['enabled']);
        $this->assertSame($clientId, $githubProvider['appId']);
        $this->assertSame('', $githubProvider['secret']); // Write only

        // Step 5: Without client headers (no API key), go through the OAuth flow
        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $newProjectId,
        ];

        $oauthInit = $this->client->call(
            Client::METHOD_GET,
            '/account/sessions/oauth2/github',
            $clientHeaders,
            [
                'success' => 'http://localhost:4000/success',
                'failure' => 'http://localhost:4000/failure',
            ],
            followRedirects: false
        );

        $this->assertSame(301, $oauthInit['headers']['status-code']);
        $this->assertArrayHasKey('location', $oauthInit['headers']);
        $this->assertStringStartsWith('https://github.com/login/oauth/authorize', $oauthInit['headers']['location']);
        $this->assertStringContainsString('client_id=' . \urlencode($clientId), (string) $oauthInit['headers']['location']);
        $this->assertStringContainsString('redirect_uri=', (string) $oauthInit['headers']['location']);

        // Follow the redirect to GitHub's authorization endpoint. With a real user agent, GitHub
        // would prompt for login + app approval, then redirect back to Appwrite's callback with a
        // valid `code`. Appwrite would then exchange the code, create the session and redirect to
        // the success URL with the session cookie set.
        $oauthClient = new Client();
        $oauthClient->setEndpoint('');

        $githubResponse = $oauthClient->call(
            Client::METHOD_GET,
            $oauthInit['headers']['location'],
            [],
            [],
            decode: false,
            followRedirects: false
        );

        // GitHub returns 200 (login HTML) or 302 (redirect to login) — both indicate the flow
        // reached GitHub. Anything else means our redirect is malformed.
        $this->assertContains($githubResponse['headers']['status-code'], [200, 302]);

        // Cleanup: delete the project
        $deleteProject = $this->client->call(Client::METHOD_DELETE, '/projects/' . $newProjectId, $consoleHeaders);
        $this->assertSame(204, $deleteProject['headers']['status-code']);

        // Cleanup: delete the organization (team)
        $deleteTeam = $this->client->call(Client::METHOD_DELETE, '/teams/' . $teamId, $consoleHeaders);
        $this->assertSame(204, $deleteTeam['headers']['status-code']);
    }

    public function testMembershipPrivacyIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        // Step 1: Configure privacy to false
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $serverHeaders, [
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertFalse($policy['userId']);
        $this->assertFalse($policy['userEmail']);
        $this->assertFalse($policy['userPhone']);
        $this->assertFalse($policy['userName']);
        $this->assertFalse($policy['userMFA']);
        $this->assertFalse($policy['userAccessedAt']);

        // Step 2: Setup two users
        $user1Email = 'user1_' . uniqid() . '@localhost.test';
        $user1Name = 'Alice Anderson';
        $user1Phone = '+12025550101';
        $password = 'password1234';

        $user1 = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $user1Email,
            'password' => $password,
            'name' => $user1Name,
        ]);
        $this->assertSame(201, $user1['headers']['status-code']);
        $user1Id = $user1['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user1Id . '/phone', $serverHeaders, [
            'number' => $user1Phone,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $user2Email = 'user2_' . uniqid() . '@localhost.test';
        $user2Name = 'Bob Baker';
        $user2Phone = '+12025550102';

        $user2 = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $user2Email,
            'password' => $password,
            'name' => $user2Name,
        ]);
        $this->assertSame(201, $user2['headers']['status-code']);
        $user2Id = $user2['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user2Id . '/phone', $serverHeaders, [
            'number' => $user2Phone,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Step 3: Create team and add both users as members
        $team = $this->client->call(Client::METHOD_POST, '/teams', $serverHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Privacy Team',
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $membership1 = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $serverHeaders, [
            'userId' => $user1Id,
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $membership1['headers']['status-code']);
        $this->assertTrue($membership1['body']['confirm']);

        $membership2 = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $serverHeaders, [
            'userId' => $user2Id,
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $membership2['headers']['status-code']);
        $this->assertTrue($membership2['body']['confirm']);

        // Step 4: Sign in as user1 and list memberships with privacy disabled
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $user1Email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $user1Session = $session['cookies']['a_session_' . $projectId];

        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $user1Session,
        ];

        // Also sign in as user2 and make a request so accessedAt is populated before privacy is enabled
        $session2 = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $user2Email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session2['headers']['status-code']);
        $user2Session = $session2['cookies']['a_session_' . $projectId];

        $client2Headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $user2Session,
        ];

        // Make a request as each user to ensure accessedAt is updated
        $this->client->call(Client::METHOD_GET, '/account', $client2Headers);
        $this->client->call(Client::METHOD_GET, '/account', $clientHeaders);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $clientHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $this->assertCount(2, $response['body']['memberships']);

        // The policy hides user2 from user1
        $other = $this->findMembership($response['body']['memberships'], $membership2['body']['$id']);
        $this->assertSame('', $other['userName']);
        $this->assertSame('', $other['userEmail']);
        $this->assertSame('', $other['userPhone']);
        $this->assertSame('', $other['userId']);
        $this->assertFalse($other['mfa']);
        $this->assertSame('', $other['userAccessedAt']);

        // The policy never hides user1 from themselves
        $own = $this->findMembership($response['body']['memberships'], $membership1['body']['$id']);
        $this->assertSame($user1Name, $own['userName']);
        $this->assertSame($user1Email, $own['userEmail']);
        $this->assertSame($user1Phone, $own['userPhone']);
        $this->assertSame($user1Id, $own['userId']);
        $this->assertFalse($own['mfa']);
        $this->assertNotEmpty($own['userAccessedAt']);

        // Step 5: Update privacy to true
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $serverHeaders, [
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertTrue($policy['userId']);
        $this->assertTrue($policy['userEmail']);
        $this->assertTrue($policy['userPhone']);
        $this->assertTrue($policy['userName']);
        $this->assertTrue($policy['userMFA']);
        $this->assertTrue($policy['userAccessedAt']);

        // Step 6: List memberships with privacy enabled - user details exposed
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $teamId . '/memberships', $clientHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(2, $response['body']['total']);
        $this->assertCount(2, $response['body']['memberships']);

        $membershipsByUser = [];
        foreach ($response['body']['memberships'] as $membership) {
            $membershipsByUser[$membership['userId']] = $membership;
        }

        $this->assertArrayHasKey($user1Id, $membershipsByUser);
        $this->assertSame($user1Id, $membershipsByUser[$user1Id]['userId']);
        $this->assertSame($user1Name, $membershipsByUser[$user1Id]['userName']);
        $this->assertSame($user1Email, $membershipsByUser[$user1Id]['userEmail']);
        $this->assertSame($user1Phone, $membershipsByUser[$user1Id]['userPhone']);
        $this->assertFalse($membershipsByUser[$user1Id]['mfa']);
        $this->assertNotEmpty($membershipsByUser[$user1Id]['userAccessedAt']);

        $this->assertArrayHasKey($user2Id, $membershipsByUser);
        $this->assertSame($user2Id, $membershipsByUser[$user2Id]['userId']);
        $this->assertSame($user2Name, $membershipsByUser[$user2Id]['userName']);
        $this->assertSame($user2Email, $membershipsByUser[$user2Id]['userEmail']);
        $this->assertSame($user2Phone, $membershipsByUser[$user2Id]['userPhone']);
        $this->assertFalse($membershipsByUser[$user2Id]['mfa']);
        $this->assertNotEmpty($membershipsByUser[$user2Id]['userAccessedAt']);
    }

    public function testMembershipUserAccessedAtDefault(): void
    {
        // A project that never set the policy hides the last access time
        $project = $this->getProject(true);
        $projectId = $project['$id'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/membership-privacy', $serverHeaders);
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertFalse($policy['body']['userAccessedAt']);

        $member = $this->createTeamWithMember($projectId, $serverHeaders);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships', $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['memberships']);

        $this->assertSame('', $this->findMembership($response['body']['memberships'], $member['otherMembershipId'])['userAccessedAt']);
        // A member always sees their own last access time
        $this->assertNotEmpty($this->findMembership($response['body']['memberships'], $member['membershipId'])['userAccessedAt']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships/' . $member['otherMembershipId'], $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['userAccessedAt']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships/' . $member['membershipId'], $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userAccessedAt']);

        // The policy only applies to client requests, an API key still sees it
        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships/' . $member['otherMembershipId'], $serverHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userAccessedAt']);
    }

    public function testMembershipUserAccessedAtPolicy(): void
    {
        $projectId = $this->getProject()['$id'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ];

        $setAccessedAt = function (bool $visible) use ($serverHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $serverHeaders, [
                'userAccessedAt' => $visible,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($visible, $this->getPolicy('membership-privacy')['body']['userAccessedAt']);
        };

        $readPolicy = function () use ($serverHeaders): array {
            $get = $this->client->call(Client::METHOD_GET, '/project/policies/membership-privacy', $serverHeaders);
            $this->assertSame(200, $get['headers']['status-code']);

            $list = $this->client->call(Client::METHOD_GET, '/project/policies', $serverHeaders);
            $this->assertSame(200, $list['headers']['status-code']);

            $byId = [];
            foreach ($list['body']['policies'] as $policy) {
                $byId[$policy['$id']] = $policy;
            }
            $this->assertArrayHasKey('membership-privacy', $byId);

            // Both endpoints report the same policy
            $this->assertSame($get['body'], $byId['membership-privacy']);

            return $get['body'];
        };

        // Only userAccessedAt is toggled below, the rest must survive untouched
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $serverHeaders, [
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => false,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $member = $this->createTeamWithMember($projectId, $serverHeaders);

        $policy = $readPolicy();
        $this->assertFalse($policy['userAccessedAt']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships/' . $member['otherMembershipId'], $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['userAccessedAt']);

        $setAccessedAt(true);

        $policy = $readPolicy();
        $this->assertTrue($policy['userAccessedAt']);
        $this->assertTrue($policy['userId']);
        $this->assertTrue($policy['userEmail']);
        $this->assertTrue($policy['userPhone']);
        $this->assertTrue($policy['userName']);
        $this->assertTrue($policy['userMFA']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships/' . $member['otherMembershipId'], $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['userAccessedAt']);
        $this->assertNotFalse(\strtotime($response['body']['userAccessedAt']));

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships', $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['memberships']);
        $this->assertNotEmpty($this->findMembership($response['body']['memberships'], $member['otherMembershipId'])['userAccessedAt']);

        $setAccessedAt(false);

        $this->assertFalse($readPolicy()['userAccessedAt']);

        $response = $this->client->call(Client::METHOD_GET, '/teams/' . $member['teamId'] . '/memberships', $member['clientHeaders']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $this->findMembership($response['body']['memberships'], $member['otherMembershipId'])['userAccessedAt']);
    }

    /**
     * @param  array<int, array<string, mixed>>  $memberships
     * @return array<string, mixed>
     */
    private function findMembership(array $memberships, string $membershipId): array
    {
        $membershipsById = array_column($memberships, null, '$id');
        $this->assertArrayHasKey($membershipId, $membershipsById);

        return $membershipsById[$membershipId];
    }

    /**
     * Create a team with a signed-in viewer and one other member, both with accessedAt populated.
     *
     * @param  array<string, string>  $serverHeaders
     * @return array{teamId: string, membershipId: string, otherMembershipId: string, clientHeaders: array<string, string>}
     */
    private function createTeamWithMember(string $projectId, array $serverHeaders): array
    {
        $team = $this->client->call(Client::METHOD_POST, '/teams', $serverHeaders, [
            'teamId' => Id::unique(),
            'name' => 'Access Team',
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $viewer = $this->addTeamMember($projectId, $serverHeaders, $teamId, 'Casey Carter');
        $other = $this->addTeamMember($projectId, $serverHeaders, $teamId, 'Dana Dean');

        return [
            'teamId' => $teamId,
            'membershipId' => $viewer['membershipId'],
            'otherMembershipId' => $other['membershipId'],
            'clientHeaders' => $viewer['clientHeaders'],
        ];
    }

    /**
     * Create a user, add them to the team and sign them in so their accessedAt is populated.
     *
     * @param  array<string, string>  $serverHeaders
     * @return array{membershipId: string, clientHeaders: array<string, string>}
     */
    private function addTeamMember(string $projectId, array $serverHeaders, string $teamId, string $name): array
    {
        $email = 'member_' . uniqid() . '@localhost.test';
        $password = 'password1234';

        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => $name,
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $teamId . '/memberships', $serverHeaders, [
            'userId' => $user['body']['$id'],
            'roles' => ['member'],
        ]);
        $this->assertSame(201, $membership['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ];

        // Populate accessedAt
        $response = $this->client->call(Client::METHOD_GET, '/account', $clientHeaders);
        $this->assertSame(200, $response['headers']['status-code']);

        return [
            'membershipId' => $membership['body']['$id'],
            'clientHeaders' => $clientHeaders,
        ];
    }

    public function testMFAFactorsDefaults(): void
    {
        // A project that never set the policy allows native factors and blocks custom
        $project = $this->getProject(true);
        $projectId = $project['$id'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/mfa-factors', $serverHeaders);
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertTrue($policy['body']['totp']);
        $this->assertTrue($policy['body']['email']);
        $this->assertTrue($policy['body']['phone']);
        $this->assertFalse($policy['body']['custom']);

        $list = $this->client->call(Client::METHOD_GET, '/project/policies', $serverHeaders);
        $this->assertSame(200, $list['headers']['status-code']);

        $byId = [];
        foreach ($list['body']['policies'] as $listed) {
            $byId[$listed['$id']] = $listed;
        }
        $this->assertArrayHasKey('mfa-factors', $byId);
        $this->assertSame($policy['body'], $byId['mfa-factors']);

        $member = $this->createUserWithSession($serverHeaders);

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $member['sessionHeaders']);
        $this->assertSame(200, $factors['headers']['status-code']);
        $this->assertFalse($factors['body']['custom']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $member['sessionHeaders'], [
            'factor' => 'custom',
        ]);
        $this->assertSame(501, $challenge['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $challenge['body']['type']);
    }

    public function testMFAFactorsPolicyIntegration(): void
    {
        $project = $this->getProject(true);
        $projectId = $project['$id'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $project['apiKey'],
        ];

        // Step 1: Enable the custom factor and disable email
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/mfa-factors', $serverHeaders, [
            'custom' => true,
            'email' => false,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/mfa-factors', $serverHeaders);
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertTrue($policy['body']['totp']);
        $this->assertFalse($policy['body']['email']);
        $this->assertTrue($policy['body']['phone']);
        $this->assertTrue($policy['body']['custom']);

        // Step 2: A user with a verified email sees the policy reflected in factors
        $member = $this->createUserWithSession($serverHeaders, verifiedEmail: true);

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $member['sessionHeaders']);
        $this->assertSame(200, $factors['headers']['status-code']);
        $this->assertTrue($factors['body']['custom']);
        $this->assertFalse($factors['body']['email']);

        // Step 3: Challenges for a disabled factor are rejected
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $member['sessionHeaders'], [
            'factor' => 'email',
        ]);
        $this->assertSame(501, $challenge['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $challenge['body']['type']);

        // Step 4: The custom factor completes the full challenge flow
        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $member['sessionHeaders'], [
            'factor' => 'custom',
        ]);
        $this->assertSame(201, $challenge['headers']['status-code']);
        $this->assertArrayNotHasKey('code', $challenge['body']);
        $challengeId = $challenge['body']['$id'];

        $secret = $this->client->call(Client::METHOD_GET, '/users/' . $member['userId'] . '/mfa/challenges/' . $challengeId, $serverHeaders);
        $this->assertSame(200, $secret['headers']['status-code']);
        $this->assertNotEmpty($secret['body']['code']);

        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $member['sessionHeaders'], [
            'challengeId' => $challengeId,
            'otp' => $secret['body']['code'],
        ]);
        $this->assertSame(200, $verification['headers']['status-code']);
        $this->assertContains('custom', $verification['body']['factors']);

        // Step 5: Leave a custom challenge pending, then restore email and disable custom again
        $pending = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $member['sessionHeaders'], [
            'factor' => 'custom',
        ]);
        $this->assertSame(201, $pending['headers']['status-code']);

        $pendingSecret = $this->client->call(Client::METHOD_GET, '/users/' . $member['userId'] . '/mfa/challenges/' . $pending['body']['$id'], $serverHeaders);
        $this->assertSame(200, $pendingSecret['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/mfa-factors', $serverHeaders, [
            'custom' => false,
            'email' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Disabling a factor also invalidates challenges issued while it was enabled
        $verification = $this->client->call(Client::METHOD_PUT, '/account/mfa/challenges', $member['sessionHeaders'], [
            'challengeId' => $pending['body']['$id'],
            'otp' => $pendingSecret['body']['code'],
        ]);
        $this->assertSame(501, $verification['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $verification['body']['type']);

        $factors = $this->client->call(Client::METHOD_GET, '/account/mfa/factors', $member['sessionHeaders']);
        $this->assertSame(200, $factors['headers']['status-code']);
        $this->assertFalse($factors['body']['custom']);
        $this->assertTrue($factors['body']['email']);

        $challenge = $this->client->call(Client::METHOD_POST, '/account/mfa/challenges', $member['sessionHeaders'], [
            'factor' => 'custom',
        ]);
        $this->assertSame(501, $challenge['headers']['status-code']);
    }

    /**
     * Create a user with a server-issued session.
     *
     * @param array<string, string> $serverHeaders
     * @return array{userId: string, sessionHeaders: array<string, string>}
     */
    private function createUserWithSession(array $serverHeaders, bool $verifiedEmail = false): array
    {
        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => 'mfa_' . \uniqid() . '@localhost.test',
            'password' => 'password1234',
            'name' => 'Morgan Miller',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        if ($verifiedEmail) {
            $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/verification', $serverHeaders, [
                'emailVerification' => true,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
        }

        $session = $this->client->call(Client::METHOD_POST, '/users/' . $userId . '/sessions', $serverHeaders);
        $this->assertSame(201, $session['headers']['status-code']);

        return [
            'userId' => $userId,
            'sessionHeaders' => [
                'content-type' => 'application/json',
                'x-appwrite-project' => $serverHeaders['x-appwrite-project'],
                'x-appwrite-session' => $session['body']['secret'],
            ],
        ];
    }

    public function testPasswordDictionaryIntegration(): void
    {
        $this->passwordPolicy = 'password-dictionary';

        $this->withPasswordDenyList(function (): void {
            $projectId = $this->getProject()['$id'];
            $apiKey = $this->getProject()['apiKey'];

            $serverHeaders = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ];

            // "password" is the top entry in the common-passwords dictionary and is 8 chars (min length).
            $commonPassword = 'football';

            // Step 1: Disable password dictionary policy
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $serverHeaders, [
                'enabled' => false,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertFalse($this->getPolicy('password-dictionary')['body']['enabled']);

            // Step 2: Create user with common password - should succeed
            $user1 = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
                'userId' => Id::unique(),
                'email' => 'dict_off_' . uniqid() . '@localhost.test',
                'password' => $commonPassword,
                'name' => 'Dictionary Off User',
            ]);
            $this->assertSame(201, $user1['headers']['status-code']);
            $this->assertNotEmpty($user1['body']['$id']);

            // Step 3: Enable password dictionary policy
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $serverHeaders, [
                'enabled' => true,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertTrue($this->getPolicy('password-dictionary')['body']['enabled']);

            // Step 4: Creating another user with the common password must fail
            $user2 = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
                'userId' => Id::unique(),
                'email' => 'dict_on_' . uniqid() . '@localhost.test',
                'password' => $commonPassword,
                'name' => 'Dictionary On User',
            ]);
            $this->assertSame(400, $user2['headers']['status-code']);

            // Cleanup: disable policy
            $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $serverHeaders, [
                'enabled' => false,
            ]);
        });
    }

    public function testPasswordHistoryIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        // Step 1: Enable password history policy with limit 3
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $serverHeaders, [
            'total' => 3,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(3, $this->getPolicy('password-history')['body']['total']);

        $firstPassword = 'firstpassword';
        $secondPassword = 'secondpassword';
        $thirdPassword = 'thirdpassword';
        $fourthPassword = 'fourthpassword';

        // Step 2: Sign up user with firstpassword (policy on, so signup populates history)
        $email = 'history_' . uniqid() . '@localhost.test';
        $userId = Id::unique();

        $account = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'userId' => $userId,
            'email' => $email,
            'password' => $firstPassword,
            'name' => 'History User',
        ]);
        $this->assertSame(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $firstPassword,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $sessionCookie = $session['cookies']['a_session_' . $projectId];

        $clientHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionCookie,
        ];

        // Change password: first -> second
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $clientHeaders, [
            'password' => $secondPassword,
            'oldPassword' => $firstPassword,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Change password: second -> third
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $clientHeaders, [
            'password' => $thirdPassword,
            'oldPassword' => $secondPassword,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Step 3: Attempt to reuse each of the 3 previous passwords - all should fail
        foreach ([$firstPassword, $secondPassword, $thirdPassword] as $reused) {
            $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $clientHeaders, [
                'password' => $reused,
                'oldPassword' => $thirdPassword,
            ]);
            $this->assertSame(400, $response['headers']['status-code'], 'Reusing password "' . $reused . '" should be blocked by history policy');
            $this->assertSame('password_recently_used', $response['body']['type']);
        }

        // Step 4: Setting fourthpassword succeeds
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $clientHeaders, [
            'password' => $fourthPassword,
            'oldPassword' => $thirdPassword,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Verify the new password works by signing in again
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $fourthPassword,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        // Step 5: Disable password history policy
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $serverHeaders, [
            'total' => null,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $this->getPolicy('password-history')['body']['total']);

        // Step 6: With policy off, reusing any previous password should succeed, as should setting a brand new one.
        // oldPassword must match current password, so walk through each previous password sequentially.
        $fifthPassword = 'fifthpassword';
        $chain = [
            [$fourthPassword, $firstPassword],
            [$firstPassword, $secondPassword],
            [$secondPassword, $thirdPassword],
            [$thirdPassword, $fourthPassword],
            [$fourthPassword, $fifthPassword],
        ];

        foreach ($chain as [$current, $next]) {
            $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $clientHeaders, [
                'password' => $next,
                'oldPassword' => $current,
            ]);
            $this->assertSame(200, $response['headers']['status-code'], 'Changing password from "' . $current . '" to "' . $next . '" should succeed with history policy disabled');
        }

        // Verify the final password works by signing in
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $fifthPassword,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
    }

    public function testPasswordPersonalDataIntegration(): void
    {
        $this->passwordPolicy = 'password-personal-data';

        $this->withPasswordDenyList(function (): void {
            $projectId = $this->getProject()['$id'];
            $apiKey = $this->getProject()['apiKey'];

            $serverHeaders = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $apiKey,
            ];

            $setPersonalData = function (bool $enabled) use ($serverHeaders): void {
                $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $serverHeaders, [
                    'enabled' => $enabled,
                ]);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame($enabled, $this->getPolicy('password-personal-data')['body']['enabled']);
            };

            $buildCases = function (): array {
                $suffix = \uniqid();
                $userId = 'personaluser' . $suffix;
                $emailLocal = 'personalmail' . $suffix;
                $email = $emailLocal . '@localhost.test';
                $name = 'Personalname' . $suffix;
                // testMembershipPrivacyIntegration gives +12025550101 and +12025550102 to users of the same project
                $phone = '+12025550' . \rand(200, 999);

                return [
                    'userId' => [
                        'userId' => $userId,
                        'email' => 'safe_' . $suffix . '@localhost.test',
                        'phone' => '+12025559' . \str_pad((string) \rand(100, 999), 3, '0', STR_PAD_LEFT),
                        'name' => 'Safe Name',
                        'password' => $userId . 'extra',
                    ],
                    'email' => [
                        'userId' => 'safeid' . $suffix,
                        'email' => $email,
                        'phone' => '+12025558' . \str_pad((string) \rand(100, 999), 3, '0', STR_PAD_LEFT),
                        'name' => 'Safe Name',
                        'password' => 'prefix_' . $emailLocal . '_suffix',
                    ],
                    'name' => [
                        'userId' => 'safeid2' . $suffix,
                        'email' => 'safename_' . $suffix . '@localhost.test',
                        'phone' => '+12025557' . \str_pad((string) \rand(100, 999), 3, '0', STR_PAD_LEFT),
                        'name' => $name,
                        'password' => 'prefix' . $name . 'xyz',
                    ],
                    'phone' => [
                        'userId' => 'safeid3' . $suffix,
                        'email' => 'safephone_' . $suffix . '@localhost.test',
                        'phone' => $phone,
                        'name' => 'Safe Name',
                        'password' => 'prefix' . \str_replace('+', '', $phone) . 'xyz',
                    ],
                ];
            };

            $createUser = function (array $params) use ($serverHeaders): array {
                return $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
                    'userId' => $params['userId'],
                    'email' => $params['email'],
                    'phone' => $params['phone'],
                    'password' => $params['password'],
                    'name' => $params['name'],
                ]);
            };

            // Step 1: Enable password personal data policy
            $setPersonalData(true);

            // Step 2: Each of the four personal-data fields in the password must block user creation
            foreach ($buildCases() as $field => $params) {
                $response = $createUser($params);
                $this->assertSame(400, $response['headers']['status-code'], 'Password containing ' . $field . ' should be rejected');
                $this->assertSame('password_personal_data', $response['body']['type']);
            }

            // Step 3: Disable password personal data policy
            $setPersonalData(false);

            // Step 4: The same categories of passwords should now be accepted (fresh data to avoid uniqueness conflicts)
            foreach ($buildCases() as $field => $params) {
                $response = $createUser($params);
                $this->assertSame(201, $response['headers']['status-code'], 'Password containing ' . $field . ' should be accepted with policy disabled: ' . \json_encode($response['body']));
                $this->assertSame($params['userId'], $response['body']['$id']);
            }
        });
    }

    // Reported as breached by the mock adapter, see Appwrite\Auth\Validator\PasswordPwned\Mock
    private const PWNED_PASSWORD = 'pwned-fixture-common';

    public function testDefaultsOnNewProject(): void
    {
        // A project created through the real endpoint, so these are the shipped defaults
        $project = $this->getProject(fresh: true);

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
            'x-appwrite-key' => $project['apiKey'],
        ];

        $response = $this->client->call(Client::METHOD_GET, '/project/policies/password-pwned', $headers);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('password-pwned', $response['body']['$id']);

        // Breached passwords are looked up out of the box
        $this->assertTrue($response['body']['enabled']);

        // Blocking stays opt-in
        $this->assertFalse($response['body']['sessions']);
        $this->assertFalse($response['body']['users']);

        // A breached password is recorded, not rejected, without touching the policy
        $email = 'pwned_default_' . \uniqid() . '@localhost.test';

        $response = $this->client->call(Client::METHOD_POST, '/users', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Default Policy User',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        // Signing in with it is allowed too
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $project['$id'],
        ], [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
    }

    public function testCreateUserWithPolicyDisabled(): void
    {
        // Disabled turns the integration off, so the blocking options have nothing to act on
        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => true, 'users' => true]);

        /**
         * Test for SUCCESS
         */
        $email = 'pwned_off_' . \uniqid() . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Pwned Off User',
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertNotEmpty($user['body']['$id']);
        $this->assertNull($user['body']['passwordPwned']);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['body']['$id'] . '/password', $this->serverHeaders(), [
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNull($response['body']['passwordPwned']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        // Nothing was looked up, so nothing was recorded
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNull($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => false, 'users' => false]);
    }

    public function testCreateUserWithPolicyEnabled(): void
    {
        /**
         * Test for SUCCESS
         */
        // Enabled alone records the outcome, and the sessions option does not touch sign-up
        $this->setPasswordPwnedPolicy(['enabled' => true, 'sessions' => true, 'users' => false]);

        $response = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_on_' . \uniqid() . '@localhost.test',
            'password' => self::PWNED_PASSWORD,
            'name' => 'Pwned On User',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        $this->setPasswordPwnedPolicy(['sessions' => false, 'users' => true]);

        $response = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_blocked_' . \uniqid() . '@localhost.test',
            'password' => self::PWNED_PASSWORD,
            'name' => 'Pwned Blocked User',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_clean_' . \uniqid() . '@localhost.test',
            'password' => $this->cleanPassword(),
            'name' => 'Clean User',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertFalse($response['body']['passwordPwned']);

        // Importing an already hashed password never exposes the plaintext, so the policy cannot apply
        $response = $this->client->call(Client::METHOD_POST, '/users/sha', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_hashed_' . \uniqid() . '@localhost.test',
            'password' => \sha1(self::PWNED_PASSWORD),
            'passwordVersion' => 'sha1',
            'name' => 'Hashed User',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertNull($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => false, 'users' => false]);
    }

    public function testUpdateUserPasswordWithPolicyEnabled(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => false]);

        $user = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_update_' . \uniqid() . '@localhost.test',
            'password' => $this->cleanPassword(),
            'name' => 'Update User',
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertFalse($user['body']['passwordPwned']);
        $userId = $user['body']['$id'];

        /**
         * Test for SUCCESS
         */
        // Without the users option a breached password is recorded and kept
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $this->serverHeaders(), [
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        $this->setPasswordPwnedPolicy(['users' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $this->serverHeaders(), [
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $this->serverHeaders(), [
            'password' => $this->cleanPassword(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        // Clearing the password is not a password to check
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $this->serverHeaders(), [
            'password' => '',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNull($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testCreateAccountWithPolicyEnabled(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => false]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_account_recorded_' . \uniqid() . '@localhost.test',
            'password' => self::PWNED_PASSWORD,
            'name' => 'Pwned Account',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        $this->setPasswordPwnedPolicy(['users' => true]);

        $response = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_account_' . \uniqid() . '@localhost.test',
            'password' => self::PWNED_PASSWORD,
            'name' => 'Pwned Account',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_account_clean_' . \uniqid() . '@localhost.test',
            'password' => $this->cleanPassword(),
            'name' => 'Clean Account',
        ]);

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertFalse($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testUpdateAccountPasswordWithPolicyEnabled(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => false]);

        $email = 'pwned_session_' . \uniqid() . '@localhost.test';
        $password = $this->cleanPassword();

        $account = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Session Account',
        ]);

        $this->assertSame(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $session['headers']['status-code']);

        $headers = \array_merge($this->clientHeaders(), [
            'cookie' => 'a_session_' . $this->getProject()['$id'] . '=' . $session['cookies']['a_session_' . $this->getProject()['$id']],
        ]);

        /**
         * Test for SUCCESS
         */
        // Without the users option a breached password is recorded and kept
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => self::PWNED_PASSWORD,
            'oldPassword' => $password,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        $this->setPasswordPwnedPolicy(['users' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => self::PWNED_PASSWORD,
            'oldPassword' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => $this->cleanPassword(),
            'oldPassword' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testUpdateAccountRecoveryWithPolicyEnabled(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => true]);

        $email = 'pwned_recovery_' . \uniqid() . '@localhost.test';

        $account = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $this->cleanPassword(),
            'name' => 'Recovery Account',
        ]);

        $this->assertSame(201, $account['headers']['status-code']);
        $userId = $account['body']['$id'];

        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $this->clientHeaders(), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertSame(201, $recovery['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink($lastEmail['html'])['secret'];

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $this->clientHeaders(), [
            'userId' => $userId,
            'secret' => $secret,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        // Without the users option the same reset goes through and is recorded
        $this->setPasswordPwnedPolicy(['users' => false]);

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $this->clientHeaders(), [
            'userId' => $userId,
            'secret' => $secret,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testSignInBlockedUntilReset(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $email = 'pwned_signin_' . \uniqid() . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Sign In User',
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertNull($user['body']['passwordPwned']);

        /**
         * Test for SUCCESS
         */
        // Enabled records the breach on sign-in; the users option is about sign-up and never refuses a sign-in
        $this->setPasswordPwnedPolicy(['enabled' => true, 'sessions' => false, 'users' => true]);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        $this->setPasswordPwnedPolicy(['sessions' => true]);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(412, $response['headers']['status-code']);
        $this->assertSame('user_password_reset_required', $response['body']['type']);

        // A wrong password is still reported as such, not as a reset
        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => 'wrong-' . self::PWNED_PASSWORD,
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_credentials', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $password = $this->cleanPassword();

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $user['body']['$id'] . '/password', $this->serverHeaders(), [
            'password' => $password,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => false, 'users' => false]);
    }

    public function testCreateSessionWithCleanPassword(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $email = 'pwned_sessions_' . \uniqid() . '@localhost.test';
        $password = $this->cleanPassword();

        $user = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Sessions User',
        ]);

        $this->assertSame(201, $user['headers']['status-code']);
        $this->assertNull($user['body']['passwordPwned']);

        /**
         * Test for SUCCESS
         */
        // The sessions option only refuses breached passwords; a clean sign-in goes through and is recorded as clean
        $this->setPasswordPwnedPolicy(['enabled' => true, 'sessions' => true]);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $user['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => false]);
    }

    public function testUpdateAnonymousAccountEmail(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => true]);

        $headers = $this->anonymousHeaders();
        $email = 'pwned_anonymous_' . \uniqid() . '@localhost.test';

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        // Strength policy
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->serverHeaders(), ['min' => 12]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => $email,
            'password' => 'Short1!x',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->serverHeaders(), ['min' => 8]);

        // Dictionary policy
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->serverHeaders(), ['enabled' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => $email,
            'password' => 'football',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->serverHeaders(), ['enabled' => false]);

        // Personal data policy
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->serverHeaders(), ['enabled' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => $email,
            'password' => \explode('@', $email)[0] . '-Pw!',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_personal_data', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->serverHeaders(), ['enabled' => false]);

        /**
         * Test for SUCCESS
         */
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->serverHeaders(), ['total' => 1]);

        $password = $this->cleanPassword();

        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($email, $response['body']['email']);

        // The first password entered the history, so it cannot be reused
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => $password,
            'oldPassword' => $password,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_recently_used', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->serverHeaders(), ['total' => 0]);
        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testUpdateAnonymousAccountPhone(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => true]);

        $headers = $this->anonymousHeaders();
        $phone = '+15' . \random_int(100000000, 999999999);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $headers, [
            'phone' => $phone,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_pwned', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $headers, [
            'phone' => $phone,
            'password' => 'short',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // Dictionary policy
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->serverHeaders(), ['enabled' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $headers, [
            'phone' => $phone,
            'password' => 'football',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->serverHeaders(), ['enabled' => false]);

        // Personal data policy
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->serverHeaders(), ['enabled' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $headers, [
            'phone' => $phone,
            'password' => 'pw-' . \substr($phone, 1) . '!',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_personal_data', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->serverHeaders(), ['enabled' => false]);

        /**
         * Test for SUCCESS
         */
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->serverHeaders(), ['total' => 1]);

        $password = $this->cleanPassword();

        $response = $this->client->call(Client::METHOD_PATCH, '/account/phone', $headers, [
            'phone' => $phone,
            'password' => $password,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($phone, $response['body']['phone']);

        // The first password entered the history, so it cannot be reused
        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => $password,
            'oldPassword' => $password,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('password_recently_used', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->serverHeaders(), ['total' => 0]);
        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testUpdateAccountEmailWithExistingPassword(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $email = 'pwned_existing_' . \uniqid() . '@localhost.test';

        $account = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Existing Account',
        ]);

        $this->assertSame(201, $account['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(201, $session['headers']['status-code']);

        $projectId = $this->getProject()['$id'];
        $headers = \array_merge($this->clientHeaders(), [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);

        // Policies tightened after the password was set only apply to new passwords
        $this->setPasswordPwnedPolicy(['enabled' => true, 'users' => true]);
        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->serverHeaders(), ['min' => 20]);

        /**
         * Test for SUCCESS
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => 'pwned_existing_new_' . \uniqid() . '@localhost.test',
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $headers, [
            'email' => 'pwned_existing_wrong_' . \uniqid() . '@localhost.test',
            'password' => 'wrong-' . self::PWNED_PASSWORD,
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_credentials', $response['body']['type']);

        $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->serverHeaders(), ['min' => 8]);
        $this->setPasswordPwnedPolicy(['enabled' => false, 'users' => false]);
    }

    public function testPasswordPwnedFlag(): void
    {
        // Policy off: nothing is known about the password
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $emailA = 'pwned_flag_a_' . \uniqid() . '@localhost.test';

        $userA = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => $emailA,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Flag User A',
        ]);

        $this->assertSame(201, $userA['headers']['status-code']);
        $this->assertArrayHasKey('passwordPwned', $userA['body']);
        $this->assertNull($userA['body']['passwordPwned']);

        // Policy on: a clean password is recorded as clean
        $this->setPasswordPwnedPolicy(['enabled' => true]);

        $userB = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_flag_b_' . \uniqid() . '@localhost.test',
            'password' => $this->cleanPassword(),
            'name' => 'Flag User B',
        ]);

        $this->assertSame(201, $userB['headers']['status-code']);
        $this->assertFalse($userB['body']['passwordPwned']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userB['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        // A hashed import never sees the plaintext, so nothing is known
        $userC = $this->client->call(Client::METHOD_POST, '/users/sha', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => 'pwned_flag_c_' . \uniqid() . '@localhost.test',
            'password' => \sha1(self::PWNED_PASSWORD),
            'passwordVersion' => 'sha1',
            'name' => 'Flag User C',
        ]);

        $this->assertSame(201, $userC['headers']['status-code']);
        $this->assertNull($userC['body']['passwordPwned']);

        // Signing in records a breached password without refusing it, on the users and the account API
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $emailA,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(201, $session['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userA['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('passwordPwned', $response['body']);
        $this->assertTrue($response['body']['passwordPwned']);

        $projectId = $this->getProject()['$id'];
        $response = $this->client->call(Client::METHOD_GET, '/account', \array_merge($this->clientHeaders(), [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]));

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('passwordPwned', $response['body']);
        $this->assertTrue($response['body']['passwordPwned']);

        // A user that was never checked reports the flag as null on the users API
        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userC['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('passwordPwned', $response['body']);
        $this->assertNull($response['body']['passwordPwned']);

        // Listing users returns the flag and can filter on it
        $userAId = $userA['body']['$id'];
        $userBId = $userB['body']['$id'];
        $userCId = $userC['body']['$id'];

        $list = function (?string $filter) {
            $queries = [
                Query::orderDesc('$createdAt')->toString(),
                Query::limit(100)->toString(),
            ];

            if ($filter !== null) {
                \array_unshift($queries, $filter);
            }

            $response = $this->client->call(Client::METHOD_GET, '/users', $this->serverHeaders(), [
                'queries' => $queries,
            ]);

            $this->assertSame(200, $response['headers']['status-code']);

            $users = [];
            foreach ($response['body']['users'] as $user) {
                $users[$user['$id']] = $user;
            }

            return $users;
        };

        // Every listed user carries the flag, whether or not it was ever checked
        $listed = $list(null);

        $this->assertArrayHasKey('passwordPwned', $listed[$userAId]);
        $this->assertTrue($listed[$userAId]['passwordPwned']);
        $this->assertFalse($listed[$userBId]['passwordPwned']);
        $this->assertNull($listed[$userCId]['passwordPwned']);

        // Breached passwords only
        $listed = $list(Query::equal('passwordPwned', [true])->toString());

        $this->assertArrayHasKey($userAId, $listed);
        $this->assertArrayNotHasKey($userBId, $listed);
        $this->assertArrayNotHasKey($userCId, $listed);

        foreach ($listed as $user) {
            $this->assertTrue($user['passwordPwned']);
        }

        // Clean passwords only
        $listed = $list(Query::equal('passwordPwned', [false])->toString());

        $this->assertArrayHasKey($userBId, $listed);
        $this->assertArrayNotHasKey($userAId, $listed);
        $this->assertArrayNotHasKey($userCId, $listed);

        foreach ($listed as $user) {
            $this->assertFalse($user['passwordPwned']);
        }

        // Never checked
        $listed = $list(Query::isNull('passwordPwned')->toString());

        $this->assertArrayHasKey($userCId, $listed);
        $this->assertArrayNotHasKey($userAId, $listed);
        $this->assertArrayNotHasKey($userBId, $listed);

        foreach ($listed as $user) {
            $this->assertNull($user['passwordPwned']);
        }

        // Checked at least once
        $listed = $list(Query::isNotNull('passwordPwned')->toString());

        $this->assertArrayHasKey($userAId, $listed);
        $this->assertArrayHasKey($userBId, $listed);
        $this->assertArrayNotHasKey($userCId, $listed);

        foreach ($listed as $user) {
            $this->assertNotNull($user['passwordPwned']);
        }

        // A clean password clears the flag
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userA['body']['$id'] . '/password', $this->serverHeaders(), [
            'password' => $this->cleanPassword(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        // Without the policy a new password is unknown again
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userA['body']['$id'] . '/password', $this->serverHeaders(), [
            'password' => $this->cleanPassword(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNull($response['body']['passwordPwned']);

        // Clearing the password clears the flag
        $this->setPasswordPwnedPolicy(['enabled' => true]);

        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userB['body']['$id'] . '/password', $this->serverHeaders(), [
            'password' => '',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNull($response['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => false]);
    }

    public function testPasswordPwnedFlagOnAccount(): void
    {
        $this->setPasswordPwnedPolicy(['enabled' => true]);

        $email = 'pwned_flag_account_' . \uniqid() . '@localhost.test';
        $password = $this->cleanPassword();

        /**
         * Test for SUCCESS
         */
        $account = $this->client->call(Client::METHOD_POST, '/account', $this->clientHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Flag Account',
        ]);

        $this->assertSame(201, $account['headers']['status-code']);
        $this->assertFalse($account['body']['passwordPwned']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $session['headers']['status-code']);

        $projectId = $this->getProject()['$id'];
        $headers = \array_merge($this->clientHeaders(), [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);

        $response = $this->client->call(Client::METHOD_GET, '/account', $headers);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        $response = $this->client->call(Client::METHOD_PATCH, '/account/password', $headers, [
            'password' => $this->cleanPassword(),
            'oldPassword' => $password,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        // Recovery records the new password too
        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $this->clientHeaders(), [
            'email' => $email,
            'url' => 'http://localhost/recovery',
        ]);

        $this->assertSame(201, $recovery['headers']['status-code']);

        $lastEmail = $this->getLastEmailByAddress($email, function ($email) {
            $this->assertStringContainsString('Password Reset', (string) $email['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink($lastEmail['html'])['secret'];

        $response = $this->client->call(Client::METHOD_PUT, '/account/recovery', $this->clientHeaders(), [
            'userId' => $account['body']['$id'],
            'secret' => $secret,
            'password' => $this->cleanPassword(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $account['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        // Anonymous conversions record the first password
        $response = $this->client->call(Client::METHOD_PATCH, '/account/email', $this->anonymousHeaders(), [
            'email' => 'pwned_flag_anonymous_' . \uniqid() . '@localhost.test',
            'password' => $this->cleanPassword(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['passwordPwned']);

        /**
         * Test for FAILURE
         */
        // A refused sign-in still records the breach first
        $this->setPasswordPwnedPolicy(['enabled' => false]);

        $emailD = 'pwned_flag_d_' . \uniqid() . '@localhost.test';

        $userD = $this->client->call(Client::METHOD_POST, '/users', $this->serverHeaders(), [
            'userId' => Id::unique(),
            'email' => $emailD,
            'password' => self::PWNED_PASSWORD,
            'name' => 'Flag User D',
        ]);

        $this->assertSame(201, $userD['headers']['status-code']);
        $this->assertNull($userD['body']['passwordPwned']);

        $this->setPasswordPwnedPolicy(['enabled' => true, 'sessions' => true, 'users' => false]);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->clientHeaders(), [
            'email' => $emailD,
            'password' => self::PWNED_PASSWORD,
        ]);

        $this->assertSame(412, $response['headers']['status-code']);
        $this->assertSame('user_password_reset_required', $response['body']['type']);

        $response = $this->client->call(Client::METHOD_GET, '/users/' . $userD['body']['$id'], $this->serverHeaders());

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertTrue($response['body']['passwordPwned']);

        // Filtering on an attribute outside the whitelist is rejected
        $response = $this->client->call(Client::METHOD_GET, '/users', $this->serverHeaders(), [
            'queries' => [Query::equal('passwordHistory', ['x'])->toString()],
        ]);

        $this->assertSame(400, $response['headers']['status-code']);

        $this->setPasswordPwnedPolicy(['enabled' => false, 'sessions' => false, 'users' => false]);
    }

    /**
     * Client headers carrying a fresh anonymous session.
     *
     * @return array<string, string>
     */
    private function anonymousHeaders(): array
    {
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', $this->clientHeaders());

        $this->assertSame(201, $session['headers']['status-code']);

        $projectId = $this->getProject()['$id'];

        return \array_merge($this->clientHeaders(), [
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ]);
    }

    /**
     * @param array<string, bool|int|string> $params
     */
    private function setPasswordPwnedPolicy(array $params): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-pwned', $this->serverHeaders(), $params);

        $this->assertSame(200, $response['headers']['status-code']);
    }

    /**
     * @return array<string, string>
     */
    private function serverHeaders(): array
    {
        return \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
    }

    /**
     * @return array<string, string>
     */
    private function clientHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    private function cleanPassword(): string
    {
        return 'Clean-' . \uniqid() . '-Pw!';
    }

    public function testDefaults(): void
    {
        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/password-rotation', $this->rotationServerHeaders());

        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertFalse($policy['body']['enabled']);
        $this->assertSame(31536000, $policy['body']['maxAge']);

        $email = Id::unique() . '@localhost.test';
        $password = 'Rotation-' . Id::unique();
        $userId = $this->createUser($email, $password);
        $this->setPasswordUpdate($userId, DateTime::format(new \DateTime('-366 days')));

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $session['headers']['status-code']);
    }

    public function testCreateSession(): void
    {
        $email = Id::unique() . '@localhost.test';
        $password = 'Rotation-' . Id::unique();
        $userId = $this->createUser($email, $password);

        try {
            $this->updatePasswordRotationPolicy(true, 86400);

            foreach (['now', '-23 hours'] as $age) {
                $this->setPasswordUpdate($userId, DateTime::format(new \DateTime($age)));
                $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                    'email' => $email,
                    'password' => $password,
                ]);

                $this->assertSame(201, $session['headers']['status-code']);
            }

            $this->setPasswordUpdate($userId, DateTime::format(new \DateTime('-25 hours')));
            $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', $this->rotationServerHeaders());
            $this->assertSame(200, $sessions['headers']['status-code']);
            $total = $sessions['body']['total'];

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => $password,
            ]);

            $this->assertSame(412, $session['headers']['status-code']);
            $this->assertSame('user_password_reset_required', $session['body']['type']);
            $this->assertArrayNotHasKey('a_session_' . $this->getProject()['$id'], $session['cookies']);

            $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId . '/sessions', $this->rotationServerHeaders());
            $this->assertSame(200, $sessions['headers']['status-code']);
            $this->assertSame($total, $sessions['body']['total']);

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => 'Wrong-' . $password,
            ]);

            $this->assertSame(401, $session['headers']['status-code']);
            $this->assertSame('user_invalid_credentials', $session['body']['type']);

            $this->updatePasswordRotationPolicy(true, 172800);
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);

            $this->updatePasswordRotationPolicy(false, 86400);
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);
        } finally {
            $this->updatePasswordRotationPolicy(false, 31536000);
        }
    }

    public function testCreateSessionAfterRecovery(): void
    {
        $email = Id::unique() . '@localhost.test';
        $password = 'Rotation-' . Id::unique();
        $userId = $this->createUser($email, $password);
        $this->setPasswordUpdate($userId, DateTime::format(new \DateTime('-2 days')));

        try {
            $this->updatePasswordRotationPolicy(true, 86400);
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(412, $session['headers']['status-code']);

            $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $this->rotationClientHeaders(), [
                'email' => $email,
                'url' => 'http://localhost/recovery',
            ]);
            $this->assertSame(201, $recovery['headers']['status-code']);

            $mail = $this->getLastEmailByAddress($email, function ($mail) {
                $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
            });
            $secret = $this->extractQueryParamsFromEmailLink($mail['html'])['secret'];
            $password = 'Reset-' . Id::unique();

            $recovery = $this->client->call(Client::METHOD_PUT, '/account/recovery', $this->rotationClientHeaders(), [
                'userId' => $userId,
                'secret' => $secret,
                'password' => $password,
            ]);
            $this->assertSame(200, $recovery['headers']['status-code']);

            $user = $this->client->call(Client::METHOD_GET, '/users/' . $userId, $this->rotationServerHeaders());
            $this->assertSame(200, $user['headers']['status-code']);
            $this->assertGreaterThan(new \DateTime('-1 day'), new \DateTime($user['body']['passwordUpdate']));

            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $this->rotationClientHeaders(), [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);
        } finally {
            $this->updatePasswordRotationPolicy(false, 31536000);
        }
    }

    private function createUser(string $email, string $password): string
    {
        $user = $this->client->call(Client::METHOD_POST, '/users', $this->rotationServerHeaders(), [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);

        $this->assertSame(201, $user['headers']['status-code']);

        return $user['body']['$id'];
    }

    private function setPasswordUpdate(string $userId, string $date): void
    {
        $seed = function () use ($userId, $date) {
            global $register;
            $pools = $register->get('pools');
            $cache = $register->get('cache');
            $authorization = new Authorization();
            $factory = $register->get('databaseFactory')($pools, $cache, $authorization);

            $authorization->skip(function () use ($factory, $userId, $date) {
                $project = $factory->platform()->getDocument('projects', $this->getProject()['$id']);
                $database = $factory->project($project);
                $database->updateDocument('users', $userId, new Document([
                    'passwordUpdate' => $date,
                ]));
                $database->purgeCachedDocument('users', $userId);
            });
        };

        if (\Swoole\Coroutine::getCid() >= 0) {
            $seed();
        } else {
            \Swoole\Coroutine\run($seed);
        }
    }

    private function updatePasswordRotationPolicy(bool $enabled, int $maxAge): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->rotationServerHeaders(), [
            'enabled' => $enabled,
            'maxAge' => $maxAge,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
    }

    private function rotationServerHeaders(): array
    {
        return array_merge($this->rotationClientHeaders(), $this->getHeaders());
    }

    private function rotationClientHeaders(): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
    }

    public function testPasswordStrengthIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
            'x-appwrite-response-format' => '1.9.4',
        ];

        $signupHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $serverHeaders, [
            'min' => 12,
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(12, $response['body']['min']);
        $this->assertTrue($response['body']['uppercase']);
        $this->assertTrue($response['body']['lowercase']);
        $this->assertTrue($response['body']['number']);
        $this->assertTrue($response['body']['symbols']);

        $weak = $this->client->call(Client::METHOD_POST, '/account', $signupHeaders, [
            'userId' => Id::unique(),
            'email' => 'strength_weak_' . uniqid() . '@localhost.test',
            'password' => 'password123!',
            'name' => 'Weak Password User',
        ]);

        $this->assertSame(400, $weak['headers']['status-code']);

        $valid = $this->client->call(Client::METHOD_POST, '/account', $signupHeaders, [
            'userId' => Id::unique(),
            'email' => 'strength_valid_' . uniqid() . '@localhost.test',
            'password' => 'Password123!',
            'name' => 'Valid Password User',
        ]);

        $this->assertSame(201, $valid['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $serverHeaders, [
            'min' => 8,
            'uppercase' => false,
            'lowercase' => false,
            'number' => false,
            'symbols' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
    }

    public function testSessionAlertIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];
        $password = 'password1234';

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $setSessionAlert = function (bool $enabled) use ($serverHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', $serverHeaders, [
                'enabled' => $enabled,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($enabled, $this->getPolicy('session-alert')['body']['enabled']);
        };

        $createUser = function (string $email) use ($serverHeaders, $password): void {
            $response = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => $password,
                'name' => 'Alert User',
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
        };

        $createSession = function (string $email) use ($publicHeaders, $password): void {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
        };

        $countEmailsTo = function (string $address): int {
            $emails = \json_decode(\file_get_contents('http://maildev:1080/email'), true) ?? [];
            $count = 0;
            foreach ($emails as $email) {
                foreach ($email['to'] ?? [] as $recipient) {
                    if (($recipient['address'] ?? '') === $address) {
                        $count++;
                    }
                }
            }
            return $count;
        };

        $assertEmailCountStays = function (string $address, int $expected, int $seconds) use ($countEmailsTo): void {
            $deadline = \microtime(true) + $seconds;
            while (\microtime(true) < $deadline) {
                $this->assertSame($expected, $countEmailsTo($address), 'Unexpected email count for ' . $address);
                \usleep(500_000);
            }
        };

        // Step 1: Disable session alerts
        $setSessionAlert(false);

        // Step 2: Create user1 and two sessions
        $user1Email = 'alert1_' . uniqid() . '@localhost.test';
        $createUser($user1Email);
        $createSession($user1Email);
        $createSession($user1Email);

        // Step 3: No alert should arrive in the next 10 seconds
        $assertEmailCountStays($user1Email, 0, 10);

        // Step 4: Enable session alerts
        $setSessionAlert(true);

        // Step 5: Create user2 and one session
        $user2Email = 'alert2_' . uniqid() . '@localhost.test';
        $createUser($user2Email);
        $createSession($user2Email);

        // Step 6: First session never alerts, so nothing arrives in 10 seconds
        $assertEmailCountStays($user2Email, 0, 10);

        // Step 7: Create the second session for user2
        $createSession($user2Email);

        // Step 8: Session alert email should eventually arrive
        $this->assertEventually(function () use ($countEmailsTo, $user2Email) {
            $this->assertSame(1, $countEmailsTo($user2Email));
        }, 15_000, 500);

        // Step 9: Disable session alerts
        $setSessionAlert(false);

        // Step 10: Create the third session for user2
        $createSession($user2Email);

        // Step 11: No additional alert email should arrive in 10 seconds
        $assertEmailCountStays($user2Email, 1, 10);
    }

    public function testSessionDurationIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $setDuration = function (int $seconds) use ($serverHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $serverHeaders, [
                'duration' => $seconds,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($seconds, $this->getPolicy('session-duration')['body']['duration']);
        };

        // Step 1: Set session duration to 60 seconds (the policy minimum)
        $setDuration(60);

        // Step 2: Create user and a session
        $email = 'duration_' . uniqid() . '@localhost.test';
        $password = 'password1234';

        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Duration User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
        $sessionCookie = $session['cookies']['a_session_' . $projectId];

        $accountHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $sessionCookie,
        ];

        $response = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertSame(200, $response['headers']['status-code']);

        // Step 3: Poll until the 60s TTL elapses - session should expire
        $this->assertEventually(function () use ($accountHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
            $this->assertSame(401, $response['headers']['status-code']);
        }, 75_000, 500);

        // Step 4: Raise duration to 120s - same session should still not be usable
        $setDuration(120);

        $response = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertSame(401, $response['headers']['status-code']);

        // Step 5: Set duration to 1 year
        $setDuration(31536000);

        // Step 6: Same session should still not be usable
        $response = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders);
        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testSessionInvalidationIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $setInvalidation = function (bool $enabled) use ($serverHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', $serverHeaders, [
                'enabled' => $enabled,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($enabled, $this->getPolicy('session-invalidation')['body']['enabled']);
        };

        $accountHeaders = function (string $sessionCookie) use ($projectId): array {
            return [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $sessionCookie,
            ];
        };

        $getAccount = function (string $sessionCookie) use ($accountHeaders): array {
            return $this->client->call(Client::METHOD_GET, '/account', $accountHeaders($sessionCookie));
        };

        // Step 1: Disable session invalidation
        $setInvalidation(false);

        // Step 2: Create user and two sessions
        $email = 'invalidation_' . uniqid() . '@localhost.test';
        $firstPassword = 'firstpassword';

        $user = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $firstPassword,
            'name' => 'Invalidation User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);
        $userId = $user['body']['$id'];

        $login = function (string $password) use ($publicHeaders, $email, $projectId): string {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            return $response['cookies']['a_session_' . $projectId];
        };

        $session1 = $login($firstPassword);
        $session2 = $login($firstPassword);

        $this->assertSame(200, $getAccount($session1)['headers']['status-code']);
        $this->assertSame(200, $getAccount($session2)['headers']['status-code']);

        // Step 3: Change password while invalidation is disabled - both sessions survive
        $secondPassword = 'secondpassword';
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $serverHeaders, [
            'password' => $secondPassword,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $this->assertEventually(function () use ($getAccount, $session1, $session2) {
            $this->assertSame(200, $getAccount($session1)['headers']['status-code']);
            $this->assertSame(200, $getAccount($session2)['headers']['status-code']);
        }, 15_000, 500);

        // Step 4: Enable session invalidation
        $setInvalidation(true);

        // Step 5: Change password - both sessions should be invalidated
        $thirdPassword = 'thirdpassword';
        $response = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId . '/password', $serverHeaders, [
            'password' => $thirdPassword,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $this->assertEventually(function () use ($getAccount, $session1, $session2) {
            $this->assertSame(401, $getAccount($session1)['headers']['status-code']);
            $this->assertSame(401, $getAccount($session2)['headers']['status-code']);
        }, 15_000, 500);

        // Step 6: Disable session invalidation again
        $setInvalidation(false);

        // Step 7: Previously-invalidated sessions stay dead
        $this->assertSame(401, $getAccount($session1)['headers']['status-code']);
        $this->assertSame(401, $getAccount($session2)['headers']['status-code']);
    }

    public function testSessionLimitIntegration(): void
    {
        $projectId = $this->getProject()['$id'];
        $apiKey = $this->getProject()['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $email = 'session_' . uniqid() . '@localhost.test';
        $password = 'password1234';

        // Create user (via API key so signup rules don't interfere)
        $response = $this->client->call(Client::METHOD_POST, '/users', $serverHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Session User',
        ]);
        $this->assertSame(201, $response['headers']['status-code']);

        $login = function () use ($publicHeaders, $email, $password): string {
            $response = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $response['headers']['status-code']);
            return $response['cookies']['a_session_' . $this->getProject()['$id']];
        };

        $accountHeaders = function (string $sessionCookie) use ($projectId): array {
            return [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $sessionCookie,
            ];
        };

        $getAccount = function (string $sessionCookie) use ($accountHeaders): array {
            return $this->client->call(Client::METHOD_GET, '/account', $accountHeaders($sessionCookie));
        };

        $setSessionLimit = function (?int $total) use ($serverHeaders): void {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', $serverHeaders, [
                'total' => $total,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
        };

        // Step 1: Session limit = 1
        $setSessionLimit(1);

        $session1 = $login();
        $this->assertEventually(function () use ($getAccount, $session1) {
            $response = $getAccount($session1);
            $this->assertSame(200, $response['headers']['status-code']);
        }, 15_000, 500);

        // New session pushes old one out
        $session2 = $login();

        \sleep(3); // Giving ::shutdown() hooks some time

        $this->assertSame(200, $getAccount($session2)['headers']['status-code']);
        $this->assertSame(401, $getAccount($session1)['headers']['status-code']);

        // Step 2: Session limit = 2
        $setSessionLimit(2);

        $session3 = $login();

        \sleep(3); // Giving ::shutdown() hooks some time

        $this->assertSame(200, $getAccount($session2)['headers']['status-code']);
        $this->assertSame(200, $getAccount($session3)['headers']['status-code']);

        // Step 3: 4th session evicts session2 (oldest), session3 and session4 remain
        $session4 = $login();

        \sleep(3); // Giving ::shutdown() hooks some time

        $this->assertSame(200, $getAccount($session4)['headers']['status-code']);
        $this->assertSame(200, $getAccount($session3)['headers']['status-code']);
        $this->assertSame(401, $getAccount($session2)['headers']['status-code']);

        // Step 4: Session limit does not support being disabled (unlimited sessions)
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', $serverHeaders, [
            'total' => null,
        ]);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUserLimitIntegration(): void
    {
        // The limit counts existing users, including those created by other policy tests.
        $project = $this->getProject(true);
        $projectId = $project['$id'];
        $apiKey = $project['apiKey'];

        $serverHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $apiKey,
        ];

        $signupHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $signup = function () use ($signupHeaders): array {
            return $this->client->call(Client::METHOD_POST, '/account', $signupHeaders, [
                'userId' => Id::unique(),
                'email' => 'limit_' . uniqid() . '@localhost.test',
                'password' => 'password1234',
                'name' => 'Limit User',
            ]);
        };

        $getLimit = function () use ($serverHeaders): int {
            $policy = $this->client->call(Client::METHOD_GET, '/project/policies/user-limit', $serverHeaders);

            $this->assertSame(200, $policy['headers']['status-code']);

            return $policy['body']['total'];
        };

        // Step 1: Set user limit to 3
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $serverHeaders, [
            'total' => 3,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(3, $getLimit());

        // Create 3 users - all should succeed
        for ($i = 1; $i <= 3; $i++) {
            $response = $signup();
            $this->assertSame(201, $response['headers']['status-code'], 'User ' . $i . ' should be created under limit of 3');
        }

        // User 4 should be blocked
        $response = $signup();
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('user_count_exceeded', $response['body']['type']);

        // Step 2: Raise user limit to 4
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $serverHeaders, [
            'total' => 4,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(4, $getLimit());

        // User 4 now succeeds
        $response = $signup();
        $this->assertSame(201, $response['headers']['status-code']);

        // User 5 should be blocked
        $response = $signup();
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('user_count_exceeded', $response['body']['type']);

        // Step 3: Remove user limit (null -> stored as 0 -> unlimited)
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $serverHeaders, [
            'total' => null,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $getLimit());

        // User 5 now succeeds
        $response = $signup();
        $this->assertSame(201, $response['headers']['status-code']);
    }

    /**
     * Providers hold what licenses a project's videos, so they have scopes of
     * their own: reading and writing videos gives neither.
     */
    public function testVideoDrmProvidersKeyWithoutScopes(): void
    {
        $this->clearVideoDrmProviders();
        // getNewKey() works on the cached project, so it has to exist first.
        $projectId = $this->getProject()['$id'];
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $this->getNewKey(['videos.read', 'videos.write', 'project.videos.profiles.read', 'project.videos.profiles.write']),
        ];
        $clearKey = ['providerId' => 'unique()', 'name' => 'Clear Key'];

        // Test for FAILURE

        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $headers);
        $this->assertSame(401, $list['headers']['status-code']);

        $create = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $headers, $clearKey);
        $this->assertSame(401, $create['headers']['status-code']);

        // Reading is not writing.
        $reader = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['project.videos.drm.providers.read'])]);

        $write = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $reader, $clearKey);
        $this->assertSame(401, $write['headers']['status-code']);

        $read = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $reader);
        $this->assertSame(200, $read['headers']['status-code']);
        $this->assertSame(0, $read['body']['total']);

        // Test for SUCCESS

        $writer = \array_merge($headers, ['x-appwrite-key' => $this->getNewKey(['project.videos.drm.providers.write'])]);

        $written = $this->client->call(Client::METHOD_POST, '/project/videos/providers/clearkey', $writer, $clearKey);
        $this->assertSame(201, $written['headers']['status-code']);

        // Writing is not reading either.
        $unread = $this->client->call(Client::METHOD_GET, '/project/videos/providers/' . $written['body']['$id'], $writer);
        $this->assertSame(401, $unread['headers']['status-code']);

        $read = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $reader);
        $this->assertSame([$written['body']['$id']], \array_column($read['body']['providers'], '$id'));

        $deleted = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $written['body']['$id'], $reader);
        $this->assertSame(401, $deleted['headers']['status-code']);
        $this->assertSame(1, $this->countVideoDrmProviders());
    }
}
