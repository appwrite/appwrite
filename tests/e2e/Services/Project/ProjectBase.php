<?php

namespace Tests\E2E\Services\Project;

use Appwrite\Tests\Async;
use CURLFile;
use PHPUnit\Framework\Attributes\Before;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Group;
use Tests\E2E\Client;
use Tests\E2E\Traits\WithoutHandover;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Document;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Validator\Datetime as DatetimeValidator;

trait ProjectBase
{
    use Async;
    use WithoutHandover;

    protected static array $authMethods = ['email-password', 'magic-url', 'email-otp', 'anonymous', 'invites', 'jwt', 'phone'];

    // Success flow

    public function testDisableAuthMethod(): void
    {
        foreach (self::$authMethods as $methodId) {
            $response = $this->updateAuthMethod($methodId, false);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(false, $this->switches($response, 'authMethods')[$methodId]);
        }

        // Cleanup
        foreach (self::$authMethods as $methodId) {
            $this->updateAuthMethod($methodId, true);
        }
    }

    public function testEnableAuthMethod(): void
    {
        // Disable first
        foreach (self::$authMethods as $methodId) {
            $this->updateAuthMethod($methodId, false);
        }

        // Re-enable
        foreach (self::$authMethods as $methodId) {
            $response = $this->updateAuthMethod($methodId, true);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(true, $this->switches($response, 'authMethods')[$methodId]);
        }
    }

    public function testDisableAuthMethodIdempotent(): void
    {
        $first = $this->updateAuthMethod('email-password', false);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(false, $this->switches($first, 'authMethods')['email-password']);

        $second = $this->updateAuthMethod('email-password', false);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(false, $this->switches($second, 'authMethods')['email-password']);

        // Cleanup
        $this->updateAuthMethod('email-password', true);
    }

    public function testEnableAuthMethodIdempotent(): void
    {
        $first = $this->updateAuthMethod('email-password', true);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $this->switches($first, 'authMethods')['email-password']);

        $second = $this->updateAuthMethod('email-password', true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $this->switches($second, 'authMethods')['email-password']);
    }

    public function testDisableOneMethodDoesNotAffectOther(): void
    {
        // Ensure both start enabled
        $this->updateAuthMethod('email-password', true);
        $this->updateAuthMethod('magic-url', true);

        $response = $this->updateAuthMethod('email-password', false);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $this->switches($response, 'authMethods')['email-password']);
        $this->assertSame(true, $this->switches($response, 'authMethods')['magic-url']);

        // Cleanup
        $this->updateAuthMethod('email-password', true);
    }

    public function testDisabledEmailPasswordBlocksSessionCreation(): void
    {
        $this->updateAuthMethod('email-password', false);

        // Unauthenticated account creation would normally be permitted; with the
        // method disabled we expect the shared auth filter to reject it.
        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => 'unique()',
            'email' => 'disabled-method-' . \uniqid() . '@appwrite.io',
            'password' => 'password123',
        ]);

        $this->assertSame(501, $response['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $response['body']['type']);

        // Cleanup
        $this->updateAuthMethod('email-password', true);
    }

    public function testEnabledEmailPasswordAllowsSessionCreation(): void
    {
        $this->updateAuthMethod('email-password', false);
        $this->updateAuthMethod('email-password', true);

        $response = $this->client->call(Client::METHOD_POST, '/account', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => 'unique()',
            'email' => 'enabled-method-' . \uniqid() . '@appwrite.io',
            'password' => 'password123',
        ]);

        $this->assertNotSame(501, $response['headers']['status-code']);
        $this->assertNotSame('user_auth_method_unsupported', $response['body']['type'] ?? '');
    }

    public function testDisabledAnonymousBlocksSessionCreation(): void
    {
        $this->updateAuthMethod('anonymous', false);

        $response = $this->client->call(Client::METHOD_POST, '/account/sessions/anonymous', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(501, $response['headers']['status-code']);
        $this->assertSame('user_auth_method_unsupported', $response['body']['type']);

        // Cleanup
        $this->updateAuthMethod('anonymous', true);
    }

    public function testResponseModel(): void
    {
        $response = $this->updateAuthMethod('email-password', false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        foreach (self::$authMethods as $methodId) {
            $this->assertArrayHasKey($methodId, $this->switches($response, 'authMethods'));
        }

        // Cleanup
        $this->updateAuthMethod('email-password', true);
    }

    // Failure flow

    public function testUpdateAuthMethodWithoutAuthentication(): void
    {
        $response = $this->updateAuthMethod('email-password', false, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateAuthMethodInvalidMethodId(): void
    {
        $response = $this->updateAuthMethod('invalid-method', false);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateAuthMethodEmptyMethodId(): void
    {
        $response = $this->updateAuthMethod('', false);

        $this->assertSame(404, $response['headers']['status-code']);
    }

    public function testUpdateAuthMethodMissingEnabled(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/auth-methods/email-password',
            $headers,
            []
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    // Backwards compatibility

    public function testUpdateAuthMethodLegacyAliasPath(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders());

        $projectId = $this->getProject()['$id'];

        // Disable via the legacy `/v1/projects/:projectId/auth/:methodId` alias
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $projectId . '/auth/email-password',
            $headers,
            [
                'enabled' => false,
            ]
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(false, $response['body']['authEmailPassword']);

        // Re-enable via the legacy alias
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $projectId . '/auth/email-password',
            $headers,
            [
                'enabled' => true,
            ]
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['authEmailPassword']);
    }

    public function testUpdateAuthMethodLegacyStatusParam(): void
    {
        // Old SDK passed `status` in the body. The V23 request filter (triggered
        // via `x-appwrite-response-format: 1.9.1`) must rename it to `enabled`.
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders());

        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $projectId . '/auth/email-password',
            $headers,
            [
                'status' => false,
            ]
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['authEmailPassword']);

        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $projectId . '/auth/email-password',
            $headers,
            [
                'status' => true,
            ]
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['authEmailPassword']);
    }

    public function testUpdateAuthMethodLegacyMethodParam(): void
    {
        // Old SDK also had `method` as a path identifier; the V23 filter renames
        // a stray `method` body field to `methodId`. The URL path parameter of
        // the alias already binds to `:methodId`, so supplying `method` in the
        // body is tolerated.
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders());

        $projectId = $this->getProject()['$id'];

        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $projectId . '/auth/email-password',
            $headers,
            [
                'method' => 'email-password',
                'status' => false,
            ]
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['authEmailPassword']);

        // Cleanup
        $this->updateAuthMethod('email-password', true);
    }

    // Helpers

    protected function updateAuthMethod(string $methodId, bool $enabled, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(
            Client::METHOD_PATCH,
            '/project/auth-methods/' . $methodId,
            $headers,
            [
                'enabled' => $enabled,
            ]
        );
    }

    public function testKeysLifecycle(): void
    {
        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        // Key creation is denied for key-authorized requests, so always use a console session
        $consoleHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ];

        /**
         * Test for SUCCESS
         */
        $key = $this->client->call(Client::METHOD_POST, '/project/keys', $consoleHeaders, [
            'keyId' => Id::unique(),
            'name' => 'Legacy Key',
            'scopes' => ['users.read'],
            'description' => 'Used by the nightly backup job.',
        ]);

        $this->assertSame(201, $key['headers']['status-code']);
        $this->assertNotEmpty($key['body']['secret']);
        $this->assertSame('Used by the nightly backup job.', $key['body']['description']);
        $keyId = $key['body']['$id'];

        $get = $this->client->call(Client::METHOD_GET, '/project/keys/' . $keyId, $projectHeaders);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Legacy Key', $get['body']['name']);
        $this->assertSame('Used by the nightly backup job.', $get['body']['description']);
        $this->assertSame($key['body']['secret'], $get['body']['secret']);

        $list = $this->client->call(Client::METHOD_GET, '/project/keys', $projectHeaders);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertContains($keyId, \array_column($list['body']['keys'], '$id'));
        $this->assertNotContains('', \array_column($list['body']['keys'], 'secret'));

        // A key that can only read keys does not see their secrets
        $reader = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $projectHeaders, [
            'scopes' => ['keys.read'],
            'duration' => 900,
        ]);

        $this->assertSame(201, $reader['headers']['status-code']);

        $readerHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $reader['body']['secret'],
        ];

        $get = $this->client->call(Client::METHOD_GET, '/project/keys/' . $keyId, $readerHeaders);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('', $get['body']['secret']);

        $list = $this->client->call(Client::METHOD_GET, '/project/keys', $readerHeaders);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame([''], \array_unique(\array_column($list['body']['keys'], 'secret')));

        $updated = $this->client->call(Client::METHOD_PUT, '/project/keys/' . $keyId, $projectHeaders, [
            'name' => 'Legacy Key Updated',
            'scopes' => ['users.read', 'users.write'],
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(['users.read', 'users.write'], $updated['body']['scopes']);
        $this->assertSame('Used by the nightly backup job.', $updated['body']['description']);

        $updated = $this->client->call(Client::METHOD_PUT, '/project/keys/' . $keyId, $projectHeaders, [
            'name' => 'Legacy Key Updated',
            'scopes' => ['users.read', 'users.write'],
            'description' => 'Rotated every quarter.',
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Rotated every quarter.', $updated['body']['description']);

        $updated = $this->client->call(Client::METHOD_PUT, '/project/keys/' . $keyId, $projectHeaders, [
            'name' => 'Legacy Key Updated',
            'scopes' => ['users.read', 'users.write'],
            'description' => '',
        ]);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('', $updated['body']['description']);

        $undescribed = $this->client->call(Client::METHOD_POST, '/project/keys', $consoleHeaders, [
            'keyId' => ID::unique(),
            'name' => 'Legacy Key Without Description',
            'scopes' => ['users.read'],
        ]);

        $this->assertSame(201, $undescribed['headers']['status-code']);
        $this->assertSame('', $undescribed['body']['description']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/project/keys/' . $undescribed['body']['$id'], $projectHeaders);

        $this->assertSame(204, $delete['headers']['status-code']);

        $ephemeral = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $projectHeaders, [
            'scopes' => ['users.read'],
            'duration' => 900,
        ]);

        $this->assertSame(201, $ephemeral['headers']['status-code']);
        $this->assertStringStartsWith(API_KEY_EPHEMERAL . '_', $ephemeral['body']['secret']);

        $delete = $this->client->call(Client::METHOD_DELETE, '/project/keys/' . $keyId, $projectHeaders);

        $this->assertSame(204, $delete['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $get = $this->client->call(Client::METHOD_GET, '/project/keys/' . $keyId, $projectHeaders);

        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('key_not_found', $get['body']['type']);

        $key = $this->client->call(Client::METHOD_POST, '/project/keys', $consoleHeaders, [
            'keyId' => ID::unique(),
            'name' => 'Legacy Key',
            'scopes' => ['users.read'],
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertSame(400, $key['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $key['body']['type']);

        $key = $this->client->call(Client::METHOD_POST, '/project/keys', $consoleHeaders, [
            'keyId' => ID::unique(),
            'name' => 'Legacy Key',
            'scopes' => ['users.read'],
        ]);

        $this->assertSame(201, $key['headers']['status-code']);
        $keyId = $key['body']['$id'];

        $updated = $this->client->call(Client::METHOD_PUT, '/project/keys/' . $keyId, $projectHeaders, [
            'name' => 'Legacy Key',
            'scopes' => ['users.read'],
            'description' => \str_repeat('a', 1025),
        ]);

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $updated['body']['type']);

        $this->client->call(Client::METHOD_DELETE, '/project/keys/' . $keyId, $projectHeaders);
    }

    /**
     * The project-scoped routes hold keys to their caller's grant like the
     * organization routes do; see the organization suite for the full matrix.
     */
    public function testKeysStayWithinTheirCallersGrant(): void
    {
        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $consoleHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ];

        $writer = $this->client->call(Client::METHOD_POST, '/project/keys', $consoleHeaders, [
            'keyId' => Id::unique(),
            'name' => 'Narrow Writer',
            'scopes' => ['keys.read', 'keys.write', 'users.read'],
        ]);
        $this->assertSame(201, $writer['headers']['status-code']);

        $asWriter = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $writer['body']['secret'],
        ];

        /**
         * Test for SUCCESS
         */
        $ephemeral = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $asWriter, [
            'scopes' => ['users.read'],
            'duration' => 60,
        ]);
        $this->assertSame(201, $ephemeral['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $ephemeral = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $asWriter, [
            'scopes' => ['users.read', 'users.write'],
            'duration' => 60,
        ]);
        $this->assertSame(403, $ephemeral['headers']['status-code']);
        $this->assertSame('key_creation_denied', $ephemeral['body']['type']);

        // The writer cannot widen itself
        $widened = $this->client->call(Client::METHOD_PUT, '/project/keys/' . $writer['body']['$id'], $asWriter, [
            'name' => 'Narrow Writer',
            'scopes' => ['keys.read', 'keys.write', 'users.read', 'users.write'],
        ]);
        $this->assertSame(403, $widened['headers']['status-code']);
        $this->assertSame('key_creation_denied', $widened['body']['type']);

        // A JWT cannot create keys at all
        $jwt = $this->client->call(Client::METHOD_POST, '/account/jwts', $consoleHeaders);
        $this->assertSame(201, $jwt['headers']['status-code']);

        $asJWT = $consoleHeaders;
        unset($asJWT['cookie']);
        $asJWT['x-appwrite-jwt'] = $jwt['body']['jwt'];

        $fromJWT = $this->client->call(Client::METHOD_POST, '/project/keys/ephemeral', $asJWT, [
            'scopes' => ['users.read'],
            'duration' => 60,
        ]);
        $this->assertSame(403, $fromJWT['headers']['status-code']);
        $this->assertSame('key_creation_denied', $fromJWT['body']['type']);

        // Cleanup
        $this->client->call(Client::METHOD_DELETE, '/project/keys/' . $writer['body']['$id'], $projectHeaders);
    }

    // Update labels tests

    public function testUpdateLabels(): void
    {
        $response = $this->updateLabels(['frontend', 'backend']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['labels']);
        $this->assertCount(2, $response['body']['labels']);
        $this->assertContains('frontend', $response['body']['labels']);
        $this->assertContains('backend', $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsReplace(): void
    {
        $response = $this->updateLabels(['alpha', 'beta']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['labels']);
        $this->assertContains('alpha', $response['body']['labels']);
        $this->assertContains('beta', $response['body']['labels']);

        // Replace with new labels
        $response = $this->updateLabels(['gamma', 'delta', 'epsilon']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(3, $response['body']['labels']);
        $this->assertContains('gamma', $response['body']['labels']);
        $this->assertContains('delta', $response['body']['labels']);
        $this->assertContains('epsilon', $response['body']['labels']);
        $this->assertNotContains('alpha', $response['body']['labels']);
        $this->assertNotContains('beta', $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsEmpty(): void
    {
        // Set some labels first
        $response = $this->updateLabels(['toRemove']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['labels']);

        // Clear all labels
        $response = $this->updateLabels([]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsArray($response['body']['labels']);
        $this->assertCount(0, $response['body']['labels']);
    }

    public function testUpdateLabelsDeduplicated(): void
    {
        $response = $this->updateLabels(['duplicate', 'duplicate', 'unique']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['labels']);
        $this->assertContains('duplicate', $response['body']['labels']);
        $this->assertContains('unique', $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsSingleLabel(): void
    {
        $response = $this->updateLabels(['solo']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['labels']);
        $this->assertContains('solo', $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsWithoutAuthentication(): void
    {
        $response = $this->updateLabels(['unauthorized'], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateLabelsInvalidLabelTooLong(): void
    {
        $response = $this->updateLabels([str_repeat('a', 37)]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsInvalidLabelCharacters(): void
    {
        $response = $this->updateLabels(['invalid-label!']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsAlphanumericOnly(): void
    {
        $response = $this->updateLabels(['ABC123', 'lowercase', 'UPPERCASE', '0123456789']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(4, $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsMaxLength(): void
    {
        $label = str_repeat('a', 36);
        $response = $this->updateLabels([$label]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['labels']);
        $this->assertContains($label, $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsIdempotent(): void
    {
        $labels = ['stable', 'production'];

        $first = $this->updateLabels($labels);
        $this->assertSame(200, $first['headers']['status-code']);

        $second = $this->updateLabels($labels);
        $this->assertSame(200, $second['headers']['status-code']);

        $this->assertSame($first['body']['labels'], $second['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsDeduplicatedOrder(): void
    {
        $response = $this->updateLabels(['b', 'a', 'b']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(2, $response['body']['labels']);
        $this->assertSame('b', $response['body']['labels'][0]);
        $this->assertSame('a', $response['body']['labels'][1]);

        // Cleanup
        $this->updateLabels([]);
    }

    public function testUpdateLabelsInvalidHyphen(): void
    {
        $response = $this->updateLabels(['my-label']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsInvalidUnderscore(): void
    {
        $response = $this->updateLabels(['my_label']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsInvalidSpace(): void
    {
        $response = $this->updateLabels(['my label']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsInvalidEmptyString(): void
    {
        $response = $this->updateLabels(['']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateLabelsResponseModel(): void
    {
        $response = $this->updateLabels(['test']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        $this->assertArrayHasKey('labels', $response['body']);
        $this->assertIsArray($response['body']['labels']);
        $this->assertContains('test', $response['body']['labels']);

        // Cleanup
        $this->updateLabels([]);
    }

    // Helpers

    /**
     * @param array<string> $labels
     */
    protected function updateLabels(array $labels, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(\Tests\E2E\Client::METHOD_PUT, '/project/labels', $headers, [
            'labels' => $labels,
        ]);
    }

    // Create mock phone tests

    public function testCreateMockPhone(): void
    {
        $number = $this->uniquePhoneNumber();

        $response = $this->createMockPhone($number, '123456');

        $this->assertSame(201, $response['headers']['status-code']);
        $this->assertSame($number, $response['body']['number']);
        $this->assertSame('123456', $response['body']['otp']);

        $dateValidator = new DatetimeValidator();
        $this->assertTrue($dateValidator->isValid($response['body']['$createdAt']));
        $this->assertTrue($dateValidator->isValid($response['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getMockPhone($number);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($number, $get['body']['number']);
        $this->assertSame('123456', $get['body']['otp']);

        // Verify via LIST
        $list = $this->listMockPhones();
        $this->assertSame(200, $list['headers']['status-code']);
        $numbers = \array_column($list['body']['mockNumbers'], 'number');
        $this->assertContains($number, $numbers);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testCreateMockPhoneAlreadyExists(): void
    {
        $number = $this->uniquePhoneNumber();

        $first = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $first['headers']['status-code']);

        $duplicate = $this->createMockPhone($number, '654321');
        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('mock_number_already_exists', $duplicate['body']['type']);

        // Original OTP must remain unchanged
        $get = $this->getMockPhone($number);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('123456', $get['body']['otp']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testCreateMockPhoneLimitExceeded(): void
    {
        self::$project = $this->getProject(true);

        $numbers = [];
        for ($i = 0; $i < APP_LIMIT_MOCK_PHONES; $i++) {
            $numbers[] = $number = $this->uniquePhoneNumber();
            $this->assertSame(201, $this->createMockPhone($number, '123456')['headers']['status-code']);
        }

        $response = $this->createMockPhone($this->uniquePhoneNumber(), '123456');

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('mock_number_limit_exceeded', $response['body']['type']);

        foreach ($numbers as $number) {
            $this->deleteMockPhone($number);
        }
    }

    public function testCreateMockPhoneInvalidNumber(): void
    {
        // Missing `+` prefix — Phone validator rejects.
        $response = $this->createMockPhone('16555551234', '123456');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneNumberTooLong(): void
    {
        // 16 digits exceeds the E.164 15-digit maximum.
        $response = $this->createMockPhone('+1234567890987654', '123456');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneInvalidOtpTooShort(): void
    {
        $response = $this->createMockPhone($this->uniquePhoneNumber(), '123');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneInvalidOtpTooLong(): void
    {
        $response = $this->createMockPhone($this->uniquePhoneNumber(), '1234567');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneInvalidOtpNonNumeric(): void
    {
        $response = $this->createMockPhone($this->uniquePhoneNumber(), 'abc123');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneMissingNumber(): void
    {
        $response = $this->createMockPhone(null, '123456');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneMissingOtp(): void
    {
        $response = $this->createMockPhone($this->uniquePhoneNumber(), null);
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateMockPhoneWithoutAuthentication(): void
    {
        $response = $this->createMockPhone($this->uniquePhoneNumber(), '123456', authenticated: false);
        $this->assertSame(401, $response['headers']['status-code']);
    }

    // Get mock phone tests

    public function testGetMockPhone(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '987654');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->getMockPhone($number);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($number, $response['body']['number']);
        $this->assertSame('987654', $response['body']['otp']);

        $dateValidator = new DatetimeValidator();
        $this->assertTrue($dateValidator->isValid($response['body']['$createdAt']));
        $this->assertTrue($dateValidator->isValid($response['body']['$updatedAt']));

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testGetMockPhoneNotFound(): void
    {
        $response = $this->getMockPhone($this->uniquePhoneNumber());

        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('mock_number_not_found', $response['body']['type']);
    }

    public function testGetMockPhoneInvalidNumber(): void
    {
        // Path param is still validated with the Phone validator.
        $response = $this->getMockPhone('not-a-phone');
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetMockPhoneWithoutAuthentication(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->getMockPhone($number, authenticated: false);
        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    // Update mock phone tests

    public function testUpdateMockPhone(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '111111');
        $this->assertSame(201, $create['headers']['status-code']);

        $createdAt = $create['body']['$createdAt'];

        // Sleep a bit so $updatedAt shifts noticeably — makes the assertion below meaningful.
        \sleep(1);

        $update = $this->updateMockPhone($number, '222222');

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame($number, $update['body']['number']);
        $this->assertSame('222222', $update['body']['otp']);
        $this->assertSame($createdAt, $update['body']['$createdAt']);
        $this->assertNotSame($createdAt, $update['body']['$updatedAt']);

        // Verify persistence via GET
        $get = $this->getMockPhone($number);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('222222', $get['body']['otp']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testUpdateMockPhoneNotFound(): void
    {
        $response = $this->updateMockPhone($this->uniquePhoneNumber(), '123456');

        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('mock_number_not_found', $response['body']['type']);
    }

    public function testUpdateMockPhoneInvalidOtp(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->updateMockPhone($number, 'abc123');
        $this->assertSame(400, $response['headers']['status-code']);

        // Original OTP must remain unchanged
        $get = $this->getMockPhone($number);
        $this->assertSame('123456', $get['body']['otp']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testUpdateMockPhoneMissingOtp(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->updateMockPhone($number, null);
        $this->assertSame(400, $response['headers']['status-code']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testUpdateMockPhoneWithoutAuthentication(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->updateMockPhone($number, '654321', authenticated: false);
        $this->assertSame(401, $response['headers']['status-code']);

        // Verify it's unchanged
        $get = $this->getMockPhone($number);
        $this->assertSame('123456', $get['body']['otp']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    // List mock phones tests

    public function testListMockPhones(): void
    {
        $number1 = $this->uniquePhoneNumber();
        $number2 = $this->uniquePhoneNumber();
        $number3 = $this->uniquePhoneNumber();

        $this->assertSame(201, $this->createMockPhone($number1, '111111')['headers']['status-code']);
        $this->assertSame(201, $this->createMockPhone($number2, '222222')['headers']['status-code']);
        $this->assertSame(201, $this->createMockPhone($number3, '333333')['headers']['status-code']);

        $response = $this->listMockPhones();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('mockNumbers', $response['body']);
        $this->assertArrayHasKey('total', $response['body']);
        $this->assertIsArray($response['body']['mockNumbers']);
        $this->assertIsInt($response['body']['total']);
        $this->assertGreaterThanOrEqual(3, $response['body']['total']);
        $this->assertGreaterThanOrEqual(3, \count($response['body']['mockNumbers']));

        // Verify shape of each entry
        foreach ($response['body']['mockNumbers'] as $entry) {
            $this->assertArrayHasKey('number', $entry);
            $this->assertArrayHasKey('otp', $entry);
            $this->assertArrayHasKey('$createdAt', $entry);
            $this->assertArrayHasKey('$updatedAt', $entry);
        }

        // All three seeded phones must be in the list
        $numbers = \array_column($response['body']['mockNumbers'], 'number');
        $this->assertContains($number1, $numbers);
        $this->assertContains($number2, $numbers);
        $this->assertContains($number3, $numbers);

        // Cleanup
        $this->deleteMockPhone($number1);
        $this->deleteMockPhone($number2);
        $this->deleteMockPhone($number3);
    }

    public function testListMockPhonesTotalFalse(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->listMockPhones(total: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($response['body']['mockNumbers']));

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testListMockPhonesTotalMatchesCount(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->listMockPhones();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(\count($response['body']['mockNumbers']), $response['body']['total']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    public function testListMockPhonesWithLimit(): void
    {
        $number1 = $this->uniquePhoneNumber();
        $number2 = $this->uniquePhoneNumber();

        $this->assertSame(201, $this->createMockPhone($number1, '111111')['headers']['status-code']);
        $this->assertSame(201, $this->createMockPhone($number2, '222222')['headers']['status-code']);

        $response = $this->listMockPhones([
            Query::limit(1)->toString(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['mockNumbers']);
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);

        // Cleanup
        $this->deleteMockPhone($number1);
        $this->deleteMockPhone($number2);
    }

    public function testListMockPhonesWithOffset(): void
    {
        $number1 = $this->uniquePhoneNumber();
        $number2 = $this->uniquePhoneNumber();

        $this->assertSame(201, $this->createMockPhone($number1, '111111')['headers']['status-code']);
        $this->assertSame(201, $this->createMockPhone($number2, '222222')['headers']['status-code']);

        $listAll = $this->listMockPhones();
        $this->assertSame(200, $listAll['headers']['status-code']);
        $totalAll = \count($listAll['body']['mockNumbers']);

        $listOffset = $this->listMockPhones([
            Query::offset(1)->toString(),
        ]);

        $this->assertSame(200, $listOffset['headers']['status-code']);
        $this->assertCount($totalAll - 1, $listOffset['body']['mockNumbers']);
        $this->assertSame($listAll['body']['total'], $listOffset['body']['total']);

        // Cleanup
        $this->deleteMockPhone($number1);
        $this->deleteMockPhone($number2);
    }

    public function testListMockPhonesWithoutAuthentication(): void
    {
        $response = $this->listMockPhones(authenticated: false);
        $this->assertSame(401, $response['headers']['status-code']);
    }

    // Delete mock phone tests

    public function testDeleteMockPhone(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        // Confirm it exists
        $this->assertSame(200, $this->getMockPhone($number)['headers']['status-code']);

        $response = $this->deleteMockPhone($number);
        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Confirm it is gone
        $get = $this->getMockPhone($number);
        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('mock_number_not_found', $get['body']['type']);
    }

    public function testDeleteMockPhoneNotFound(): void
    {
        $response = $this->deleteMockPhone($this->uniquePhoneNumber());

        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('mock_number_not_found', $response['body']['type']);
    }

    public function testDeleteMockPhoneDoubleDelete(): void
    {
        $number = $this->uniquePhoneNumber();
        $this->assertSame(201, $this->createMockPhone($number, '123456')['headers']['status-code']);

        $first = $this->deleteMockPhone($number);
        $this->assertSame(204, $first['headers']['status-code']);

        $second = $this->deleteMockPhone($number);
        $this->assertSame(404, $second['headers']['status-code']);
        $this->assertSame('mock_number_not_found', $second['body']['type']);
    }

    public function testDeleteMockPhoneRemovedFromList(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $before = $this->listMockPhones();
        $this->assertSame(200, $before['headers']['status-code']);
        $this->assertContains($number, \array_column($before['body']['mockNumbers'], 'number'));
        $countBefore = $before['body']['total'];

        $delete = $this->deleteMockPhone($number);
        $this->assertSame(204, $delete['headers']['status-code']);

        $after = $this->listMockPhones();
        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertSame($countBefore - 1, $after['body']['total']);
        $this->assertNotContains($number, \array_column($after['body']['mockNumbers'], 'number'));
    }

    public function testDeleteMockPhoneWithoutAuthentication(): void
    {
        $number = $this->uniquePhoneNumber();
        $create = $this->createMockPhone($number, '123456');
        $this->assertSame(201, $create['headers']['status-code']);

        $response = $this->deleteMockPhone($number, authenticated: false);
        $this->assertSame(401, $response['headers']['status-code']);

        // Still present
        $this->assertSame(200, $this->getMockPhone($number)['headers']['status-code']);

        // Cleanup
        $this->deleteMockPhone($number);
    }

    // Helpers

    protected function createMockPhone(?string $number, ?string $otp, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = [];
        if ($number !== null) {
            $params['number'] = $number;
        }
        if ($otp !== null) {
            $params['otp'] = $otp;
        }

        return $this->client->call(Client::METHOD_POST, '/project/mock-phones', $headers, $params);
    }

    protected function getMockPhone(string $number, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/mock-phones/' . $number, $headers);
    }

    protected function updateMockPhone(string $number, ?string $otp, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = [];
        if ($otp !== null) {
            $params['otp'] = $otp;
        }

        return $this->client->call(Client::METHOD_PUT, '/project/mock-phones/' . $number, $headers, $params);
    }

    protected function listMockPhones(?array $queries = null, ?bool $total = null, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = [];
        if ($queries !== null) {
            $params['queries'] = $queries;
        }
        if ($total !== null) {
            $params['total'] = $total;
        }

        return $this->client->call(Client::METHOD_GET, '/project/mock-phones', $headers, $params);
    }

    protected function deleteMockPhone(string $number, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_DELETE, '/project/mock-phones/' . $number, $headers);
    }

    protected function uniquePhoneNumber(): string
    {
        // E.164: leading '+', first digit 1-9, 10 more digits. Randomised to avoid
        // collisions between interleaved tests that all live in the same project.
        return '+1' . \random_int(2000000000, 9999999999);
    }

    /**
     * Reset only providers this suite mutates.
     */
    #[Before(priority: -1)]
    protected function resetProjectOAuth2(): void
    {
        $providers = [
            'amazon' => ['clientId' => '', 'clientSecret' => '', 'enabled' => false],
            'cloudflare' => ['clientId' => '', 'clientSecret' => '', 'enabled' => false],
            'apple' => ['serviceId' => '', 'keyId' => '', 'teamId' => '', 'p8File' => '', 'nativeClientIds' => [], 'enabled' => false, 'nativeEnabled' => false],
            'oidc' => ['clientId' => '', 'clientSecret' => '', 'wellKnownURL' => '', 'authorizationURL' => '', 'tokenURL' => '', 'userInfoURL' => '', 'prompt' => [], 'enabled' => false],
            'okta' => ['clientId' => '', 'clientSecret' => '', 'domain' => '', 'authorizationServerId' => '', 'prompt' => [], 'enabled' => false],
            'google' => ['clientId' => '', 'clientSecret' => '', 'prompt' => ['consent'], 'nativeClientIds' => [], 'enabled' => false, 'nativeEnabled' => false],
            'auth0' => ['clientId' => '', 'clientSecret' => '', 'endpoint' => '', 'prompt' => [], 'enabled' => false],
            'discord' => ['clientId' => '', 'clientSecret' => '', 'prompt' => [], 'enabled' => false],
            'github' => ['clientId' => '', 'clientSecret' => '', 'prompt' => [], 'enabled' => false],
            'kakao' => ['clientId' => '', 'clientSecret' => '', 'prompt' => [], 'enabled' => false],
            'microsoft' => ['applicationId' => '', 'applicationSecret' => '', 'tenant' => '', 'prompt' => [], 'enabled' => false],
            'naver' => ['clientId' => '', 'clientSecret' => '', 'enabled' => false],
            'salesforce' => ['customerKey' => '', 'customerSecret' => '', 'prompt' => [], 'enabled' => false],
            'zoho' => ['clientId' => '', 'clientSecret' => '', 'prompt' => [], 'enabled' => false],
            'dropbox' => ['appKey' => '', 'appSecret' => '', 'enabled' => false],
            'gitlab' => ['applicationId' => '', 'secret' => '', 'endpoint' => '', 'enabled' => false],
            'authentik' => ['clientId' => '', 'clientSecret' => '', 'endpoint' => '', 'enabled' => false],
            'fusionauth' => ['clientId' => '', 'clientSecret' => '', 'endpoint' => '', 'enabled' => false],
            'keycloak' => ['clientId' => '', 'clientSecret' => '', 'endpoint' => '', 'realmName' => '', 'enabled' => false],
            'clerk' => ['clientId' => '', 'clientSecret' => '', 'endpoint' => '', 'enabled' => false],
        ];

        foreach ($providers as $provider => $payload) {
            $response = $this->updateOAuth2($provider, $payload);
            $this->assertSame(
                200,
                $response['headers']['status-code'],
                "OAuth2 reset failed for {$provider}. Body: " . \json_encode($response['body'] ?? null),
            );
        }
    }

    public function testListOAuth2Providers(): void
    {
        $response = $this->listOAuth2Providers();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('total', $response['body']);
        $this->assertArrayHasKey('providers', $response['body']);
        $this->assertGreaterThan(0, $response['body']['total']);
        $this->assertSame($response['body']['total'], \count($response['body']['providers']));

        $ids = \array_column($response['body']['providers'], '$id');
        $this->assertContains('github', $ids);
        $this->assertContains('apple', $ids);
        $this->assertContains('oidc', $ids);
    }

    public function testListOAuth2ProvidersWithoutAuthentication(): void
    {
        $response = $this->listOAuth2Providers(authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testListOAuth2ProvidersTotalFalse(): void
    {
        $response = $this->listOAuth2Providers(total: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);
        $this->assertGreaterThan(0, \count($response['body']['providers']));
    }

    public function testListOAuth2ProvidersWithLimitAndOffset(): void
    {
        $listAll = $this->listOAuth2Providers();
        $this->assertSame(200, $listAll['headers']['status-code']);

        $limited = $this->listOAuth2Providers([
            Query::limit(1)->toString(),
        ]);
        $this->assertSame(200, $limited['headers']['status-code']);
        $this->assertCount(1, $limited['body']['providers']);
        $this->assertSame($listAll['body']['total'], $limited['body']['total']);

        $offset = $this->listOAuth2Providers([
            Query::offset(1)->toString(),
        ]);
        $this->assertSame(200, $offset['headers']['status-code']);
        $this->assertCount(\count($listAll['body']['providers']) - 1, $offset['body']['providers']);
        $this->assertSame($listAll['body']['total'], $offset['body']['total']);
    }

    public function testListOAuth2ProvidersWithQueries(): void
    {
        // Amazon stores credentials without checking them, unlike GitHub.
        $response = $this->updateOAuth2('amazon', [
            'clientId' => 'amzn1.application-oa2-client.queries',
            'clientSecret' => 'queries-secret',
            'enabled' => true,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Test for SUCCESS
        $enabled = $this->listOAuth2Providers([
            Query::equal('enabled', [true])->toString(),
        ]);

        $this->assertSame(200, $enabled['headers']['status-code']);
        $this->assertContains('amazon', \array_column($enabled['body']['providers'], '$id'));
        $this->assertSame([true], \array_values(\array_unique(\array_column($enabled['body']['providers'], 'enabled'))));
        $this->assertSame(\count($enabled['body']['providers']), $enabled['body']['total']);
        $this->assertLessThan($this->listOAuth2Providers()['body']['total'], $enabled['body']['total']);

        $byId = $this->listOAuth2Providers([
            Query::equal('$id', ['apple', 'oidc'])->toString(),
        ]);

        $this->assertSame(200, $byId['headers']['status-code']);
        $this->assertEqualsCanonicalizing(['apple', 'oidc'], \array_column($byId['body']['providers'], '$id'));
        $this->assertArrayHasKey('serviceId', $byId['body']['providers'][\array_search('apple', \array_column($byId['body']['providers'], '$id'))]);

        // Test for FAILURE
        $response = $this->listOAuth2Providers([
            Query::equal('clientId', ['x'])->toString(),
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetOAuth2Provider(): void
    {
        $response = $this->getOAuth2Provider('github');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('github', $response['body']['$id']);
        $this->assertArrayHasKey('enabled', $response['body']);
        $this->assertArrayHasKey('clientId', $response['body']);
        $this->assertSame('', $response['body']['clientSecret']);
    }

    public function testGetOAuth2ProviderWithAlias(): void
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $headers = \array_merge($headers, $this->getHeaders());

        $response = $this->client->call(
            Client::METHOD_GET,
            '/project/oauth2/github?provider=github',
            $headers,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('github', $response['body']['$id']);
    }

    public function testGetOAuth2ProviderUnsupported(): void
    {
        $response = $this->getOAuth2Provider('not-a-real-provider');

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testGetOAuth2ProviderRegisteredInConfigButNoUpdateClass(): void
    {
        $response = $this->getOAuth2Provider('mock');

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('project_provider_unsupported', $response['body']['type']);
    }

    public function testGetOAuth2ProviderWithoutAuthentication(): void
    {
        $response = $this->getOAuth2Provider('github', authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateOAuth2PlainProviderRoundTrip(): void
    {
        $update = $this->updateOAuth2('amazon', [
            'clientId' => 'amzn1.application-oa2-client.smoke',
            'clientSecret' => 'smoke-secret',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('amazon', $update['body']['$id']);
        $this->assertSame('amzn1.application-oa2-client.smoke', $update['body']['clientId']);
        $this->assertTrue($update['body']['enabled']);

        $get = $this->getOAuth2Provider('amazon');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('amzn1.application-oa2-client.smoke', $get['body']['clientId']);
        $this->assertSame('', $get['body']['clientSecret']);
        $this->assertTrue($get['body']['enabled']);
    }

    public function testUpdateOAuth2WithoutAuthentication(): void
    {
        $response = $this->updateOAuth2('amazon', [
            'clientId' => 'no-auth',
            'clientSecret' => 'no-auth',
            'enabled' => false,
        ], authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateOAuth2UnknownProvider(): void
    {
        $response = $this->updateOAuth2('not-a-real-provider', [
            'clientId' => 'whatever',
            'clientSecret' => 'whatever',
            'enabled' => false,
        ]);

        $this->assertSame(404, $response['headers']['status-code']);
    }

    public function testUpdateOAuth2InvalidEnabled(): void
    {
        $response = $this->updateOAuth2('amazon', [
            'enabled' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateOAuth2PlainEnableRequiresCredentials(): void
    {
        $response = $this->updateOAuth2('amazon', [
            'enabled' => true,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateOAuth2GitHubInvalidCredentialsRejected(): void
    {
        $response = $this->updateOAuth2('github', [
            'clientId' => 'fake-client-id-' . \uniqid(),
            'clientSecret' => 'fake-client-secret',
            'enabled' => true,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateOAuth2GitHubInvalidCredentialsSilentWhenNotEnabling(): void
    {
        $response = $this->updateOAuth2('github', [
            'clientId' => 'still-fake-' . \uniqid(),
            'clientSecret' => 'still-fake-secret',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertFalse($response['body']['enabled']);
    }

    public function testUpdateOAuth2AppleRoundTrip(): void
    {
        $update = $this->updateOAuth2('apple', [
            'serviceId' => 'ip.appwrite.app.web',
            'keyId' => 'P4000000N8',
            'teamId' => 'D4000000R6',
            'p8File' => '-----BEGIN PRIVATE KEY-----TEST-----END PRIVATE KEY-----',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('apple', $update['body']['$id']);
        $this->assertSame('ip.appwrite.app.web', $update['body']['serviceId']);
        $this->assertSame('P4000000N8', $update['body']['keyId']);
        $this->assertSame('D4000000R6', $update['body']['teamId']);
        $this->assertSame('', $update['body']['p8File']);
        $this->assertTrue($update['body']['enabled']);

        $get = $this->getOAuth2Provider('apple');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('ip.appwrite.app.web', $get['body']['serviceId']);
        $this->assertSame('', $get['body']['p8File']);
    }

    public function testUpdateOAuth2NativeClientIdsRoundTrip(): void
    {
        $update = $this->updateOAuth2('apple', [
            'serviceId' => 'ip.appwrite.app.web',
            'keyId' => 'P4000000N8',
            'teamId' => 'D4000000R6',
            'p8File' => '-----BEGIN PRIVATE KEY-----TEST-----END PRIVATE KEY-----',
            'nativeClientIds' => ['com.example.app', 'com.example.app.dev'],
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame(['com.example.app', 'com.example.app.dev'], $update['body']['nativeClientIds']);

        $get = $this->getOAuth2Provider('apple');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame(['com.example.app', 'com.example.app.dev'], $get['body']['nativeClientIds']);

        // A partial update leaves the list untouched
        $update = $this->updateOAuth2('apple', [
            'keyId' => 'P4000000N9',
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame(['com.example.app', 'com.example.app.dev'], $update['body']['nativeClientIds']);

        // An empty array clears the list
        $update = $this->updateOAuth2('apple', [
            'nativeClientIds' => [],
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame([], $update['body']['nativeClientIds']);

        $update = $this->updateOAuth2('google', [
            'clientId' => 'google-client',
            'clientSecret' => 'google-secret',
            'nativeClientIds' => ['120000000095-android.apps.googleusercontent.com'],
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame(['120000000095-android.apps.googleusercontent.com'], $update['body']['nativeClientIds']);
    }

    /**
     * The two sign-in methods are switched on independently. With complete
     * browser credentials stored and the browser flow off, switching on only
     * native sign-in must leave the browser flow off.
     */
    public function testUpdateOAuth2NativeEnabledLeavesBrowserSignInAlone(): void
    {
        $update = $this->updateOAuth2('apple', [
            'serviceId' => 'ip.appwrite.app.web',
            'keyId' => 'P4000000N8',
            'teamId' => 'D4000000R6',
            'p8File' => '-----BEGIN PRIVATE KEY-----TEST-----END PRIVATE KEY-----',
            'enabled' => false,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertFalse($update['body']['enabled']);

        $update = $this->updateOAuth2('apple', [
            'nativeEnabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertTrue($update['body']['nativeEnabled']);
        $this->assertFalse($update['body']['enabled']);

        $update = $this->updateOAuth2('apple', [
            'nativeClientIds' => ['com.example.app'],
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertFalse($update['body']['enabled']);

        $get = $this->getOAuth2Provider('apple');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertTrue($get['body']['nativeEnabled']);
        $this->assertFalse($get['body']['enabled']);

        // A request that says nothing about either method still switches the
        // browser flow on once the credentials are complete, as before.
        $update = $this->updateOAuth2('apple', [
            'keyId' => 'P4000000N9',
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertTrue($update['body']['enabled']);
        $this->assertTrue($update['body']['nativeEnabled']);
    }

    /**
     * `nativeEnabled` is the only switch for native sign-in. Toggling the
     * browser flow's `enabled` in either direction leaves it untouched, and
     * switching native sign-in off leaves the browser flow untouched.
     */
    public function testUpdateOAuth2EnabledLeavesNativeSignInAlone(): void
    {
        $update = $this->updateOAuth2('apple', [
            'serviceId' => 'ip.appwrite.app.web',
            'keyId' => 'P4000000N8',
            'teamId' => 'D4000000R6',
            'p8File' => '-----BEGIN PRIVATE KEY-----TEST-----END PRIVATE KEY-----',
            'nativeClientIds' => ['com.example.app'],
            'nativeEnabled' => true,
            'enabled' => false,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertTrue($update['body']['nativeEnabled']);
        $this->assertFalse($update['body']['enabled']);

        $update = $this->updateOAuth2('apple', ['enabled' => true]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertTrue($update['body']['enabled']);
        $this->assertTrue($update['body']['nativeEnabled']);

        $update = $this->updateOAuth2('apple', ['enabled' => false]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertFalse($update['body']['enabled']);
        $this->assertTrue($update['body']['nativeEnabled']);
        $this->assertSame(['com.example.app'], $update['body']['nativeClientIds']);

        $update = $this->updateOAuth2('apple', ['enabled' => true]);
        $this->assertSame(200, $update['headers']['status-code']);

        $update = $this->updateOAuth2('apple', ['nativeEnabled' => false]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertFalse($update['body']['nativeEnabled']);
        $this->assertTrue($update['body']['enabled']);
    }

    /**
     * Native sign-in needs an audience to match tokens against, so switching it
     * on without one is refused at configuration time rather than at sign-in.
     */
    public function testUpdateOAuth2NativeEnabledRequiresAudience(): void
    {
        // Clear both audience sources in the same call, so the refusal cannot
        // depend on what another test left behind.
        $update = $this->updateOAuth2('apple', [
            'serviceId' => '',
            'nativeClientIds' => [],
            'nativeEnabled' => true,
        ]);

        $this->assertSame(400, $update['headers']['status-code']);
        $this->assertStringContainsString('native client ID', (string) $update['body']['message']);

        $update = $this->updateOAuth2('apple', [
            'nativeClientIds' => ['com.example.app'],
            'nativeEnabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertTrue($update['body']['nativeEnabled']);
        $this->assertFalse($update['body']['enabled']);
        $this->assertSame(['com.example.app'], $update['body']['nativeClientIds']);
    }

    public function testUpdateOAuth2OidcRoundTrip(): void
    {
        $update = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-client',
            'clientSecret' => 'oidc-secret',
            'wellKnownURL' => 'https://idp.example/.well-known/openid-configuration',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('oidc', $update['body']['$id']);
        $this->assertSame('oidc-client', $update['body']['clientId']);
        $this->assertSame('', $update['body']['clientSecret']);
        $this->assertSame('https://idp.example/.well-known/openid-configuration', $update['body']['wellKnownURL']);
        $this->assertTrue($update['body']['enabled']);
    }

    public function testUpdateOAuth2OidcRejectsIncompleteDiscoveryConfig(): void
    {
        $response = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-client',
            'clientSecret' => 'oidc-secret',
            'authorizationURL' => 'https://idp.example/oauth2/authorize',
            'userInfoURL' => 'https://idp.example/oauth2/userinfo',
            'enabled' => true,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    /**
     * @return iterable<string, array{string, string, string, array<string, string>, array<string, string>}>
     */
    public static function endpointChangeProvider(): iterable
    {
        yield 'oidc wellKnownURL' => ['oidc', 'clientId', 'clientSecret', ['wellKnownURL' => 'https://idp.example/.well-known/openid-configuration'], ['wellKnownURL' => 'https://other.example/.well-known/openid-configuration']];
        yield 'oidc tokenURL' => ['oidc', 'clientId', 'clientSecret', ['wellKnownURL' => 'https://idp.example/.well-known/openid-configuration'], ['tokenURL' => 'https://other.example/oauth2/token']];
        yield 'okta domain' => ['okta', 'clientId', 'clientSecret', ['domain' => 'trial-6400025.okta.com'], ['domain' => 'other-6400025.okta.com']];
        yield 'okta authorizationServerId' => ['okta', 'clientId', 'clientSecret', ['domain' => 'trial-6400025.okta.com', 'authorizationServerId' => 'aus000000000000000h7z'], ['authorizationServerId' => 'aus000000000000000x9y']];
        yield 'auth0 endpoint' => ['auth0', 'clientId', 'clientSecret', ['endpoint' => 'example.us.auth0.com'], ['endpoint' => 'other.us.auth0.com']];
        yield 'gitlab endpoint' => ['gitlab', 'applicationId', 'secret', ['endpoint' => 'https://gitlab.example.com'], ['endpoint' => 'https://other.example.com']];
        yield 'authentik endpoint' => ['authentik', 'clientId', 'clientSecret', ['endpoint' => 'example.authentik.com'], ['endpoint' => 'other.authentik.com']];
        yield 'clerk endpoint' => ['clerk', 'clientId', 'clientSecret', ['endpoint' => 'clerk.example.com'], ['endpoint' => 'clerk.other.com']];
        yield 'fusionauth endpoint' => ['fusionauth', 'clientId', 'clientSecret', ['endpoint' => 'example.fusionauth.io'], ['endpoint' => 'other.fusionauth.io']];
        yield 'keycloak endpoint' => ['keycloak', 'clientId', 'clientSecret', ['endpoint' => 'keycloak.example.com', 'realmName' => 'appwrite-realm'], ['endpoint' => 'keycloak.other.com']];
        yield 'keycloak realmName' => ['keycloak', 'clientId', 'clientSecret', ['endpoint' => 'keycloak.example.com', 'realmName' => 'appwrite-realm'], ['realmName' => 'other-realm']];
    }

    #[DataProvider('endpointChangeProvider')]
    public function testUpdateOAuth2EndpointChangeRequiresSecret(string $provider, string $idParam, string $secretParam, array $seed, array $change): void
    {
        $response = $this->updateOAuth2($provider, [
            $idParam => $provider . '-client',
            $secretParam => $provider . '-secret',
            'enabled' => false,
            ...$seed,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        $response = $this->updateOAuth2($provider, $change);
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        /**
         * Test for SUCCESS
         */
        $response = $this->updateOAuth2($provider, $seed);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->updateOAuth2($provider, [
            $secretParam => $provider . '-rotated',
            ...$change,
        ]);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(\array_values($change)[0], $response['body'][\array_key_first($change)]);
        $this->assertSame('', $response['body'][$secretParam]);
    }

    public function testUpdateOAuth2OktaRoundTrip(): void
    {
        $update = $this->updateOAuth2('okta', [
            'clientId' => '0oa00000000000000698',
            'clientSecret' => 'okta-secret',
            'domain' => 'trial-6400025.okta.com',
            'authorizationServerId' => 'aus000000000000000h7z',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('okta', $update['body']['$id']);
        $this->assertSame('0oa00000000000000698', $update['body']['clientId']);
        $this->assertSame('trial-6400025.okta.com', $update['body']['domain']);
        $this->assertSame('aus000000000000000h7z', $update['body']['authorizationServerId']);
        $this->assertSame('', $update['body']['clientSecret']);
        $this->assertTrue($update['body']['enabled']);
    }

    public function testUpdateOAuth2ClerkRoundTrip(): void
    {
        $update = $this->updateOAuth2('clerk', [
            'clientId' => 'clerk-client',
            'clientSecret' => 'clerk-secret',
            'endpoint' => 'clerk.example.com',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('clerk-client', $update['body']['clientId']);
        $this->assertSame('clerk.example.com', $update['body']['endpoint']);
        $this->assertSame('', $update['body']['clientSecret']);
        $this->assertTrue($update['body']['enabled']);
    }

    public function testUpdateOAuth2ClerkEnableRequiresEndpoint(): void
    {
        $response = $this->updateOAuth2('clerk', [
            'clientId' => 'clerk-client',
            'clientSecret' => 'clerk-secret',
            'enabled' => true,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateOAuth2GoogleRoundTrip(): void
    {
        $update = $this->updateOAuth2('google', [
            'clientId' => 'google-client',
            'clientSecret' => 'google-secret',
            'prompt' => ['select_account'],
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('google', $update['body']['$id']);
        $this->assertSame('google-client', $update['body']['clientId']);
        $this->assertSame(['select_account'], $update['body']['prompt']);
        $this->assertSame('', $update['body']['clientSecret']);
        $this->assertTrue($update['body']['enabled']);
    }

    public function testUpdateOAuth2NaverRoundTrip(): void
    {
        /**
         * Test for SUCCESS
         */
        $update = $this->updateOAuth2('naver', [
            'clientId' => 'naver-client',
            'clientSecret' => 'naver-secret',
            'enabled' => true,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('naver', $update['body']['$id']);
        $this->assertSame('naver-client', $update['body']['clientId']);
        $this->assertSame('', $update['body']['clientSecret']);
        $this->assertTrue($update['body']['enabled']);

        $get = $this->getOAuth2Provider('naver');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('naver-client', $get['body']['clientId']);
        $this->assertSame('', $get['body']['clientSecret']);
        $this->assertTrue($get['body']['enabled']);

        /**
         * Test for FAILURE
         */
        $update = $this->updateOAuth2('naver', [
            'clientSecret' => '',
            'enabled' => true,
        ]);

        $this->assertSame(400, $update['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $update['body']['type']);

        $update = $this->updateOAuth2('naver', [
            'enabled' => false,
        ], authenticated: false);

        $this->assertSame(401, $update['headers']['status-code']);
    }

    /**
     * @return \Iterator<string, array{string, array<string, string>, array<int, string>, string, bool}>
     */
    public static function promptProviders(): \Iterator
    {
        // Providers that verify credentials against the real API when enabled are only checked through the project API.
        yield 'auth0' => ['auth0', ['clientId' => 'auth0-client', 'clientSecret' => 'auth0-secret', 'endpoint' => 'example.us.auth0.com'], ['login', 'consent'], 'login consent', true];
        yield 'discord' => ['discord', ['clientId' => '950722000000343754', 'clientSecret' => 'discord-secret'], ['none'], 'none', true];
        yield 'github' => ['github', ['clientId' => 'github-client', 'clientSecret' => 'github-secret'], ['select_account'], 'select_account', false];
        yield 'kakao' => ['kakao', ['clientId' => 'kakao-client', 'clientSecret' => 'kakao-secret'], ['login', 'select_account'], 'login,select_account', false];
        yield 'microsoft' => ['microsoft', ['applicationId' => 'microsoft-client', 'applicationSecret' => 'microsoft-secret', 'tenant' => 'common'], ['select_account'], 'select_account', false];
        yield 'okta' => ['okta', ['clientId' => 'okta-client', 'clientSecret' => 'okta-secret', 'domain' => 'trial-6400025.okta.com'], ['none'], 'none', true];
        yield 'salesforce' => ['salesforce', ['customerKey' => 'salesforce-client', 'customerSecret' => 'salesforce-secret'], ['login', 'consent'], 'login consent', true];
        yield 'zoho' => ['zoho', ['clientId' => 'zoho-client', 'clientSecret' => 'zoho-secret'], ['consent'], 'consent', true];
    }

    /**
     * @param array<string, string> $credentials
     * @param array<int, string> $prompt
     */
    #[DataProvider('promptProviders')]
    public function testUpdateOAuth2Prompt(string $provider, array $credentials, array $prompt, string $query, bool $login): void
    {
        /**
         * Test for SUCCESS
         */
        $update = $this->updateOAuth2($provider, \array_merge($credentials, [
            'prompt' => $prompt,
            'enabled' => $login,
        ]));

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame($prompt, $update['body']['prompt']);

        $get = $this->getOAuth2Provider($provider);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($prompt, $get['body']['prompt']);

        if ($login) {
            $this->assertSame($query, $this->getLoginQuery($provider)['prompt'] ?? null);
        }

        $update = $this->updateOAuth2($provider, [
            'prompt' => [],
            'enabled' => $login,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame([], $update['body']['prompt']);

        if ($login) {
            $this->assertArrayNotHasKey('prompt', $this->getLoginQuery($provider));
        }

        /**
         * Test for FAILURE
         */
        $update = $this->updateOAuth2($provider, [
            'prompt' => ['unknown'],
        ]);

        $this->assertSame(400, $update['headers']['status-code']);
    }

    public function testUpdateOAuth2PromptEnableRequiresClientSecret(): void
    {
        $response = $this->updateOAuth2('zoho', [
            'clientId' => 'zoho-client',
            'prompt' => ['consent'],
            'enabled' => true,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        $response = $this->updateOAuth2('salesforce', [
            'customerKey' => 'salesforce-client',
            'prompt' => ['login'],
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['login'], $response['body']['prompt']);
        $this->assertFalse($response['body']['enabled']);
    }

    public function testUpdateOAuth2PromptNoneMustBeAlone(): void
    {
        $update = $this->updateOAuth2('okta', [
            'prompt' => ['none', 'login'],
        ]);

        $this->assertSame(400, $update['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $update['body']['type']);

        $update = $this->updateOAuth2('discord', [
            'prompt' => ['none', 'consent'],
        ]);

        $this->assertSame(400, $update['headers']['status-code']);
    }

    public function testUpdateOAuth2DropboxCustomFieldRoundTrip(): void
    {
        $update = $this->updateOAuth2('dropbox', [
            'appKey' => 'dropbox-app-key',
            'appSecret' => 'dropbox-app-secret',
            'enabled' => false,
        ]);

        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame('dropbox', $update['body']['$id']);
        $this->assertSame('dropbox-app-key', $update['body']['appKey']);
        $this->assertSame('', $update['body']['appSecret']);
        $this->assertArrayNotHasKey('clientId', $update['body']);
        $this->assertArrayNotHasKey('clientSecret', $update['body']);

        $get = $this->getOAuth2Provider('dropbox');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('dropbox-app-key', $get['body']['appKey']);
        $this->assertSame('', $get['body']['appSecret']);
    }

    /**
     * @return array<string, mixed>
     */
    protected function getLoginQuery(string $provider): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/account/sessions/oauth2/' . $provider, [
            'x-appwrite-project' => $this->getProject()['$id'],
        ], followRedirects: false);

        $this->assertSame(301, $response['headers']['status-code']);

        \parse_str((string) \parse_url($response['headers']['location'], PHP_URL_QUERY), $query);

        return $query;
    }

    /**
     * @param array<string, mixed> $params
     */
    protected function updateOAuth2(string $provider, array $params, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(
            Client::METHOD_PATCH,
            '/project/oauth2/' . $provider,
            $headers,
            $params,
        );
    }

    protected function getOAuth2Provider(string $providerId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(
            Client::METHOD_GET,
            '/project/oauth2/' . $providerId,
            $headers,
        );
    }

    protected function listOAuth2Providers(?array $queries = null, ?bool $total = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($queries !== null) {
            $params['queries'] = $queries;
        }

        if ($total !== null) {
            $params['total'] = $total;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(
            Client::METHOD_GET,
            '/project/oauth2',
            $headers,
            $params,
        );
    }

    public function testUpdateOAuth2OidcPromptAndMaxAge(): void
    {
        $response = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-prompt-client',
            'clientSecret' => 'oidc-prompt-secret',
            'wellKnownURL' => 'https://idp.example.com/.well-known/openid-configuration',
            'prompt' => ['login', 'consent'],
            'maxAge' => 3600,
            'enabled' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['login', 'consent'], $response['body']['prompt']);
        $this->assertSame(3600, $response['body']['maxAge']);

        // GET reads back prompt + maxAge while hiding the clientSecret.
        $get = $this->getOAuth2Provider('oidc');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame(['login', 'consent'], $get['body']['prompt']);
        $this->assertSame(3600, $get['body']['maxAge']);
        $this->assertSame('', $get['body']['clientSecret']);

        // Cleanup
        $this->updateOAuth2('oidc', [
            'clientId' => '',
            'clientSecret' => '',
            'wellKnownURL' => '',
            'authorizationURL' => '',
            'tokenURL' => '',
            'userInfoURL' => '',
            'prompt' => [],
            'enabled' => false,
        ]);
    }

    public function testUpdateOAuth2OidcPartialPreservesPromptAndMaxAge(): void
    {
        // Seed prompt + maxAge.
        $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-seed-client',
            'clientSecret' => 'oidc-seed-secret',
            'wellKnownURL' => 'https://idp.example.com/.well-known/openid-configuration',
            'prompt' => ['select_account'],
            'maxAge' => 120,
            'enabled' => false,
        ]);

        // Update only clientId — prompt and maxAge must be preserved.
        $response = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-rotated-client',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('oidc-rotated-client', $response['body']['clientId']);
        $this->assertSame(['select_account'], $response['body']['prompt']);
        $this->assertSame(120, $response['body']['maxAge']);

        // Cleanup
        $this->updateOAuth2('oidc', [
            'clientId' => '',
            'clientSecret' => '',
            'wellKnownURL' => '',
            'prompt' => [],
            'enabled' => false,
        ]);
    }

    public function testUpdateOAuth2OidcPromptNoneAloneRejected(): void
    {
        $response = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-prompt-none',
            'clientSecret' => 'oidc-prompt-none-secret',
            'prompt' => ['none', 'consent'],
            'enabled' => false,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateOAuth2OidcMaxAgeNegativeRejected(): void
    {
        $response = $this->updateOAuth2('oidc', [
            'clientId' => 'oidc-maxage-negative',
            'clientSecret' => 'oidc-maxage-negative-secret',
            'maxAge' => -1,
            'enabled' => false,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testDeletePasswords(): void
    {
        // A dedicated project keeps the project-wide reset from refusing the
        // passwords of any test running in parallel against the shared project.
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $accountHeaders = function (string $sessionSecret) use ($projectId): array {
            return [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $sessionSecret,
            ];
        };

        $signIn = function (string $email, string $password) use ($publicHeaders): array {
            return $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
                'email' => $email,
                'password' => $password,
            ]);
        };

        $createUser = function (string $email, string $password) use ($projectHeaders): string {
            $user = $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => $password,
                'name' => 'Passwords Delete User',
            ]);
            $this->assertSame(201, $user['headers']['status-code']);

            return $user['body']['$id'];
        };

        $password = 'Password123!';

        // Setup: users with a password, one of them signed in already
        $email1 = 'passwords-delete-' . uniqid() . '@localhost.test';
        $email2 = 'passwords-delete-' . uniqid() . '@localhost.test';
        $email3 = 'passwords-delete-' . uniqid() . '@localhost.test';
        $idleEmail = 'passwords-delete-' . uniqid() . '@localhost.test';

        $userId1 = $createUser($email1, $password);
        $userId2 = $createUser($email2, $password);
        $userId3 = $createUser($email3, $password);
        $createUser($idleEmail, $password);

        $session = $signIn($email1, $password);
        $this->assertSame(201, $session['headers']['status-code']);
        $sessionSecret = $session['cookies']['a_session_' . $projectId];

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId2 . '/sessions', $projectHeaders);
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertSame(0, $sessions['body']['total']);

        /**
         * Test for SUCCESS
         */

        $response = $this->client->call(Client::METHOD_DELETE, '/project/passwords', $projectHeaders, []);
        $this->assertSame(204, $response['headers']['status-code']);

        // Every existing password is refused for sign-in, without creating a session
        $this->assertEventually(function () use ($signIn, $email1, $email2, $email3, $idleEmail, $password, $projectId) {
            foreach ([$email1, $email2, $email3, $idleEmail] as $email) {
                $response = $signIn($email, $password);
                $this->assertSame(412, $response['headers']['status-code']);
                $this->assertSame('user_password_reset_required', $response['body']['type']);
                $this->assertArrayNotHasKey('a_session_' . $projectId, $response['cookies']);
            }
        }, 15_000, 500);

        $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId2 . '/sessions', $projectHeaders);
        $this->assertSame(200, $sessions['headers']['status-code']);
        $this->assertSame(0, $sessions['body']['total']);

        // Sessions created before the reset stay signed in
        $account = $this->client->call(Client::METHOD_GET, '/account', $accountHeaders($sessionSecret));
        $this->assertSame(200, $account['headers']['status-code']);
        $this->assertSame($userId1, $account['body']['$id']);

        // A signed-in user resets by changing their password
        $newPassword1 = 'Changed-' . Id::unique();
        $update = $this->client->call(Client::METHOD_PATCH, '/account/password', $accountHeaders($sessionSecret), [
            'password' => $newPassword1,
            'oldPassword' => $password,
        ]);
        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame(201, $signIn($email1, $newPassword1)['headers']['status-code']);

        // A signed-out user resets through password recovery
        $recovery = $this->client->call(Client::METHOD_POST, '/account/recovery', $publicHeaders, [
            'email' => $email2,
            'url' => 'http://localhost/recovery',
        ]);
        $this->assertSame(201, $recovery['headers']['status-code']);

        $mail = $this->getLastEmailByAddress($email2, function ($mail) {
            $this->assertStringContainsString('Password Reset', (string) $mail['subject']);
        });
        $secret = $this->extractQueryParamsFromEmailLink($mail['html'])['secret'];

        $newPassword2 = 'Recovered-' . Id::unique();
        $recovery = $this->client->call(Client::METHOD_PUT, '/account/recovery', $publicHeaders, [
            'userId' => $userId2,
            'secret' => $secret,
            'password' => $newPassword2,
        ]);
        $this->assertSame(200, $recovery['headers']['status-code']);
        $this->assertSame(201, $signIn($email2, $newPassword2)['headers']['status-code']);

        // A password set for the user through the Users API counts as a reset
        $newPassword3 = 'Assigned-' . Id::unique();
        $update = $this->client->call(Client::METHOD_PATCH, '/users/' . $userId3 . '/password', $projectHeaders, [
            'password' => $newPassword3,
        ]);
        $this->assertSame(200, $update['headers']['status-code']);
        $this->assertSame(201, $signIn($email3, $newPassword3)['headers']['status-code']);

        // Users created after the reset sign in normally
        $email4 = 'passwords-delete-' . uniqid() . '@localhost.test';
        $createUser($email4, $password);
        $this->assertSame(201, $signIn($email4, $password)['headers']['status-code']);

        /**
         * Test for FAILURE
         */

        // A wrong password keeps the generic error, so the reset reveals nothing
        $response = $signIn($email1, 'Wrong-' . $password);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('user_invalid_credentials', $response['body']['type']);

        // A user who has not reset yet stays refused after other users reset theirs
        $response = $signIn($idleEmail, $password);
        $this->assertSame(412, $response['headers']['status-code']);
        $this->assertSame('user_password_reset_required', $response['body']['type']);
    }

    public function testDeletePasswordsScopeFailures(): void
    {
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        /**
         * Test for FAILURE
         */

        // A key without the users.write scope is rejected
        $readKey = $this->getNewKey(['users.read']);
        $response = $this->client->call(Client::METHOD_DELETE, '/project/passwords', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $readKey,
        ], []);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // An ordinary user session is rejected
        $email = 'passwords-delete-' . uniqid() . '@localhost.test';
        $password = 'Password123!';

        $user = $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Passwords Delete Member',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/passwords', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ], []);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // No credentials at all are rejected
        $response = $this->client->call(Client::METHOD_DELETE, '/project/passwords', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], []);
        $this->assertSame(401, $response['headers']['status-code']);

        // None of the rejected calls reset anything
        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);
    }

    public function testDeletePasswordsCrossProjectIsolation(): void
    {
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];
        $password = 'Password123!';

        $otherProject = $this->getProject(true);
        $otherProjectId = $otherProject['$id'];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $signIn = function (string $email, string $projectId) use ($password): array {
            return $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
            ], [
                'email' => $email,
                'password' => $password,
            ]);
        };

        // Setup: a user with a password in each project
        $email = 'passwords-delete-' . uniqid() . '@localhost.test';
        $otherEmail = 'passwords-delete-' . uniqid() . '@localhost.test';

        $user = $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Passwords Delete Isolated User',
        ]);
        $this->assertSame(201, $user['headers']['status-code']);

        $otherUser = $this->client->call(Client::METHOD_POST, '/users', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $otherProjectId,
            'x-appwrite-key' => $otherProject['apiKey'],
        ], [
            'userId' => Id::unique(),
            'email' => $otherEmail,
            'password' => $password,
            'name' => 'Passwords Delete Other User',
        ]);
        $this->assertSame(201, $otherUser['headers']['status-code']);

        /**
         * Test for SUCCESS
         */

        // Reset the passwords of the first project only
        $response = $this->client->call(Client::METHOD_DELETE, '/project/passwords', $projectHeaders, []);
        $this->assertSame(204, $response['headers']['status-code']);

        // The first project's password is refused, the other project's still signs in
        $this->assertEventually(function () use ($signIn, $email, $projectId) {
            $response = $signIn($email, $projectId);
            $this->assertSame(412, $response['headers']['status-code']);
            $this->assertSame('user_password_reset_required', $response['body']['type']);
        }, 15_000, 500);

        $this->assertSame(201, $signIn($otherEmail, $otherProjectId)['headers']['status-code']);
    }

    // =========================================================================
    // Create Web platform tests
    // =========================================================================

    public function testCreateWebPlatform(): void
    {
        $platform = $this->createWebPlatform(
            Id::unique(),
            'My Web App',
            'app.example.com',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertNotEmpty($platform['body']['$id']);
        $this->assertSame('My Web App', $platform['body']['name']);
        $this->assertSame('web', $platform['body']['type']);
        $this->assertSame('app.example.com', $platform['body']['hostname']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getPlatform($platform['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platform['body']['$id'], $get['body']['$id']);
        $this->assertSame('My Web App', $get['body']['name']);
        $this->assertSame('web', $get['body']['type']);
        $this->assertSame('app.example.com', $get['body']['hostname']);

        // Verify via LIST
        $list = $this->listPlatforms(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['platforms']));

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateWebPlatformWithoutAuthentication(): void
    {
        $response = $this->createWebPlatform(
            Id::unique(),
            'No Auth Web',
            'noauth.example.com',
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateWebPlatformInvalidId(): void
    {
        $platform = $this->createWebPlatform(
            '!invalid-id!',
            'Invalid ID Web',
            'invalid.example.com',
        );

        $this->assertSame(400, $platform['headers']['status-code']);
    }

    public function testCreateWebPlatformMissingName(): void
    {
        $response = $this->createWebPlatform(
            Id::unique(),
            null,
            'missing.example.com',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateWebPlatformEmptyHostname(): void
    {
        $response = $this->createWebPlatform(
            Id::unique(),
            'Empty Hostname',
            '',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateWebPlatformRejectsWhitespaceOnlyValues(): void
    {
        $response = $this->createWebPlatform(
            Id::unique(),
            ' ',
            'whitespace-name.example.com',
        );
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->createWebPlatform(
            Id::unique(),
            'Whitespace Hostname',
            ' ',
        );
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateAndroidPlatformRejectsWhitespaceOnlyValues(): void
    {
        $response = $this->createAndroidPlatform(
            Id::unique(),
            ' ',
            'com.example.whitespace',
        );
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->createAndroidPlatform(
            Id::unique(),
            'Whitespace Application Id',
            ' ',
        );
        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateWebPlatformRejectsWhitespaceOnlyValues(): void
    {
        $platform = $this->createWebPlatform(
            Id::unique(),
            'Update Whitespace Web',
            'update-whitespace.example.com',
        );
        $this->assertSame(201, $platform['headers']['status-code']);

        $response = $this->updateWebPlatform(
            $platform['body']['$id'],
            ' ',
            'update-whitespace.example.com',
        );
        $this->assertSame(400, $response['headers']['status-code']);

        $response = $this->updateWebPlatform(
            $platform['body']['$id'],
            'Update Whitespace Web',
            ' ',
        );
        $this->assertSame(400, $response['headers']['status-code']);

        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateAndUpdatePlatformsRejectBlankValues(): void
    {
        $blanks = [
            'space' => ' ',
            'spaces' => '   ',
            'tab' => "\t",
            'line feed' => "\n",
            'no-break space' => "\u{00A0}",
            'ideographic space' => "\u{3000}",
            'zero width space' => "\u{200B}",
        ];
        $platforms = [
            'android' => ['name' => 'My App', 'applicationId' => 'com.example.app'],
            'apple' => ['name' => 'My App', 'bundleIdentifier' => 'com.example.app'],
            'linux' => ['name' => 'My App', 'packageName' => 'com.example.app'],
            'windows' => ['name' => 'My App', 'packageIdentifierName' => 'com.example.app'],
            'web' => ['name' => 'My App', 'hostname' => 'app.example.com'],
        ];
        $creates = [
            'android' => ['name', 'applicationId'],
            'apple' => ['name', 'bundleIdentifier'],
            'linux' => ['name', 'packageName'],
            'windows' => ['name', 'packageIdentifierName'],
            'web' => ['name', 'hostname', 'key', 'type'],
        ];
        $updates = [...$creates, 'web' => ['name', 'hostname', 'key']];
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        // Test for FAILURE
        foreach ($creates as $type => $parameters) {
            foreach ($parameters as $parameter) {
                foreach ($blanks as $label => $blank) {
                    $message = "POST /project/platforms/{$type} with a blank {$parameter} ({$label})";
                    $platformId = Id::unique();

                    $response = $this->client->call(Client::METHOD_POST, '/project/platforms/' . $type, $headers, [
                        'platformId' => $platformId,
                        ...$platforms[$type],
                        $parameter => $blank,
                    ]);

                    $this->assertSame(400, $response['headers']['status-code'], $message);
                    $this->assertSame(404, $this->getPlatform($platformId)['headers']['status-code'], $message);
                }
            }
        }

        $platformIds = [];
        foreach ($platforms as $type => $values) {
            $platform = $this->client->call(Client::METHOD_POST, '/project/platforms/' . $type, $headers, [
                'platformId' => Id::unique(),
                ...$values,
            ]);
            $this->assertSame(201, $platform['headers']['status-code'], "POST /project/platforms/{$type}");
            $platformIds[$type] = $platform['body']['$id'];
        }

        foreach ($updates as $type => $parameters) {
            foreach ($parameters as $parameter) {
                foreach ($blanks as $label => $blank) {
                    $message = "PUT /project/platforms/{$type}/:platformId with a blank {$parameter} ({$label})";

                    $response = $this->client->call(Client::METHOD_PUT, '/project/platforms/' . $type . '/' . $platformIds[$type], $headers, [
                        ...$platforms[$type],
                        'name' => 'Renamed App',
                        $parameter => $blank,
                    ]);

                    $this->assertSame(400, $response['headers']['status-code'], $message);
                }
            }
        }

        foreach ($platforms as $type => $values) {
            $message = "GET /project/platforms/:platformId of the {$type} platform";
            $platform = $this->getPlatform($platformIds[$type]);

            $this->assertSame(200, $platform['headers']['status-code'], $message);
            foreach ($values as $parameter => $value) {
                $this->assertSame($value, $platform['body'][$parameter], $message);
            }
        }

        // Test for SUCCESS
        foreach ($platforms as $type => $values) {
            $message = "POST /project/platforms/{$type} with a padded name";
            $created = $this->client->call(Client::METHOD_POST, '/project/platforms/' . $type, $headers, [
                'platformId' => Id::unique(),
                ...$values,
                'name' => ' My App ',
            ]);
            $this->assertSame(201, $created['headers']['status-code'], $message);
            $this->assertSame(' My App ', $created['body']['name'], $message);

            $message = "PUT /project/platforms/{$type}/:platformId with a padded name";
            $updated = $this->client->call(Client::METHOD_PUT, '/project/platforms/' . $type . '/' . $platformIds[$type], $headers, [
                ...$values,
                'name' => ' My App ',
            ]);
            $this->assertSame(200, $updated['headers']['status-code'], $message);
            $this->assertSame(' My App ', $updated['body']['name'], $message);

            $this->deletePlatform($created['body']['$id']);
            $this->deletePlatform($platformIds[$type]);
        }
    }

    public function testCreateWebPlatformDuplicateId(): void
    {
        $platformId = Id::unique();

        $platform = $this->createWebPlatform(
            $platformId,
            'Web Dup 1',
            'dup1.example.com',
        );

        $this->assertSame(201, $platform['headers']['status-code']);

        // Attempt to create with same ID
        $duplicate = $this->createWebPlatform(
            $platformId,
            'Web Dup 2',
            'dup2.example.com',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('platform_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testCreateWebPlatformCustomId(): void
    {
        $customId = 'my-custom-web-platform';

        $platform = $this->createWebPlatform(
            $customId,
            'Custom ID Web',
            'custom.example.com',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame($customId, $platform['body']['$id']);

        // Verify via GET
        $get = $this->getPlatform($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deletePlatform($customId);
    }

    // =========================================================================
    // Create Apple platform tests
    // =========================================================================

    public function testCreateApplePlatform(): void
    {
        $platform = $this->createApplePlatform(
            Id::unique(),
            'My Apple App',
            'com.example.myapp',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertNotEmpty($platform['body']['$id']);
        $this->assertSame('My Apple App', $platform['body']['name']);
        $this->assertSame('apple', $platform['body']['type']);
        $this->assertSame('com.example.myapp', $platform['body']['bundleIdentifier']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getPlatform($platform['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platform['body']['$id'], $get['body']['$id']);
        $this->assertSame('My Apple App', $get['body']['name']);
        $this->assertSame('apple', $get['body']['type']);
        $this->assertSame('com.example.myapp', $get['body']['bundleIdentifier']);

        // Verify via LIST
        $list = $this->listPlatforms(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['platforms']));

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateApplePlatformWithoutAuthentication(): void
    {
        $response = $this->createApplePlatform(
            Id::unique(),
            'No Auth Apple',
            'com.example.noauth',
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateApplePlatformInvalidId(): void
    {
        $platform = $this->createApplePlatform(
            '!invalid-id!',
            'Invalid ID Apple',
            'com.example.invalidid',
        );

        $this->assertSame(400, $platform['headers']['status-code']);
    }

    public function testCreateApplePlatformMissingName(): void
    {
        $response = $this->createApplePlatform(
            Id::unique(),
            null,
            'com.example.missingname',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateApplePlatformMissingIdentifier(): void
    {
        $response = $this->createApplePlatform(
            Id::unique(),
            'Missing Identifier',
            null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateApplePlatformDuplicateId(): void
    {
        $platformId = Id::unique();

        $platform = $this->createApplePlatform(
            $platformId,
            'Apple Dup 1',
            'com.example.dup1',
        );

        $this->assertSame(201, $platform['headers']['status-code']);

        $duplicate = $this->createApplePlatform(
            $platformId,
            'Apple Dup 2',
            'com.example.dup2',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('platform_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testCreateApplePlatformCustomId(): void
    {
        $customId = 'my-custom-apple-platform';

        $platform = $this->createApplePlatform(
            $customId,
            'Custom ID Apple',
            'com.example.customid',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame($customId, $platform['body']['$id']);

        // Verify via GET
        $get = $this->getPlatform($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deletePlatform($customId);
    }

    // =========================================================================
    // Create Android platform tests
    // =========================================================================

    public function testCreateAndroidPlatform(): void
    {
        $platform = $this->createAndroidPlatform(
            Id::unique(),
            'My Android App',
            'com.example.android',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertNotEmpty($platform['body']['$id']);
        $this->assertSame('My Android App', $platform['body']['name']);
        $this->assertSame('android', $platform['body']['type']);
        $this->assertSame('com.example.android', $platform['body']['applicationId']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getPlatform($platform['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('android', $get['body']['type']);
        $this->assertSame('com.example.android', $get['body']['applicationId']);

        // Verify via LIST
        $list = $this->listPlatforms(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateAndroidPlatformWithoutAuthentication(): void
    {
        $response = $this->createAndroidPlatform(
            Id::unique(),
            'No Auth Android',
            'com.example.noauth',
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateAndroidPlatformInvalidId(): void
    {
        $platform = $this->createAndroidPlatform(
            '!invalid-id!',
            'Invalid ID Android',
            'com.example.invalidid',
        );

        $this->assertSame(400, $platform['headers']['status-code']);
    }

    public function testCreateAndroidPlatformMissingName(): void
    {
        $response = $this->createAndroidPlatform(
            Id::unique(),
            null,
            'com.example.missingname',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateAndroidPlatformMissingIdentifier(): void
    {
        $response = $this->createAndroidPlatform(
            Id::unique(),
            'Missing Identifier',
            null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateAndroidPlatformDuplicateId(): void
    {
        $platformId = Id::unique();

        $platform = $this->createAndroidPlatform(
            $platformId,
            'Android Dup 1',
            'com.example.dup1',
        );

        $this->assertSame(201, $platform['headers']['status-code']);

        $duplicate = $this->createAndroidPlatform(
            $platformId,
            'Android Dup 2',
            'com.example.dup2',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('platform_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testCreateAndroidPlatformCustomId(): void
    {
        $customId = 'my-custom-android-platform';

        $platform = $this->createAndroidPlatform(
            $customId,
            'Custom ID Android',
            'com.example.customid',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame($customId, $platform['body']['$id']);

        // Verify via GET
        $get = $this->getPlatform($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deletePlatform($customId);
    }

    // =========================================================================
    // Create Windows platform tests
    // =========================================================================

    public function testCreateWindowsPlatform(): void
    {
        $platform = $this->createWindowsPlatform(
            Id::unique(),
            'My Windows App',
            'com.example.windows',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertNotEmpty($platform['body']['$id']);
        $this->assertSame('My Windows App', $platform['body']['name']);
        $this->assertSame('windows', $platform['body']['type']);
        $this->assertSame('com.example.windows', $platform['body']['packageIdentifierName']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getPlatform($platform['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('windows', $get['body']['type']);
        $this->assertSame('com.example.windows', $get['body']['packageIdentifierName']);

        // Verify via LIST
        $list = $this->listPlatforms(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateWindowsPlatformWithoutAuthentication(): void
    {
        $response = $this->createWindowsPlatform(
            Id::unique(),
            'No Auth Windows',
            'com.example.noauth',
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateWindowsPlatformInvalidId(): void
    {
        $platform = $this->createWindowsPlatform(
            '!invalid-id!',
            'Invalid ID Windows',
            'com.example.invalidid',
        );

        $this->assertSame(400, $platform['headers']['status-code']);
    }

    public function testCreateWindowsPlatformMissingName(): void
    {
        $response = $this->createWindowsPlatform(
            Id::unique(),
            null,
            'com.example.missingname',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateWindowsPlatformMissingIdentifier(): void
    {
        $response = $this->createWindowsPlatform(
            Id::unique(),
            'Missing Identifier',
            null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateWindowsPlatformDuplicateId(): void
    {
        $platformId = Id::unique();

        $platform = $this->createWindowsPlatform(
            $platformId,
            'Windows Dup 1',
            'com.example.dup1',
        );

        $this->assertSame(201, $platform['headers']['status-code']);

        $duplicate = $this->createWindowsPlatform(
            $platformId,
            'Windows Dup 2',
            'com.example.dup2',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('platform_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testCreateWindowsPlatformCustomId(): void
    {
        $customId = 'my-custom-windows-platform';

        $platform = $this->createWindowsPlatform(
            $customId,
            'Custom ID Windows',
            'com.example.customid',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame($customId, $platform['body']['$id']);

        // Verify via GET
        $get = $this->getPlatform($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deletePlatform($customId);
    }

    // =========================================================================
    // Create Linux platform tests
    // =========================================================================

    public function testCreateLinuxPlatform(): void
    {
        $platform = $this->createLinuxPlatform(
            Id::unique(),
            'My Linux App',
            'com.example.linux',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertNotEmpty($platform['body']['$id']);
        $this->assertSame('My Linux App', $platform['body']['name']);
        $this->assertSame('linux', $platform['body']['type']);
        $this->assertSame('com.example.linux', $platform['body']['packageName']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($platform['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getPlatform($platform['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('linux', $get['body']['type']);
        $this->assertSame('com.example.linux', $get['body']['packageName']);

        // Verify via LIST
        $list = $this->listPlatforms(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testCreateLinuxPlatformWithoutAuthentication(): void
    {
        $response = $this->createLinuxPlatform(
            Id::unique(),
            'No Auth Linux',
            'com.example.noauth',
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateLinuxPlatformInvalidId(): void
    {
        $platform = $this->createLinuxPlatform(
            '!invalid-id!',
            'Invalid ID Linux',
            'com.example.invalidid',
        );

        $this->assertSame(400, $platform['headers']['status-code']);
    }

    public function testCreateLinuxPlatformMissingName(): void
    {
        $response = $this->createLinuxPlatform(
            Id::unique(),
            null,
            'com.example.missingname',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateLinuxPlatformMissingIdentifier(): void
    {
        $response = $this->createLinuxPlatform(
            Id::unique(),
            'Missing Identifier',
            null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateLinuxPlatformDuplicateId(): void
    {
        $platformId = Id::unique();

        $platform = $this->createLinuxPlatform(
            $platformId,
            'Linux Dup 1',
            'com.example.dup1',
        );

        $this->assertSame(201, $platform['headers']['status-code']);

        $duplicate = $this->createLinuxPlatform(
            $platformId,
            'Linux Dup 2',
            'com.example.dup2',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('platform_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testCreateLinuxPlatformCustomId(): void
    {
        $customId = 'my-custom-linux-platform';

        $platform = $this->createLinuxPlatform(
            $customId,
            'Custom ID Linux',
            'com.example.customid',
        );

        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame($customId, $platform['body']['$id']);

        // Verify via GET
        $get = $this->getPlatform($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deletePlatform($customId);
    }

    // =========================================================================
    // Update Web platform tests
    // =========================================================================

    public function testUpdateWebPlatform(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Original Web', 'original.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateWebPlatform($platformId, 'Updated Web', 'updated.example.com');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($platformId, $updated['body']['$id']);
        $this->assertSame('Updated Web', $updated['body']['name']);
        $this->assertSame('updated.example.com', $updated['body']['hostname']);

        // Verify update persisted via GET
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Web', $get['body']['name']);
        $this->assertSame('updated.example.com', $get['body']['hostname']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateWebPlatformWithoutAuthentication(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Auth Update Web', 'authupdate.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateWebPlatform($platformId, 'Updated', 'updated.example.com', false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateWebPlatformNotFound(): void
    {
        $updated = $this->updateWebPlatform('non-existent-id', 'New Name', 'new.example.com');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('platform_not_found', $updated['body']['type']);
    }

    public function testUpdateWebPlatformMethodUnsupported(): void
    {
        $platform = $this->createAndroidPlatform(Id::unique(), 'Android Platform', 'com.example.app');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateWebPlatform($platformId, 'Updated Name', 'updated.example.com');

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('platform_method_unsupported', $updated['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // Update Apple platform tests
    // =========================================================================

    public function testUpdateApplePlatform(): void
    {
        $platform = $this->createApplePlatform(Id::unique(), 'Original Apple', 'com.example.original');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateApplePlatform($platformId, 'Updated Apple', 'com.example.updated');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($platformId, $updated['body']['$id']);
        $this->assertSame('Updated Apple', $updated['body']['name']);
        $this->assertSame('com.example.updated', $updated['body']['bundleIdentifier']);

        // Verify update persisted via GET
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Apple', $get['body']['name']);
        $this->assertSame('com.example.updated', $get['body']['bundleIdentifier']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateApplePlatformWithoutAuthentication(): void
    {
        $platform = $this->createApplePlatform(Id::unique(), 'Auth Update Apple', 'com.example.authupdate');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateApplePlatform($platformId, 'Updated', 'com.example.updated', false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateApplePlatformNotFound(): void
    {
        $updated = $this->updateApplePlatform('non-existent-id', 'New Name', 'com.example.new');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('platform_not_found', $updated['body']['type']);
    }

    public function testUpdateApplePlatformMethodUnsupported(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Web Platform', 'web.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateApplePlatform($platformId, 'Updated Name', 'com.example.updated');

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('platform_method_unsupported', $updated['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateApplePlatformMissingIdentifier(): void
    {
        $platform = $this->createApplePlatform(Id::unique(), 'Missing Id Apple', 'com.example.missingid');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateApplePlatform($platformId, 'Updated Name', null);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // Update Android platform tests
    // =========================================================================

    public function testUpdateAndroidPlatform(): void
    {
        $platform = $this->createAndroidPlatform(Id::unique(), 'Original Android', 'com.example.original');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateAndroidPlatform($platformId, 'Updated Android', 'com.example.updated');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($platformId, $updated['body']['$id']);
        $this->assertSame('Updated Android', $updated['body']['name']);
        $this->assertSame('com.example.updated', $updated['body']['applicationId']);

        // Verify update persisted via GET
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Android', $get['body']['name']);
        $this->assertSame('com.example.updated', $get['body']['applicationId']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testAndroidPlatformFingerprints(): void
    {
        $release = '14:6D:E9:83:C5:73:06:50:D8:EE:B9:95:2F:34:FC:64:16:A0:83:42:E6:1D:BE:A8:8A:04:96:B2:3F:CF:44:E5';
        $debug = \implode(':', \array_fill(0, 32, 'FA'));

        /**
         * Test for SUCCESS
         */
        $platform = $this->createAndroidPlatform(Id::unique(), 'Android', 'com.example.android', fingerprints: [\strtolower($release)]);
        $this->assertSame(201, $platform['headers']['status-code'], \json_encode($platform['body']));
        $this->assertSame([$release], $platform['body']['fingerprints']);
        $platformId = $platform['body']['$id'];

        // Omitting fingerprints keeps them
        $updated = $this->updateAndroidPlatform($platformId, 'Android', 'com.example.android');
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([$release], $updated['body']['fingerprints']);

        $updated = $this->updateAndroidPlatform($platformId, 'Android', 'com.example.android', fingerprints: [$release, $debug, $release]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([$release, $debug], $updated['body']['fingerprints']);

        $get = $this->getPlatform($platformId);
        $this->assertSame([$release, $debug], $get['body']['fingerprints']);

        // A map replaces the list too, null keeps it
        $updated = $this->updateAndroidPlatform($platformId, 'Android', 'com.example.android', fingerprints: ['key' => $debug]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([$debug], $updated['body']['fingerprints']);
        $updated = $this->client->call(Client::METHOD_PUT, '/project/platforms/android/' . $platformId, $this->buildHeaders(), [
            'name' => 'Android',
            'applicationId' => 'com.example.android',
            'fingerprints' => null,
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([$debug], $updated['body']['fingerprints']);

        $updated = $this->updateAndroidPlatform($platformId, 'Android', 'com.example.android', fingerprints: []);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame([], $updated['body']['fingerprints']);

        $platform = $this->createAndroidPlatform(Id::unique(), 'Mapped', 'com.example.mapped', fingerprints: ['key' => $release]);
        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame([$release], $platform['body']['fingerprints']);
        $this->deletePlatform($platform['body']['$id']);

        $platform = $this->createAndroidPlatform(Id::unique(), 'No fingerprints', 'com.example.plain');
        $this->assertSame(201, $platform['headers']['status-code']);
        $this->assertSame([], $platform['body']['fingerprints']);
        $this->deletePlatform($platform['body']['$id']);

        /**
         * Test for FAILURE
         */
        $invalid = [
            \str_replace(':', '', $release),
            \substr($release, 3),
            $release . ':00',
            \str_replace('14', 'G4', $release),
            \str_replace(':', '-', $release),
        ];
        foreach ($invalid as $fingerprint) {
            $response = $this->createAndroidPlatform(Id::unique(), 'Android', 'com.example.invalid', fingerprints: [$fingerprint]);
            $this->assertSame(400, $response['headers']['status-code'], $fingerprint);

            $response = $this->updateAndroidPlatform($platformId, 'Android', 'com.example.android', fingerprints: [$fingerprint]);
            $this->assertSame(400, $response['headers']['status-code'], $fingerprint);
        }

        $this->deletePlatform($platformId);
    }

    public function testUpdateAndroidPlatformWithoutAuthentication(): void
    {
        $platform = $this->createAndroidPlatform(Id::unique(), 'Auth Update Android', 'com.example.authupdate');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateAndroidPlatform($platformId, 'Updated', 'com.example.updated', false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateAndroidPlatformNotFound(): void
    {
        $updated = $this->updateAndroidPlatform('non-existent-id', 'New Name', 'com.example.new');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('platform_not_found', $updated['body']['type']);
    }

    public function testUpdateAndroidPlatformMethodUnsupported(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Web Platform', 'web.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateAndroidPlatform($platformId, 'Updated Name', 'com.example.updated');

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('platform_method_unsupported', $updated['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateAndroidPlatformMissingIdentifier(): void
    {
        $platform = $this->createAndroidPlatform(Id::unique(), 'Missing Id Android', 'com.example.missingid');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateAndroidPlatform($platformId, 'Updated Name', null);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // Update Windows platform tests
    // =========================================================================

    public function testUpdateWindowsPlatform(): void
    {
        $platform = $this->createWindowsPlatform(Id::unique(), 'Original Windows', 'com.example.original');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateWindowsPlatform($platformId, 'Updated Windows', 'com.example.updated');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($platformId, $updated['body']['$id']);
        $this->assertSame('Updated Windows', $updated['body']['name']);
        $this->assertSame('com.example.updated', $updated['body']['packageIdentifierName']);

        // Verify update persisted via GET
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Windows', $get['body']['name']);
        $this->assertSame('com.example.updated', $get['body']['packageIdentifierName']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateWindowsPlatformWithoutAuthentication(): void
    {
        $platform = $this->createWindowsPlatform(Id::unique(), 'Auth Update Windows', 'com.example.authupdate');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateWindowsPlatform($platformId, 'Updated', 'com.example.updated', false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateWindowsPlatformNotFound(): void
    {
        $updated = $this->updateWindowsPlatform('non-existent-id', 'New Name', 'com.example.new');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('platform_not_found', $updated['body']['type']);
    }

    public function testUpdateWindowsPlatformMethodUnsupported(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Web Platform', 'web.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateWindowsPlatform($platformId, 'Updated Name', 'com.example.updated');

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('platform_method_unsupported', $updated['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateWindowsPlatformMissingIdentifier(): void
    {
        $platform = $this->createWindowsPlatform(Id::unique(), 'Missing Id Windows', 'com.example.missingid');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateWindowsPlatform($platformId, 'Updated Name', null);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // Update Linux platform tests
    // =========================================================================

    public function testUpdateLinuxPlatform(): void
    {
        $platform = $this->createLinuxPlatform(Id::unique(), 'Original Linux', 'com.example.original');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateLinuxPlatform($platformId, 'Updated Linux', 'com.example.updated');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($platformId, $updated['body']['$id']);
        $this->assertSame('Updated Linux', $updated['body']['name']);
        $this->assertSame('com.example.updated', $updated['body']['packageName']);

        // Verify update persisted via GET
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Updated Linux', $get['body']['name']);
        $this->assertSame('com.example.updated', $get['body']['packageName']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateLinuxPlatformWithoutAuthentication(): void
    {
        $platform = $this->createLinuxPlatform(Id::unique(), 'Auth Update Linux', 'com.example.authupdate');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateLinuxPlatform($platformId, 'Updated', 'com.example.updated', false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateLinuxPlatformNotFound(): void
    {
        $updated = $this->updateLinuxPlatform('non-existent-id', 'New Name', 'com.example.new');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('platform_not_found', $updated['body']['type']);
    }

    public function testUpdateLinuxPlatformMethodUnsupported(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Web Platform', 'web.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateLinuxPlatform($platformId, 'Updated Name', 'com.example.updated');

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('platform_method_unsupported', $updated['body']['type']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testUpdateLinuxPlatformMissingIdentifier(): void
    {
        $platform = $this->createLinuxPlatform(Id::unique(), 'Missing Id Linux', 'com.example.missingid');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $updated = $this->updateLinuxPlatform($platformId, 'Updated Name', null);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // Get platform tests
    // =========================================================================

    #[Group('projectReads')]
    public function testGetWebPlatform(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Get Test Web', 'gettest.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $get = $this->getPlatform($platformId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertRustRead($get);
        $this->assertSame($platformId, $get['body']['$id']);
        $this->assertSame('Get Test Web', $get['body']['name']);
        $this->assertSame('web', $get['body']['type']);
        $this->assertSame('gettest.example.com', $get['body']['hostname']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testGetApplePlatform(): void
    {
        $platform = $this->createApplePlatform(Id::unique(), 'Get Test Apple', 'com.example.gettest');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $get = $this->getPlatform($platformId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platformId, $get['body']['$id']);
        $this->assertSame('Get Test Apple', $get['body']['name']);
        $this->assertSame('apple', $get['body']['type']);
        $this->assertSame('com.example.gettest', $get['body']['bundleIdentifier']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testGetAndroidPlatform(): void
    {
        $platform = $this->createAndroidPlatform(Id::unique(), 'Get Test Android', 'com.example.gettest');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $get = $this->getPlatform($platformId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platformId, $get['body']['$id']);
        $this->assertSame('Get Test Android', $get['body']['name']);
        $this->assertSame('android', $get['body']['type']);
        $this->assertSame('com.example.gettest', $get['body']['applicationId']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testGetWindowsPlatform(): void
    {
        $platform = $this->createWindowsPlatform(Id::unique(), 'Get Test Windows', 'com.example.gettest');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $get = $this->getPlatform($platformId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platformId, $get['body']['$id']);
        $this->assertSame('Get Test Windows', $get['body']['name']);
        $this->assertSame('windows', $get['body']['type']);
        $this->assertSame('com.example.gettest', $get['body']['packageIdentifierName']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testGetLinuxPlatform(): void
    {
        $platform = $this->createLinuxPlatform(Id::unique(), 'Get Test Linux', 'com.example.gettest');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $get = $this->getPlatform($platformId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($platformId, $get['body']['$id']);
        $this->assertSame('Get Test Linux', $get['body']['name']);
        $this->assertSame('linux', $get['body']['type']);
        $this->assertSame('com.example.gettest', $get['body']['packageName']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testGetPlatformNotFound(): void
    {
        $get = $this->getPlatform('non-existent-id');

        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('platform_not_found', $get['body']['type']);
    }

    public function testGetPlatformWithoutAuthentication(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Auth Get Web', 'authget.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->getPlatform($platformId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    // =========================================================================
    // List platforms tests
    // =========================================================================

    #[Group('projectReads')]
    public function testListPlatforms(): void
    {
        // Create one of each platform type
        $web = $this->createWebPlatform(Id::unique(), 'List Web', 'listweb.example.com');
        $this->assertSame(201, $web['headers']['status-code']);

        $apple = $this->createApplePlatform(Id::unique(), 'List Apple', 'com.example.listapple');
        $this->assertSame(201, $apple['headers']['status-code']);

        $android = $this->createAndroidPlatform(Id::unique(), 'List Android', 'com.example.listandroid');
        $this->assertSame(201, $android['headers']['status-code']);

        $windows = $this->createWindowsPlatform(Id::unique(), 'List Windows', 'com.example.listwindows');
        $this->assertSame(201, $windows['headers']['status-code']);

        $linux = $this->createLinuxPlatform(Id::unique(), 'List Linux', 'com.example.listlinux');
        $this->assertSame(201, $linux['headers']['status-code']);

        // List all
        $list = $this->listPlatforms(null, true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertRustRead($list);
        $this->assertGreaterThanOrEqual(5, $list['body']['total']);
        $this->assertGreaterThanOrEqual(5, \count($list['body']['platforms']));
        $this->assertIsArray($list['body']['platforms']);

        // Verify structure of returned platforms
        foreach ($list['body']['platforms'] as $platform) {
            $this->assertArrayHasKey('$id', $platform);
            $this->assertArrayHasKey('$createdAt', $platform);
            $this->assertArrayHasKey('$updatedAt', $platform);
            $this->assertArrayHasKey('name', $platform);
            $this->assertArrayHasKey('type', $platform);
        }

        // Cleanup
        $this->deletePlatform($web['body']['$id']);
        $this->deletePlatform($apple['body']['$id']);
        $this->deletePlatform($android['body']['$id']);
        $this->deletePlatform($windows['body']['$id']);
        $this->deletePlatform($linux['body']['$id']);
    }

    public function testListPlatformsWithLimit(): void
    {
        $platform1 = $this->createWebPlatform(Id::unique(), 'Limit Web 1', 'limit1.example.com');
        $this->assertSame(201, $platform1['headers']['status-code']);

        $platform2 = $this->createAndroidPlatform(Id::unique(), 'Limit Android 2', 'com.example.limit2');
        $this->assertSame(201, $platform2['headers']['status-code']);

        $list = $this->listPlatforms([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertCount(1, $list['body']['platforms']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);

        // Cleanup
        $this->deletePlatform($platform1['body']['$id']);
        $this->deletePlatform($platform2['body']['$id']);
    }

    public function testListPlatformsWithOffset(): void
    {
        $platform1 = $this->createWebPlatform(Id::unique(), 'Offset Web 1', 'offset1.example.com');
        $this->assertSame(201, $platform1['headers']['status-code']);

        $platform2 = $this->createAndroidPlatform(Id::unique(), 'Offset Android 2', 'com.example.offset2');
        $this->assertSame(201, $platform2['headers']['status-code']);

        $listAll = $this->listPlatforms(null, true);
        $this->assertSame(200, $listAll['headers']['status-code']);
        $totalAll = \count($listAll['body']['platforms']);

        $listOffset = $this->listPlatforms([
            Query::offset(1)->toString(),
        ], true);

        $this->assertSame(200, $listOffset['headers']['status-code']);
        $this->assertCount($totalAll - 1, $listOffset['body']['platforms']);
        $this->assertSame($listAll['body']['total'], $listOffset['body']['total']);

        // Cleanup
        $this->deletePlatform($platform1['body']['$id']);
        $this->deletePlatform($platform2['body']['$id']);
    }

    public function testListPlatformsWithoutTotal(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'No Total Web', 'nototal.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);

        $list = $this->listPlatforms(null, false);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['platforms']));

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testListPlatformsCursorPagination(): void
    {
        $platform1 = $this->createWebPlatform(Id::unique(), 'Cursor Web 1', 'cursor1.example.com');
        $this->assertSame(201, $platform1['headers']['status-code']);

        $platform2 = $this->createAndroidPlatform(Id::unique(), 'Cursor Android 2', 'com.example.cursor2');
        $this->assertSame(201, $platform2['headers']['status-code']);

        $page1 = $this->listPlatforms([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $page1['headers']['status-code']);
        $this->assertCount(1, $page1['body']['platforms']);
        $cursorId = $page1['body']['platforms'][0]['$id'];

        $page2 = $this->listPlatforms([
            Query::limit(1)->toString(),
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
        ], true);

        $this->assertSame(200, $page2['headers']['status-code']);
        $this->assertCount(1, $page2['body']['platforms']);
        $this->assertNotEquals($cursorId, $page2['body']['platforms'][0]['$id']);
        $this->assertSame($page1['body']['total'], $page2['body']['total']);

        // Cleanup
        $this->deletePlatform($platform1['body']['$id']);
        $this->deletePlatform($platform2['body']['$id']);
    }

    public function testListPlatformsWithoutAuthentication(): void
    {
        $response = $this->listPlatforms(null, null, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testListPlatformsInvalidCursor(): void
    {
        $list = $this->listPlatforms([
            Query::cursorAfter(new Document(['$id' => 'non-existent-id']))->toString(),
        ], true);

        $this->assertSame(400, $list['headers']['status-code']);
    }

    public function testListPlatformsFilterByType(): void
    {
        $web = $this->createWebPlatform(Id::unique(), 'Filter Web', 'filter.example.com');
        $this->assertSame(201, $web['headers']['status-code']);

        $android = $this->createAndroidPlatform(Id::unique(), 'Filter Android', 'com.example.filter');
        $this->assertSame(201, $android['headers']['status-code']);

        // Filter by web type
        $list = $this->listPlatforms([
            Query::equal('type', ['web'])->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        foreach ($list['body']['platforms'] as $platform) {
            $this->assertSame('web', $platform['type']);
        }

        // Filter by android type
        $list = $this->listPlatforms([
            Query::equal('type', ['android'])->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        foreach ($list['body']['platforms'] as $platform) {
            $this->assertSame('android', $platform['type']);
        }

        // Cleanup
        $this->deletePlatform($web['body']['$id']);
        $this->deletePlatform($android['body']['$id']);

        // The field has no fulltext index.
        $list = $this->listPlatforms([Query::search('type', 'web')->toString()], true);
        $this->assertSame(400, $list['headers']['status-code']);
        $this->assertSame('general_query_invalid', $list['body']['type']);
    }

    public function testListPlatformsFilterByName(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'UniqueFilterName', 'filtername.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);

        $list = $this->listPlatforms([
            Query::equal('name', ['UniqueFilterName'])->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(1, $list['body']['total']);
        $this->assertCount(1, $list['body']['platforms']);
        $this->assertSame($platform['body']['$id'], $list['body']['platforms'][0]['$id']);

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testListPlatformsFilterByHostname(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Hostname Filter', 'uniquehostname.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);

        $list = $this->listPlatforms([
            Query::equal('hostname', ['uniquehostname.example.com'])->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $this->assertSame('uniquehostname.example.com', $list['body']['platforms'][0]['hostname']);

        // Cleanup
        $this->deletePlatform($platform['body']['$id']);
    }

    public function testListPlatformsFilterByIdentifier(): void
    {
        $platforms = [
            'bundleIdentifier' => $this->createApplePlatform(Id::unique(), 'Identifier Apple', 'com.example.identifierapple'),
            'applicationId' => $this->createAndroidPlatform(Id::unique(), 'Identifier Android', 'com.example.identifierandroid'),
            'packageIdentifierName' => $this->createWindowsPlatform(Id::unique(), 'Identifier Windows', 'com.example.identifierwindows'),
            'packageName' => $this->createLinuxPlatform(Id::unique(), 'Identifier Linux', 'com.example.identifierlinux'),
        ];

        foreach ($platforms as $attribute => $platform) {
            $this->assertSame(201, $platform['headers']['status-code']);

            $filter = Query::equal($attribute, [$platform['body'][$attribute]]);
            $nested = Query::or([$filter, Query::equal('name', ['No such platform'])]);

            foreach ([$filter, $nested] as $query) {
                $list = $this->listPlatforms([$query->toString()], true);

                $this->assertSame(200, $list['headers']['status-code']);
                $this->assertSame(1, $list['body']['total']);
                $this->assertSame($platform['body'], $list['body']['platforms'][0]);
            }
        }

        // Cleanup
        foreach ($platforms as $platform) {
            $this->deletePlatform($platform['body']['$id']);
        }
    }

    #[Group('projectReads')]
    public function testProjectPaths(): void
    {
        $projectId = $this->getProject()['$id'];
        $this->ensureSMTPEnabled();

        $platform = $this->createWebPlatform(Id::unique(), 'Old path', 'old-path.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $client = $this->client;
        $this->client = $this->clientWithoutHandover();

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        // The path names the project, the console names itself.
        $oldHeaders = $this->getSide() === 'console' ? \array_merge($headers, ['x-appwrite-project' => 'console']) : $headers;
        $oldPath = '/projects/' . $projectId;

        $subject = 'Gateway ' . \uniqid();
        if (Client::usesRustGateway()) {
            $this->assertSame(200, $this->updatePrefs(['path' => 'seed'])['headers']['status-code']);
            $seed = $this->updateEmailTemplate('invitation', 'en', $subject, 'Gateway message');
            $this->assertSame(200, $seed['headers']['status-code']);
        }

        foreach (['/project/prefs', '/project/policies', '/project/policies/password-history', '/project/templates/email'] as $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, $headers);
            $this->assertSame(200, $response['headers']['status-code'], $path);
            if (Client::usesRustGateway() && $path === '/project/prefs') {
                $this->assertRustRead($response);
                $this->assertSame('seed', $response['body']['path']);
            }
            if (Client::usesRustGateway() && $path === '/project/templates/email') {
                $this->assertRustRead($response);
                $templates = \array_filter(
                    $response['body']['templates'],
                    static fn (array $template): bool => $template['templateId'] === 'invitation' && $template['locale'] === 'en'
                );
                $this->assertContains($subject, \array_column($templates, 'subject'));
            }
        }

        $response = $this->updatePrefs(['path' => 'current']);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $oldPath . '/platforms', $oldHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertContains($platformId, \array_column($response['body']['platforms'], '$id'));

        $response = $this->client->call(Client::METHOD_GET, $oldPath . '/platforms/' . $platformId, $oldHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($platformId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_PATCH, $oldPath . '/templates/email/otpSession/pt-br', $oldHeaders, [
            'subject' => 'Old path subject',
            'message' => 'Old path body',
        ]);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, $oldPath . '/templates/email/otpSession/pt-br', $oldHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Old path subject', $response['body']['subject']);
        $this->assertSame('Old path subject', $this->getEmailTemplate('otpSession', 'pt-br')['body']['subject']);

        $profiles = $oldPath . '/videos/profiles';
        $profile = $this->client->call(Client::METHOD_POST, $profiles, $oldHeaders, [
            'profileId' => Id::unique(),
            'name' => 'Old path',
            'videoBitRate' => 1000000,
            'audioBitRate' => 64000,
            'width' => 640,
            'height' => 360,
        ]);
        $this->assertSame(201, $profile['headers']['status-code']);
        $profileId = $profile['body']['$id'];

        // The project's own path finds what the old path wrote.
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/profiles/' . $profileId, $headers);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertRustRead($response);
        $this->assertSame($profileId, $response['body']['$id']);

        $response = $this->client->call(Client::METHOD_GET, $profiles, $oldHeaders);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertContains($profileId, \array_column($response['body']['profiles'], '$id'));

        $response = $this->client->call(Client::METHOD_PATCH, $profiles . '/' . $profileId, $oldHeaders, ['name' => 'Old path updated']);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Old path updated', $response['body']['name']);

        $response = $this->client->call(Client::METHOD_DELETE, $profiles . '/' . $profileId, $oldHeaders);
        $this->assertSame(204, $response['headers']['status-code']);

        // Cleanup
        $this->client = $client;
        $this->deletePlatform($platformId);
    }

    public function testWebPlatformBlankHostname(): void
    {
        $response = $this->createWebPlatform(Id::unique(), 'Blank hostname', ' ');
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_bad_request', $response['body']['type']);

        $platform = $this->createWebPlatform(Id::unique(), 'Blank hostname', 'blank.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->updateWebPlatform($platformId, 'Blank hostname', ' ');
        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_bad_request', $response['body']['type']);
        $this->assertSame('blank.example.com', $this->getPlatform($platformId)['body']['hostname']);

        $this->deletePlatform($platformId);
    }

    public function testPlatformRoutes(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $client = $this->clientWithoutHandover();

        foreach ([
            'web' => ['hostname' => 'routes.example.com'],
            'apple' => ['bundleIdentifier' => 'com.example.routes'],
            'android' => ['applicationId' => 'com.example.routes'],
            'windows' => ['packageIdentifierName' => 'com.example.routes'],
            'linux' => ['packageName' => 'com.example.routes'],
        ] as $type => $identifier) {
            $created = $client->call(Client::METHOD_POST, '/project/platforms/' . $type, $headers, [
                'platformId' => Id::unique(),
                'name' => 'Routes',
            ] + $identifier);
            $this->assertSame(201, $created['headers']['status-code'], $type);
            $platformId = $created['body']['$id'];

            $updated = $client->call(Client::METHOD_PUT, '/project/platforms/' . $type . '/' . $platformId, $headers, [
                'name' => 'Routes updated',
            ] + $identifier);
            $this->assertSame(200, $updated['headers']['status-code'], $type);
            $this->assertSame('Routes updated', $updated['body']['name'], $type);

            $deleted = $client->call(Client::METHOD_DELETE, '/project/platforms/' . $platformId, $headers);
            $this->assertSame(204, $deleted['headers']['status-code'], $type);

            $unnamed = $client->call(Client::METHOD_POST, '/project/platforms/' . $type, $headers, ['platformId' => Id::unique()] + $identifier);
            $this->assertSame(400, $unnamed['headers']['status-code'], $type);
            $this->assertSame('general_argument_invalid', $unnamed['body']['type'], $type);

            $missing = $client->call(Client::METHOD_PUT, '/project/platforms/' . $type . '/' . $platformId, $headers, ['name' => 'Routes'] + $identifier);
            $this->assertSame(404, $missing['headers']['status-code'], $type);
            $this->assertSame('platform_not_found', $missing['body']['type'], $type);

            $missing = $client->call(Client::METHOD_DELETE, '/project/platforms/' . $platformId, $headers);
            $this->assertSame(404, $missing['headers']['status-code'], $type);
            $this->assertSame('platform_not_found', $missing['body']['type'], $type);
        }

        // The path names the project, the console names itself.
        $oldHeaders = $this->getSide() === 'console' ? \array_merge($headers, ['x-appwrite-project' => 'console']) : $headers;
        $oldPath = '/projects/' . $this->getProject()['$id'] . '/platforms';

        $created = $client->call(Client::METHOD_POST, $oldPath, $oldHeaders, [
            'platformId' => Id::unique(),
            'name' => 'Old path',
            'hostname' => 'old-routes.example.com',
        ]);
        $this->assertSame(201, $created['headers']['status-code']);
        $platformId = $created['body']['$id'];

        $updated = $client->call(Client::METHOD_PUT, $oldPath . '/' . $platformId, $oldHeaders, [
            'name' => 'Old path updated',
            'hostname' => 'old-routes.example.com',
        ]);
        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Old path updated', $this->getPlatform($platformId)['body']['name']);

        $deleted = $client->call(Client::METHOD_DELETE, $oldPath . '/' . $platformId, $oldHeaders);
        $this->assertSame(204, $deleted['headers']['status-code']);
        $this->assertSame(404, $this->getPlatform($platformId)['headers']['status-code']);

        $unnamed = $client->call(Client::METHOD_POST, $oldPath, $oldHeaders, [
            'platformId' => Id::unique(),
            'hostname' => 'old-routes.example.com',
        ]);
        $this->assertSame(400, $unnamed['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $unnamed['body']['type']);

        $missing = $client->call(Client::METHOD_PUT, $oldPath . '/' . $platformId, $oldHeaders, [
            'name' => 'Old path',
            'hostname' => 'old-routes.example.com',
        ]);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('platform_not_found', $missing['body']['type']);

        $missing = $client->call(Client::METHOD_DELETE, $oldPath . '/' . $platformId, $oldHeaders);
        $this->assertSame(404, $missing['headers']['status-code']);
        $this->assertSame('platform_not_found', $missing['body']['type']);
    }

    #[Group('projectReads')]
    public function testSettingsRoutes(): void
    {
        $guestHeaders = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $headers = \array_merge($guestHeaders, $this->getHeaders());
        $client = $this->clientWithoutHandover();

        foreach ([
            [Client::METHOD_GET, '/project', []],
            [Client::METHOD_PUT, '/project/labels', ['labels' => []]],
            [Client::METHOD_PATCH, '/project/protocols/graphql', ['enabled' => true]],
            [Client::METHOD_PATCH, '/project/services/avatars', ['enabled' => true]],
            [Client::METHOD_PATCH, '/project/auth-methods/anonymous', ['enabled' => true]],
        ] as [$method, $path, $params]) {
            $response = $client->call($method, $path, $headers, $params);
            $this->assertSame(200, $response['headers']['status-code'], $path);
            if ($method === Client::METHOD_GET) {
                $this->assertRustRead($response);
            }
            $this->assertSame($this->getProject()['$id'], $response['body']['$id'], $path);

            $guest = $client->call($method, $path, $guestHeaders, $params);
            $this->assertSame(401, $guest['headers']['status-code'], $path);
            $this->assertSame('general_unauthorized_scope', $guest['body']['type'], $path);
        }

        foreach ([
            [Client::METHOD_PUT, '/project/labels', ['labels' => ['not-valid']]],
            [Client::METHOD_PATCH, '/project/protocols/unknown', ['enabled' => true]],
            [Client::METHOD_PATCH, '/project/services/unknown', ['enabled' => true]],
            [Client::METHOD_PATCH, '/project/auth-methods/unknown', ['enabled' => true]],
        ] as [$method, $path, $params]) {
            $invalid = $client->call($method, $path, $headers, $params);
            $this->assertSame(400, $invalid['headers']['status-code'], $path);
            $this->assertSame('general_argument_invalid', $invalid['body']['type'], $path);
        }
    }

    /**
     * An edition's plan may not offer every email policy.
     *
     * @param array<string, mixed> $response
     */
    private function isRefusedByPlan(array $response): bool
    {
        $message = $response['body']['message'] ?? '';

        return $response['headers']['status-code'] === 401
            && \str_starts_with($message, 'Your plan does not support ')
            && \str_ends_with($message, ' email validation.');
    }

    public function testPolicyRoutes(): void
    {
        // The changed policies must not reach the other tests.
        $shared = self::$project;
        self::$project = $this->getProject(true);

        try {
            $headers = \array_merge([
                'host' => (string) \parse_url($this->endpoint, PHP_URL_HOST),
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
            $client = $this->clientWithoutHandover();

            $stored = function () use ($client, $headers): array {
                $list = $client->call(Client::METHOD_GET, '/project/policies', $headers);
                $this->assertSame(200, $list['headers']['status-code']);

                return \array_column($list['body']['policies'], null, '$id');
            };
            $expected = $stored();
            $guest = \array_intersect_key($headers, ['host' => true, 'content-type' => true, 'x-appwrite-project' => true]);

            // Values unlike the defaults.
            $changes = [
                'account-devices' => ['enabled' => false],
                'deny-aliased-email' => ['enabled' => true],
                'deny-corporate-email' => ['enabled' => true],
                'deny-disposable-email' => ['enabled' => true],
                'deny-free-email' => ['enabled' => true],
                'deny-realtime-guests' => ['enabled' => true],
                'membership-privacy' => ['userName' => !$expected['membership-privacy']['userName']],
                'mfa-factors' => ['totp' => false],
                'passkey' => ['rpId' => 'example.com'],
                'password-dictionary' => ['enabled' => true, 'denyList' => ['blocked']],
                'password-history' => ['total' => 5],
                'password-personal-data' => ['enabled' => true, 'denyList' => ['blocked']],
                'password-pwned' => ['enabled' => true, 'sessions' => true, 'users' => true],
                'password-rotation' => ['enabled' => true, 'maxAge' => 2592000],
                'password-strength' => ['min' => 12],
                'session-alert' => ['enabled' => true],
                'session-duration' => ['duration' => 3600],
                'session-invalidation' => ['enabled' => false],
                'session-limit' => ['total' => 5],
                'user-limit' => ['total' => 100],
            ];
            // An edition may have more policies.
            $this->assertSame([], \array_diff(\array_keys($changes), \array_keys($expected)));

            foreach ($changes as $policy => $params) {
                $this->assertNotSame($params, \array_intersect_key($expected[$policy], $params), $policy);

                $response = $client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $guest, $params);
                $this->assertSame(401, $response['headers']['status-code'], $policy);
                $response = $client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $headers, [\array_key_first($params) => 'not valid']);
                $this->assertSame(400, $response['headers']['status-code'], $policy);
                $this->assertSame($expected, $stored(), $policy . ' after refused requests');

                $response = $client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $headers, $params);
                if ($this->isRefusedByPlan($response)) {
                    $this->assertSame($expected, $stored(), $policy . ' refused by the plan');
                    continue;
                }
                $this->assertSame(200, $response['headers']['status-code'], $policy);
                // This one answers with the policy, the others with the project.
                $this->assertSame($policy === 'password-strength' ? $policy : $this->getProject()['$id'], $response['body']['$id'], $policy);

                // Only this policy changed.
                $current = $stored();
                $this->assertSame($params, \array_intersect_key($current[$policy], $params), $policy);
                $expected[$policy] = $current[$policy];
                $this->assertSame($expected, $current, $policy);
            }

            // PHP reads the same from what this API stored.
            $php = (new Client())->setEndpoint('http://appwrite/v1');
            $reference = $php->call(Client::METHOD_GET, '/project/policies', $headers, [], false);
            $actual = $client->call(Client::METHOD_GET, '/project/policies', $headers, [], false);
            $this->assertSame(200, $reference['headers']['status-code']);
            $this->assertSame($reference['body'], $actual['body']);
        } finally {
            self::$project = $shared;
        }
    }

    public function testOldPolicyPaths(): void
    {
        // The changed policies must not reach the other tests.
        $shared = self::$project;
        self::$project = $this->getProject(true);

        try {
            $headers = \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders());
            // The path names the project, the console names itself.
            $oldHeaders = $this->getSide() === 'console' ? \array_merge($headers, ['x-appwrite-project' => 'console']) : $headers;
            $oldPath = '/projects/' . $this->getProject()['$id'] . '/auth/';
            $client = $this->clientWithoutHandover();

            foreach ([
                [$oldPath . 'account-devices', $oldHeaders, 'account-devices', ['enabled' => false]],
                [$oldPath . 'duration', $oldHeaders, 'session-duration', ['duration' => 3600]],
                [$oldPath . 'limit', $oldHeaders, 'user-limit', ['total' => 100]],
                [$oldPath . 'max-sessions', $oldHeaders, 'session-limit', ['total' => 5]],
                [$oldPath . 'memberships-privacy', $oldHeaders, 'membership-privacy', ['userId' => false, 'userEmail' => true]],
                [$oldPath . 'password-dictionary', $oldHeaders, 'password-dictionary', ['enabled' => true]],
                [$oldPath . 'password-history', $oldHeaders, 'password-history', ['total' => 5]],
                [$oldPath . 'personal-data', $oldHeaders, 'password-personal-data', ['enabled' => true]],
                [$oldPath . 'session-alerts', $oldHeaders, 'session-alert', ['enabled' => true]],
                [$oldPath . 'session-invalidation', $oldHeaders, 'session-invalidation', ['enabled' => false]],
                ['/project/auth/canonical-emails', $headers, 'deny-aliased-email', ['enabled' => true]],
                ['/project/policies/deny-canonical-email', $headers, 'deny-aliased-email', ['enabled' => false]],
                ['/project/auth/corporate-emails', $headers, 'deny-corporate-email', ['enabled' => true]],
                ['/project/auth/disposable-emails', $headers, 'deny-disposable-email', ['enabled' => true]],
                ['/project/auth/free-emails', $headers, 'deny-free-email', ['enabled' => true]],
            ] as [$path, $sent, $policy, $params]) {
                $response = $client->call(Client::METHOD_PATCH, $path, $sent, $params);
                if ($this->isRefusedByPlan($response)) {
                    continue;
                }
                $this->assertSame(200, $response['headers']['status-code'], $path);

                $stored = $client->call(Client::METHOD_GET, '/project/policies/' . $policy, $headers);
                $this->assertSame(200, $stored['headers']['status-code'], $path);
                $this->assertSame($params, \array_intersect_key($stored['body'], $params), $path);
            }

            // An auth method's old path sits beside them, for every method.
            foreach (self::$authMethods as $methodId) {
                foreach ([['/project/auth-methods/', $headers, false], [$oldPath, $oldHeaders, true]] as [$path, $sent, $enabled]) {
                    $response = $client->call(Client::METHOD_PATCH, $path . $methodId, $sent, ['enabled' => $enabled]);
                    $this->assertSame(200, $response['headers']['status-code'], $path . $methodId);

                    $stored = $client->call(Client::METHOD_GET, '/project', $headers);
                    $this->assertSame(200, $stored['headers']['status-code'], $path . $methodId);
                    foreach (self::$authMethods as $other) {
                        $this->assertSame($other !== $methodId || $enabled, $this->switches($stored, 'authMethods')[$other], $path . $methodId . ' ' . $other);
                    }
                }
            }
        } finally {
            self::$project = $shared;
        }
    }

    public function testSwitchesAreStoredOneByOne(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        // The path names the project, the console names itself.
        $oldHeaders = $this->getSide() === 'console' ? \array_merge($headers, ['x-appwrite-project' => 'console']) : $headers;
        $oldPath = '/projects/' . $this->getProject()['$id'];
        $client = $this->clientWithoutHandover();

        foreach ([
            ['protocols', 'protocolId', 'graphql', 'websocket', $oldPath . '/api'],
            ['services', 'serviceId', 'avatars', 'teams', $oldPath . '/service'],
        ] as [$map, $param, $id, $other, $oldAddress]) {
            $path = '/project/' . $map . '/';

            foreach ([
                [$path . $id, $headers, $id, false, [$id => false, $other => true]],
                [$path . $other . '/status', $headers, $other, false, [$id => false, $other => false]],
                [$path . $id, $headers, $id, true, [$id => true, $other => false]],
                [$oldAddress, $oldHeaders, $other, true, [$id => true, $other => true]],
            ] as [$address, $sent, $changed, $enabled, $expected]) {
                $params = $address === $oldAddress ? [$param => $changed, 'enabled' => $enabled] : ['enabled' => $enabled];
                $response = $client->call(Client::METHOD_PATCH, $address, $sent, $params);
                $this->assertSame(200, $response['headers']['status-code'], $address);

                $stored = $client->call(Client::METHOD_GET, '/project', $headers);
                $this->assertSame(200, $stored['headers']['status-code']);
                foreach ([$response, $stored] as $answer) {
                    $switches = $this->switches($answer, $map);
                    $this->assertSame($expected, [$id => $switches[$id], $other => $switches[$other]], $address);
                }
            }
        }

        $old = $client->call(Client::METHOD_GET, $oldPath, $oldHeaders);
        $this->assertSame(200, $old['headers']['status-code']);
        $this->assertSame($this->getProject()['$id'], $old['body']['$id']);
    }

    public function testProjectIsTheSameFromBothApis(): void
    {
        $headers = \array_merge([
            'host' => (string) \parse_url($this->endpoint, PHP_URL_HOST),
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $php = (new Client())->setEndpoint('http://appwrite/v1');
        $client = $this->clientWithoutHandover();

        // Values unlike the defaults.
        $this->assertSame(200, $this->updateLabels(['one', 'two'])['headers']['status-code']);
        $this->assertSame(200, $this->updateProtocolStatus('websocket', false)['headers']['status-code']);
        $this->assertSame(200, $this->updateServiceStatus('avatars', false)['headers']['status-code']);

        foreach (['current', '2.2.0'] as $format) {
            $sent = $format === 'current' ? $headers : \array_merge($headers, ['x-appwrite-response-format' => $format]);
            // Compared before decoding: the order of the fields and `{}` count too.
            $expected = $php->call(Client::METHOD_GET, '/project', $sent, [], false);
            $actual = $client->call(Client::METHOD_GET, '/project', $sent, [], false);
            $this->assertSame(200, $expected['headers']['status-code'], $format);
            $this->assertSame(200, $actual['headers']['status-code'], $format);
            $this->assertSame($expected['body'], $actual['body'], $format);
        }

        $this->updateLabels([]);
        $this->updateProtocolStatus('websocket', true);
        $this->updateServiceStatus('avatars', true);
    }

    public function testSecretRoutes(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        // A project key cannot create a stored key, a console session can.
        $console = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ];
        $client = $this->clientWithoutHandover();
        $php = (new Client())->setEndpoint('http://appwrite/v1');

        $key = ['name' => 'Routes', 'scopes' => ['users.read']];
        $newKey = ['name' => 'Routes updated', 'scopes' => ['users.read', 'users.write'], 'description' => 'Changed.'];
        foreach ([
            ['/project/keys', 'keys', '$id', ['keyId' => Id::unique()] + $key, $newKey, ['scopes' => ['not.a.scope']], Id::unique()],
            ['/projects/' . $projectId . '/keys', 'keys', '$id', ['keyId' => Id::unique()] + $key, $newKey, ['scopes' => ['not.a.scope']], Id::unique()],
            ['/project/variables', 'variables', '$id', ['variableId' => Id::unique(), 'key' => 'ROUTES', 'value' => 'first', 'secret' => false], ['key' => 'ROUTES', 'value' => 'second'], ['key' => '1ROUTES'], Id::unique()],
            ['/project/mock-phones', 'mockNumbers', 'number', ['number' => $this->uniquePhoneNumber(), 'otp' => '123456'], ['otp' => '654321'], ['otp' => '12345'], $this->uniquePhoneNumber()],
        ] as [$path, $list, $idAttribute, $create, $update, $invalid, $missingId]) {
            $creator = $list === 'keys' ? $console : $headers;
            $caller = $headers;
            // An old path names the project, the console names itself.
            if (\str_starts_with($path, '/projects/')) {
                $creator['x-appwrite-project'] = 'console';
                $caller['x-appwrite-project'] = $this->getSide() === 'console' ? 'console' : $projectId;
            }
            $guest = \array_intersect_key($caller, ['content-type' => true, 'x-appwrite-project' => true]);

            $refused = $client->call(Client::METHOD_POST, $path, $guest, $create);
            $this->assertSame(401, $refused['headers']['status-code'], $path);
            $refused = $client->call(Client::METHOD_POST, $path, $creator, $invalid + $create);
            $this->assertSame(400, $refused['headers']['status-code'], $path);
            $created = $client->call(Client::METHOD_POST, $path, $creator, $create);
            $this->assertSame(201, $created['headers']['status-code'], $path);
            $duplicate = $client->call(Client::METHOD_POST, $path, $creator, $create);
            $this->assertSame(409, $duplicate['headers']['status-code'], $path);

            $id = $created['body'][$idAttribute];
            $one = $path . '/' . \urlencode($id);
            $missing = $path . '/' . \urlencode($missingId);
            $read = $client->call(Client::METHOD_GET, $one, $caller);
            $this->assertSame(200, $read['headers']['status-code'], $path);

            foreach ([[Client::METHOD_GET, $path, []], [Client::METHOD_GET, $one, []], [Client::METHOD_PUT, $one, $update], [Client::METHOD_DELETE, $one, []]] as [$method, $address, $params]) {
                $refused = $client->call($method, $address, $guest, $params);
                $this->assertSame(401, $refused['headers']['status-code'], $method . ' ' . $path);
            }
            foreach ([[Client::METHOD_GET, []], [Client::METHOD_PUT, $update], [Client::METHOD_DELETE, []]] as [$method, $params]) {
                $refused = $client->call($method, $missing, $caller, $params);
                $this->assertSame(404, $refused['headers']['status-code'], $method . ' ' . $path);
            }
            $refused = $client->call(Client::METHOD_PUT, $one, $caller, $invalid + $update);
            $this->assertSame(400, $refused['headers']['status-code'], $path);
            $unchanged = $client->call(Client::METHOD_GET, $one, $caller);
            $this->assertTrue($read['body'] === $unchanged['body'], $path . ' after refused requests');

            $updated = $client->call(Client::METHOD_PUT, $one, $caller, $update);
            $this->assertSame(200, $updated['headers']['status-code'], $path);
            $read = $client->call(Client::METHOD_GET, $one, $caller);
            $this->assertSame($update, \array_intersect_key(\array_replace($update, $read['body']), $update), $path);

            // PHP reads the same from what this API stored, in the old formats too.
            foreach (['current', '1.9.1', '1.6.0', '1.3.0'] as $format) {
                $sent = $format === 'current' ? $caller : \array_merge($caller, ['x-appwrite-response-format' => $format]);
                foreach ([$one, $path] as $address) {
                    $reference = $php->call(Client::METHOD_GET, $address, $sent, [], false);
                    $actual = $client->call(Client::METHOD_GET, $address, $sent, [], false);
                    $this->assertSame(200, $reference['headers']['status-code'], $path);
                    $this->assertSame(200, $actual['headers']['status-code'], $path);
                    $this->assertTrue($reference['body'] === $actual['body'], $path . ' in format ' . $format);
                }
            }

            $deleted = $client->call(Client::METHOD_DELETE, $one, $caller);
            $this->assertSame(204, $deleted['headers']['status-code'], $path);
            $all = $client->call(Client::METHOD_GET, $path, $caller);
            $this->assertSame(200, $all['headers']['status-code'], $path);
            $this->assertNotContains($id, \array_column($all['body'][$list], $idAttribute), $path);
        }

        foreach (['/project/keys/ephemeral', '/projects/' . $projectId . '/jwts'] as $path) {
            $caller = $headers;
            if ($this->getSide() === 'console' && $path !== '/project/keys/ephemeral') {
                $caller['x-appwrite-project'] = 'console';
            }
            $guest = \array_intersect_key($caller, ['content-type' => true, 'x-appwrite-project' => true]);
            $params = ['scopes' => ['project.read'], 'duration' => 900];

            $refused = $client->call(Client::METHOD_POST, $path, $guest, $params);
            $this->assertSame(401, $refused['headers']['status-code'], $path);
            $refused = $client->call(Client::METHOD_POST, $path, $caller, ['duration' => 3601] + $params);
            $this->assertSame(400, $refused['headers']['status-code'], $path);
            $ephemeral = $client->call(Client::METHOD_POST, $path, $caller, $params);
            $this->assertSame(201, $ephemeral['headers']['status-code'], $path);

            // PHP accepts the key, for its own scope only.
            $holder = [
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'x-appwrite-key' => $ephemeral['body']['secret'],
            ];
            $this->assertSame(200, $php->call(Client::METHOD_GET, '/project/variables', $holder)['headers']['status-code'], $path);
            $this->assertSame(401, $php->call(Client::METHOD_GET, '/project/keys', $holder)['headers']['status-code'], $path);
        }

        // The old address that stores the whole list is for the console only
        $path = '/projects/' . $projectId . '/auth/mock-numbers';
        $caller = \array_diff_key(['x-appwrite-project' => 'console'] + $console, ['x-appwrite-mode' => true]);
        $phone = ['phone' => $this->uniquePhoneNumber(), 'otp' => '123456'];
        $other = ['phone' => $this->uniquePhoneNumber(), 'otp' => '654321'];
        $stored = $php->call(Client::METHOD_GET, '/project/mock-phones', $headers)['body']['mockNumbers'];

        $guest = \array_intersect_key($caller, ['content-type' => true, 'x-appwrite-project' => true]);
        foreach ([
            [401, $path, $guest, ['numbers' => [$phone]]],
            [401, $path, $headers, ['numbers' => [$phone]]],
            [400, $path, $caller, []],
            [400, $path, $caller, ['numbers' => $phone]],
            [400, $path, $caller, ['numbers' => [['otp' => '12345'] + $phone]]],
            [400, $path, $caller, ['numbers' => [['otp' => 123456] + $phone]]],
            [400, $path, $caller, ['numbers' => [['phone' => '1655234'] + $phone]]],
            [400, $path, $caller, ['numbers' => \array_fill(0, 11, $phone)]],
            [400, $path, $caller, ['numbers' => [$phone, ['otp' => '654321'] + $phone]]],
            [401, '/projects/' . Id::unique() . '/auth/mock-numbers', $caller, ['numbers' => [$phone]]],
        ] as $case => [$status, $address, $sent, $params]) {
            $reference = $php->call(Client::METHOD_PATCH, $address, $sent, $params);
            $refused = $client->call(Client::METHOD_PATCH, $address, $sent, $params);
            $this->assertSame($status, $reference['headers']['status-code'], $path . ' case ' . $case);
            $this->assertSame($status, $refused['headers']['status-code'], $path . ' case ' . $case);
            $this->assertSame($reference['body']['type'], $refused['body']['type'], $path . ' case ' . $case);
            if ($status === 400) {
                $this->assertSame($reference['body']['message'], $refused['body']['message'], $path . ' case ' . $case);
            }
        }
        $this->assertSame($stored, $php->call(Client::METHOD_GET, '/project/mock-phones', $headers)['body']['mockNumbers']);

        foreach ([[$phone, $other], [$other], []] as $numbers) {
            $reference = $php->call(Client::METHOD_PATCH, $path, $caller, ['numbers' => $numbers]);
            $fromPhp = $php->call(Client::METHOD_GET, '/project/mock-phones', $headers);
            $php->call(Client::METHOD_PATCH, $path, $caller, ['numbers' => [['otp' => '111111'] + $phone]]);

            $updated = $client->call(Client::METHOD_PATCH, $path, $caller, ['numbers' => $numbers]);
            $this->assertSame(200, $reference['headers']['status-code'], $path);
            $this->assertSame(200, $updated['headers']['status-code'], $path);
            unset($reference['body']['$updatedAt'], $updated['body']['$updatedAt']);
            $this->assertSame($reference['body'], $updated['body'], $path);
            $listed = $client->call(Client::METHOD_GET, '/project/mock-phones', $headers);
            $this->assertSame(\array_column($numbers, 'phone'), \array_column($listed['body']['mockNumbers'], 'number'), $path);
            $this->assertSame($fromPhp['body'], $listed['body'], $path);
        }
    }

    // =========================================================================
    // Delete platform tests
    // =========================================================================

    public function testDeletePlatform(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Delete Web', 'delete.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        // Verify it exists
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Delete
        $delete = $this->deletePlatform($platformId);
        $this->assertSame(204, $delete['headers']['status-code']);
        $this->assertEmpty($delete['body']);

        // Verify it no longer exists
        $get = $this->getPlatform($platformId);
        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('platform_not_found', $get['body']['type']);
    }

    public function testDeletePlatformNotFound(): void
    {
        $delete = $this->deletePlatform('non-existent-id');

        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('platform_not_found', $delete['body']['type']);
    }

    public function testDeletePlatformWithoutAuthentication(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Delete Auth Web', 'deleteauth.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $response = $this->deletePlatform($platformId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Verify it still exists
        $get = $this->getPlatform($platformId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Cleanup
        $this->deletePlatform($platformId);
    }

    public function testDeletePlatformRemovedFromList(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Delete List Web', 'deletelist.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $listBefore = $this->listPlatforms(null, true);
        $this->assertSame(200, $listBefore['headers']['status-code']);
        $countBefore = $listBefore['body']['total'];

        $delete = $this->deletePlatform($platformId);
        $this->assertSame(204, $delete['headers']['status-code']);

        $listAfter = $this->listPlatforms(null, true);
        $this->assertSame(200, $listAfter['headers']['status-code']);
        $this->assertSame($countBefore - 1, $listAfter['body']['total']);

        $ids = \array_column($listAfter['body']['platforms'], '$id');
        $this->assertNotContains($platformId, $ids);
    }

    public function testDeletePlatformDoubleDelete(): void
    {
        $platform = $this->createWebPlatform(Id::unique(), 'Double Delete Web', 'doubledelete.example.com');
        $this->assertSame(201, $platform['headers']['status-code']);
        $platformId = $platform['body']['$id'];

        $delete = $this->deletePlatform($platformId);
        $this->assertSame(204, $delete['headers']['status-code']);

        $delete = $this->deletePlatform($platformId);
        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('platform_not_found', $delete['body']['type']);
    }

    // =========================================================================
    // Helpers
    // =========================================================================

    protected function createWebPlatform(string $platformId, ?string $name, ?string $hostname, bool $authenticated = true): mixed
    {
        $params = [
            'platformId' => $platformId,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($hostname !== null) {
            $params['hostname'] = $hostname;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/platforms/web', $headers, $params);
    }

    protected function createApplePlatform(string $platformId, ?string $name, ?string $bundleIdentifier, bool $authenticated = true): mixed
    {
        $params = [
            'platformId' => $platformId,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($bundleIdentifier !== null) {
            $params['bundleIdentifier'] = $bundleIdentifier;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/platforms/apple', $headers, $params);
    }

    protected function createAndroidPlatform(string $platformId, ?string $name, ?string $applicationId, bool $authenticated = true, ?array $fingerprints = null): mixed
    {
        $params = [
            'platformId' => $platformId,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($applicationId !== null) {
            $params['applicationId'] = $applicationId;
        }

        if ($fingerprints !== null) {
            $params['fingerprints'] = $fingerprints;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/platforms/android', $headers, $params);
    }

    protected function createWindowsPlatform(string $platformId, ?string $name, ?string $packageIdentifierName, bool $authenticated = true): mixed
    {
        $params = [
            'platformId' => $platformId,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($packageIdentifierName !== null) {
            $params['packageIdentifierName'] = $packageIdentifierName;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/platforms/windows', $headers, $params);
    }

    protected function createLinuxPlatform(string $platformId, ?string $name, ?string $packageName, bool $authenticated = true): mixed
    {
        $params = [
            'platformId' => $platformId,
        ];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($packageName !== null) {
            $params['packageName'] = $packageName;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/platforms/linux', $headers, $params);
    }

    protected function updateWebPlatform(string $platformId, ?string $name = null, ?string $hostname = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($hostname !== null) {
            $params['hostname'] = $hostname;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/platforms/web/' . $platformId, $headers, $params);
    }

    protected function updateApplePlatform(string $platformId, ?string $name = null, ?string $bundleIdentifier = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($bundleIdentifier !== null) {
            $params['bundleIdentifier'] = $bundleIdentifier;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/platforms/apple/' . $platformId, $headers, $params);
    }

    protected function updateAndroidPlatform(string $platformId, ?string $name = null, ?string $applicationId = null, bool $authenticated = true, ?array $fingerprints = null): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($applicationId !== null) {
            $params['applicationId'] = $applicationId;
        }

        if ($fingerprints !== null) {
            $params['fingerprints'] = $fingerprints;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/platforms/android/' . $platformId, $headers, $params);
    }

    protected function updateWindowsPlatform(string $platformId, ?string $name = null, ?string $packageIdentifierName = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($packageIdentifierName !== null) {
            $params['packageIdentifierName'] = $packageIdentifierName;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/platforms/windows/' . $platformId, $headers, $params);
    }

    protected function updateLinuxPlatform(string $platformId, ?string $name = null, ?string $packageName = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($name !== null) {
            $params['name'] = $name;
        }

        if ($packageName !== null) {
            $params['packageName'] = $packageName;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/platforms/linux/' . $platformId, $headers, $params);
    }

    protected function getPlatform(string $platformId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/platforms/' . $platformId, $headers);
    }

    /**
     * @param array<string>|null $queries
     */
    protected function listPlatforms(?array $queries, ?bool $total, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/platforms', $headers, [
            'queries' => $queries,
            'total' => $total,
        ]);
    }

    protected function deletePlatform(string $platformId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_DELETE, '/project/platforms/' . $platformId, $headers);
    }

    /**
     * @return array<string, array<string>>
     */
    protected function getExpectedPolicies(): array
    {
        return [
            'password-dictionary' => ['enabled', 'denyList'],
            'password-history' => ['total'],
            'password-strength' => ['min', 'uppercase', 'lowercase', 'number', 'symbols'],
            'password-personal-data' => ['enabled', 'denyList'],
            'password-pwned' => ['enabled', 'sessions', 'users'],
            'password-rotation' => ['enabled', 'maxAge'],
            'session-alert' => ['enabled'],
            'session-duration' => ['duration'],
            'session-invalidation' => ['enabled'],
            'session-limit' => ['total'],
            'user-limit' => ['total'],
            'membership-privacy' => ['userId', 'userEmail', 'userPhone', 'userName', 'userMFA', 'userAccessedAt'],
            'mfa-factors' => ['totp', 'email', 'phone', 'custom'],
            'passkey' => ['rpId', 'origins'],
            'deny-realtime-guests' => ['enabled'],
        ];
    }

    // =========================================================================
    // Get Policy
    // =========================================================================

    public function testGetPolicy(): void
    {
        foreach ($this->getExpectedPolicies() as $policyId => $fields) {
            $response = $this->getPolicy($policyId);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($policyId, $response['body']['$id']);

            foreach ($fields as $field) {
                $this->assertArrayHasKey($field, $response['body']);
            }
        }
    }

    public function testGetPolicyMatchesListPolicies(): void
    {
        $list = $this->listPolicies();

        $this->assertSame(200, $list['headers']['status-code']);

        $byId = [];
        foreach ($list['body']['policies'] as $policy) {
            $byId[$policy['$id']] = $policy;
        }

        foreach (\array_keys($byId) as $policyId) {
            $response = $this->getPolicy($policyId);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($byId[$policyId], $response['body']);
        }
    }

    public function testGetPolicyReflectsUpdates(): void
    {
        $this->updatePasswordDictionaryPolicy(true);
        $this->updatePasswordHistoryPolicy(5);
        $this->updatePasswordStrengthPolicy([
            'min' => 12,
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);
        $this->updateSessionDurationPolicy(3600);
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => false,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);

        $passwordDictionary = $this->getPolicy('password-dictionary');
        $passwordHistory = $this->getPolicy('password-history');
        $passwordStrength = $this->getPolicy('password-strength');
        $sessionDuration = $this->getPolicy('session-duration');
        $membershipPrivacy = $this->getPolicy('membership-privacy');

        $this->assertSame(200, $passwordDictionary['headers']['status-code']);
        $this->assertSame(true, $passwordDictionary['body']['enabled']);

        $this->assertSame(200, $passwordHistory['headers']['status-code']);
        $this->assertSame(5, $passwordHistory['body']['total']);

        $this->assertSame(200, $passwordStrength['headers']['status-code']);
        $this->assertSame(12, $passwordStrength['body']['min']);
        $this->assertSame(true, $passwordStrength['body']['uppercase']);
        $this->assertSame(true, $passwordStrength['body']['lowercase']);
        $this->assertSame(true, $passwordStrength['body']['number']);
        $this->assertSame(true, $passwordStrength['body']['symbols']);

        $this->assertSame(200, $sessionDuration['headers']['status-code']);
        $this->assertSame(3600, $sessionDuration['body']['duration']);

        $this->assertSame(200, $membershipPrivacy['headers']['status-code']);
        $this->assertSame(true, $membershipPrivacy['body']['userId']);
        $this->assertSame(true, $membershipPrivacy['body']['userEmail']);
        $this->assertSame(false, $membershipPrivacy['body']['userPhone']);
        $this->assertSame(true, $membershipPrivacy['body']['userName']);
        $this->assertSame(true, $membershipPrivacy['body']['userMFA']);
        $this->assertSame(true, $membershipPrivacy['body']['userAccessedAt']);

        // Cleanup
        $this->updatePasswordDictionaryPolicy(false);
        $this->updatePasswordHistoryPolicy(null);
        $this->resetPasswordStrengthPolicy();
        $this->updateSessionDurationPolicy(31536000);
        $this->updateMembershipPrivacyPolicy([
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);
    }

    public function testGetPolicyWithoutAuthentication(): void
    {
        $response = $this->getPolicy('password-dictionary', authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testGetPolicyInvalidPolicyId(): void
    {
        $response = $this->getPolicy('invalid-policy');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    // =========================================================================
    // List Policies
    // =========================================================================

    public function testListPolicies(): void
    {
        $response = $this->listPolicies();

        $expected = $this->getExpectedPolicies();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('policies', $response['body']);
        $this->assertArrayHasKey('total', $response['body']);
        $this->assertIsArray($response['body']['policies']);
        $this->assertIsInt($response['body']['total']);

        // Unpaginated list: total reflects exactly what was returned.
        $this->assertSame($response['body']['total'], \count($response['body']['policies']));

        // At least the known policies are present; downstream may add more.
        $this->assertGreaterThanOrEqual(\count($expected), $response['body']['total']);

        $policyIds = \array_column($response['body']['policies'], '$id');

        foreach (\array_keys($expected) as $policyId) {
            $this->assertContains($policyId, $policyIds);
        }

        // The field has no fulltext index.
        $list = $this->listPolicies([Query::search('$id', 'password')->toString()]);
        $this->assertSame(400, $list['headers']['status-code']);
        $this->assertSame('general_query_invalid', $list['body']['type']);
    }

    public function testListPoliciesResponseModel(): void
    {
        $response = $this->listPolicies();

        $this->assertSame(200, $response['headers']['status-code']);

        foreach ($response['body']['policies'] as $policy) {
            $this->assertArrayHasKey('$id', $policy);
        }

        $byId = [];
        foreach ($response['body']['policies'] as $policy) {
            $byId[$policy['$id']] = $policy;
        }

        foreach ($this->getExpectedPolicies() as $policyId => $fields) {
            $this->assertArrayHasKey($policyId, $byId);

            foreach ($fields as $field) {
                $this->assertArrayHasKey($field, $byId[$policyId]);
            }
        }
    }

    public function testListPoliciesReflectsUpdates(): void
    {
        $this->updatePasswordDictionaryPolicy(true);
        $this->updatePasswordHistoryPolicy(5);
        $this->updatePasswordStrengthPolicy([
            'min' => 12,
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);
        $this->updateSessionDurationPolicy(3600);
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => false,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);

        $response = $this->listPolicies();

        $this->assertSame(200, $response['headers']['status-code']);

        $byId = [];
        foreach ($response['body']['policies'] as $policy) {
            $byId[$policy['$id']] = $policy;
        }

        $this->assertSame(true, $byId['password-dictionary']['enabled']);
        $this->assertSame(5, $byId['password-history']['total']);
        $this->assertSame(12, $byId['password-strength']['min']);
        $this->assertSame(true, $byId['password-strength']['uppercase']);
        $this->assertSame(true, $byId['password-strength']['lowercase']);
        $this->assertSame(true, $byId['password-strength']['number']);
        $this->assertSame(true, $byId['password-strength']['symbols']);
        $this->assertSame(3600, $byId['session-duration']['duration']);
        $this->assertSame(true, $byId['membership-privacy']['userId']);
        $this->assertSame(true, $byId['membership-privacy']['userEmail']);
        $this->assertSame(false, $byId['membership-privacy']['userPhone']);
        $this->assertSame(true, $byId['membership-privacy']['userName']);
        $this->assertSame(true, $byId['membership-privacy']['userMFA']);
        $this->assertSame(true, $byId['membership-privacy']['userAccessedAt']);

        // Cleanup
        $this->updatePasswordDictionaryPolicy(false);
        $this->updatePasswordHistoryPolicy(null);
        $this->resetPasswordStrengthPolicy();
        $this->updateSessionDurationPolicy(31536000);
        $this->updateMembershipPrivacyPolicy([
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);
    }

    public function testListPoliciesTotalFalse(): void
    {
        $response = $this->listPolicies(total: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['total']);

        // total=false skips the count but still returns every policy; downstream may add more.
        $this->assertGreaterThanOrEqual(\count($this->getExpectedPolicies()), \count($response['body']['policies']));

        $policyIds = \array_column($response['body']['policies'], '$id');

        foreach (\array_keys($this->getExpectedPolicies()) as $policyId) {
            $this->assertContains($policyId, $policyIds);
        }
    }

    public function testListPoliciesWithLimit(): void
    {
        $response = $this->listPolicies([
            Query::limit(1)->toString(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['policies']);

        // limit caps the page, not the total; downstream may add more policies.
        $this->assertGreaterThanOrEqual(\count($this->getExpectedPolicies()), $response['body']['total']);
    }

    public function testListPoliciesWithOffset(): void
    {
        $listAll = $this->listPolicies();
        $this->assertSame(200, $listAll['headers']['status-code']);

        $listOffset = $this->listPolicies([
            Query::offset(1)->toString(),
        ]);

        $this->assertSame(200, $listOffset['headers']['status-code']);
        $this->assertCount(\count($listAll['body']['policies']) - 1, $listOffset['body']['policies']);
        $this->assertSame($listAll['body']['total'], $listOffset['body']['total']);
    }

    public function testListPoliciesWithQueries(): void
    {
        // Test for SUCCESS
        $response = $this->listPolicies([
            Query::equal('$id', ['password-history', 'session-limit'])->toString(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['password-history', 'session-limit'], \array_column($response['body']['policies'], '$id'));
        $this->assertSame(2, $response['body']['total']);
        $this->assertArrayHasKey('total', $response['body']['policies'][0]);

        $response = $this->listPolicies([
            Query::cursorAfter(new Document(['$id' => 'password-dictionary']))->toString(),
            Query::limit(1)->toString(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['password-history'], \array_column($response['body']['policies'], '$id'));

        // Test for FAILURE
        $response = $this->listPolicies([
            Query::equal('enabled', [true])->toString(),
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testListPoliciesWithoutAuthentication(): void
    {
        $response = $this->listPolicies(authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Password Dictionary Policy
    // =========================================================================

    public function testPasswordDictionaryDenyList(): void
    {
        $this->assertPasswordDenyListPolicy('password-dictionary', 'password-dictionary');
    }

    public function testPasswordPersonalDataDenyList(): void
    {
        $this->assertPasswordDenyListPolicy('password-personal-data', 'personal-data');
    }

    private function assertPasswordDenyListPolicy(string $policy, string $alias): void
    {
        $original = $this->getPolicy($policy)['body'];
        $path = '/project/policies/' . $policy;
        $headers = $this->buildHeaders();

        try {
            // Test for SUCCESS
            foreach ([['first', ' first ', 'first', '0'], ['replacement'], [str_repeat('a', 256)], array_fill(0, 100, 'x')] as $denyList) {
                $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
                    'enabled' => true,
                    'denyList' => $denyList,
                ]);
                $this->assertSame(200, $response['headers']['status-code']);
                $this->assertSame($denyList, $this->getPolicy($policy)['body']['denyList']);
            }

            foreach ([['enabled' => false], ['enabled' => true, 'denyList' => null]] as $params) {
                $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, $params);
                $this->assertSame(200, $response['headers']['status-code']);
                $current = $this->getPolicy($policy)['body'];
                $this->assertSame($params['enabled'], $current['enabled']);
                $this->assertSame($denyList, $current['denyList']);
            }

            // A map replaces the list too
            $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['enabled' => true, 'denyList' => ['key' => 'mapped']]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(['mapped'], \array_values($this->getPolicy($policy)['body']['denyList']));

            $response = $this->client->call(Client::METHOD_PATCH, '/projects/' . $this->getProject()['$id'] . '/auth/' . $alias, $headers, [
                'enabled' => true,
                'denyList' => ['legacy'],
            ]);
            $this->assertSame(200, $response['headers']['status-code']);
            $current = $this->getPolicy($policy)['body'];
            $this->assertSame(['legacy'], $current['denyList']);
            $list = $this->listPolicies();
            $this->assertSame(200, $list['headers']['status-code']);
            $this->assertSame($current, array_column($list['body']['policies'], null, '$id')[$policy]);

            // Test for FAILURE
            foreach (['invalid', 1, true, [1], [null], [[]], [''], [str_repeat('a', 257)], array_fill(0, 101, 'x')] as $invalid) {
                $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
                    'enabled' => false,
                    'denyList' => $invalid,
                ]);
                $this->assertSame(400, $response['headers']['status-code']);
                $this->assertSame('general_argument_invalid', $response['body']['type']);
                $this->assertSame($current, $this->getPolicy($policy)['body']);
            }

            $response = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(false), [
                'enabled' => true,
                'denyList' => ['unauthorized'],
            ]);
            $this->assertSame(401, $response['headers']['status-code']);
            $this->assertSame($current, $this->getPolicy($policy)['body']);

            $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['denyList' => []]);
            $this->assertSame(400, $response['headers']['status-code']);

            $response = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['enabled' => false, 'denyList' => []]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame([], $this->getPolicy($policy)['body']['denyList']);
        } finally {
            $this->client->call(Client::METHOD_PATCH, $path, $headers, [
                'enabled' => $original['enabled'],
                'denyList' => $original['denyList'],
            ]);
        }
    }

    public function testPasswordDictionaryAndPersonalDataStorageLimit(): void
    {
        $headers = $this->buildHeaders();
        $original = [];
        foreach (['password-dictionary', 'password-personal-data'] as $policy) {
            $original[$policy] = $this->getPolicy($policy)['body'];
        }

        try {
            foreach (array_keys($original) as $policy) {
                $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $headers, ['enabled' => false, 'denyList' => []]);
                $this->assertSame(200, $response['headers']['status-code']);
            }

            $large = array_fill(0, 35, str_repeat('a', 256));
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $headers, ['enabled' => true, 'denyList' => $large]);
            $this->assertSame(200, $response['headers']['status-code']);
            $before = $this->listPolicies()['body'];

            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $headers, ['enabled' => true, 'denyList' => $large]);
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
            $this->assertSame($before, $this->listPolicies()['body']);

            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $headers, ['enabled' => false, 'denyList' => array_fill(0, 100, str_repeat('b', 256))]);
            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame($before, $this->listPolicies()['body']);
        } finally {
            foreach (array_keys($original) as $policy) {
                $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $headers, ['enabled' => false, 'denyList' => []]);
            }
            foreach ($original as $policy => $settings) {
                $this->client->call(Client::METHOD_PATCH, '/project/policies/' . $policy, $headers, ['enabled' => $settings['enabled'], 'denyList' => $settings['denyList']]);
            }
        }
    }

    public function testUpdatePasswordDictionaryPolicyEnable(): void
    {
        $response = $this->updatePasswordDictionaryPolicy(true);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $this->getPolicy('password-dictionary')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(true, $project['body']['authPasswordDictionary']);

        // Cleanup
        $this->updatePasswordDictionaryPolicy(false);
    }

    public function testUpdatePasswordDictionaryPolicyDisable(): void
    {
        $this->updatePasswordDictionaryPolicy(true);

        $response = $this->updatePasswordDictionaryPolicy(false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $this->getPolicy('password-dictionary')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authPasswordDictionary']);
    }

    public function testUpdatePasswordDictionaryPolicyIdempotent(): void
    {
        $first = $this->updatePasswordDictionaryPolicy(true);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $this->getPolicy('password-dictionary')['body']['enabled']);

        $second = $this->updatePasswordDictionaryPolicy(true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $this->getPolicy('password-dictionary')['body']['enabled']);

        // Cleanup
        $this->updatePasswordDictionaryPolicy(false);
    }

    public function testUpdatePasswordDictionaryPolicyWithoutAuth(): void
    {
        $response = $this->updatePasswordDictionaryPolicy(true, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdatePasswordDictionaryPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordDictionaryPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordRotationPolicy(): void
    {
        try {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'enabled' => true,
                'maxAge' => 2592000,
            ]);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($this->getProject()['$id'], $response['body']['$id']);

            $policy = $this->getPolicy('password-rotation');
            $this->assertSame(200, $policy['headers']['status-code']);
            $this->assertTrue($policy['body']['enabled']);
            $this->assertSame(2592000, $policy['body']['maxAge']);

            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'maxAge' => 5184000,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            $policy = $this->getPolicy('password-rotation');
            $this->assertTrue($policy['body']['enabled']);
            $this->assertSame(5184000, $policy['body']['maxAge']);

            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'enabled' => false,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            $policy = $this->getPolicy('password-rotation');
            $this->assertFalse($policy['body']['enabled']);
            $this->assertSame(5184000, $policy['body']['maxAge']);
        } finally {
            $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'enabled' => false,
                'maxAge' => 31536000,
            ]);
        }
    }

    public function testUpdatePasswordRotationPolicyInvalidParameters(): void
    {
        foreach ([
            ['enabled' => 'invalid'],
            ['maxAge' => 0],
            ['maxAge' => -1],
            ['maxAge' => 1.5],
            ['maxAge' => 'invalid'],
        ] as $params) {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), $params);

            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }
    }

    public function testUpdatePasswordRotationPolicyMin(): void
    {
        try {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'maxAge' => 86400,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            $policy = $this->getPolicy('password-rotation');
            $this->assertSame(86400, $policy['body']['maxAge']);
        } finally {
            $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'maxAge' => 31536000,
            ]);
        }
    }

    public function testUpdatePasswordRotationPolicyMax(): void
    {
        try {
            $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'maxAge' => 315360000,
            ]);
            $this->assertSame(200, $response['headers']['status-code']);

            $policy = $this->getPolicy('password-rotation');
            $this->assertSame(315360000, $policy['body']['maxAge']);
        } finally {
            $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
                'maxAge' => 31536000,
            ]);
        }
    }

    public function testUpdatePasswordRotationPolicyBelowMin(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
            'maxAge' => 86399,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdatePasswordRotationPolicyAboveMax(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(), [
            'maxAge' => 315360001,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdatePasswordRotationPolicyWithoutAuth(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-rotation', $this->buildHeaders(false), [
            'enabled' => true,
            'maxAge' => 2592000,
        ]);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Password History Policy
    // =========================================================================

    public function testUpdatePasswordHistoryPolicyEnable(): void
    {
        $response = $this->updatePasswordHistoryPolicy(5);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(5, $this->getPolicy('password-history')['body']['total']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(5, $project['body']['authPasswordHistory']);

        // Cleanup (disable by setting total to null which maps to 0)
        $this->updatePasswordHistoryPolicy(null);
    }

    public function testUpdatePasswordHistoryPolicyMin(): void
    {
        $response = $this->updatePasswordHistoryPolicy(1);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $this->getPolicy('password-history')['body']['total']);

        // Cleanup
        $this->updatePasswordHistoryPolicy(null);
    }

    public function testUpdatePasswordHistoryPolicyMax(): void
    {
        $response = $this->updatePasswordHistoryPolicy(20);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(20, $this->getPolicy('password-history')['body']['total']);

        // Cleanup
        $this->updatePasswordHistoryPolicy(null);
    }

    public function testUpdatePasswordHistoryPolicyDisable(): void
    {
        $this->updatePasswordHistoryPolicy(5);

        $response = $this->updatePasswordHistoryPolicy(null);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $this->getPolicy('password-history')['body']['total']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(0, $project['body']['authPasswordHistory']);
    }

    public function testUpdatePasswordHistoryPolicyBelowMin(): void
    {
        $response = $this->updatePasswordHistoryPolicy(0);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordHistoryPolicyAboveMax(): void
    {
        $response = $this->updatePasswordHistoryPolicy(21);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordHistoryPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->buildHeaders(), [
            'total' => 'not-a-number',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordHistoryPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordHistoryPolicyWithoutAuth(): void
    {
        $response = $this->updatePasswordHistoryPolicy(5, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Password Strength
    // =========================================================================

    public function testUpdatePasswordStrengthPolicy(): void
    {
        $response = $this->updatePasswordStrengthPolicy([
            'min' => 12,
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('password-strength', $response['body']['$id']);
        $this->assertSame(12, $response['body']['min']);
        $this->assertSame(true, $response['body']['uppercase']);
        $this->assertSame(true, $response['body']['lowercase']);
        $this->assertSame(true, $response['body']['number']);
        $this->assertSame(true, $response['body']['symbols']);

        $policy = $this->getPolicy('password-strength');
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame(12, $policy['body']['min']);
        $this->assertSame(true, $policy['body']['uppercase']);
        $this->assertSame(true, $policy['body']['lowercase']);
        $this->assertSame(true, $policy['body']['number']);
        $this->assertSame(true, $policy['body']['symbols']);

        // Cleanup
        $this->resetPasswordStrengthPolicy();
    }

    public function testUpdatePasswordStrengthPolicyOptionPreservesOtherOptions(): void
    {
        $response = $this->updatePasswordStrengthPolicy([
            'min' => 12,
            'uppercase' => true,
            'lowercase' => true,
            'number' => true,
            'symbols' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->updatePasswordStrengthPolicy([
            'lowercase' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(12, $response['body']['min']);
        $this->assertSame(true, $response['body']['uppercase']);
        $this->assertSame(false, $response['body']['lowercase']);
        $this->assertSame(true, $response['body']['number']);
        $this->assertSame(true, $response['body']['symbols']);

        // Cleanup
        $this->resetPasswordStrengthPolicy();
    }

    public function testUpdatePasswordStrengthPolicyMin(): void
    {
        $response = $this->updatePasswordStrengthPolicy([
            'min' => 8,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(8, $response['body']['min']);

        // Cleanup
        $this->resetPasswordStrengthPolicy();
    }

    public function testUpdatePasswordStrengthPolicyBelowMin(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->buildHeaders(), [
            'min' => 7,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordStrengthPolicyEmptyBody(): void
    {
        $this->resetPasswordStrengthPolicy();

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->buildHeaders(), []);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(8, $response['body']['min']);
        $this->assertSame(false, $response['body']['uppercase']);
        $this->assertSame(false, $response['body']['lowercase']);
        $this->assertSame(false, $response['body']['number']);
        $this->assertSame(false, $response['body']['symbols']);
    }

    public function testUpdatePasswordStrengthPolicyWithoutAuth(): void
    {
        $response = $this->updatePasswordStrengthPolicy([
            'min' => 12,
        ], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Password Personal Data Policy
    // =========================================================================

    public function testUpdatePasswordPersonalDataPolicyEnable(): void
    {
        $response = $this->updatePasswordPersonalDataPolicy(true);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $this->getPolicy('password-personal-data')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(true, $project['body']['authPersonalDataCheck']);

        // Cleanup
        $this->updatePasswordPersonalDataPolicy(false);
    }

    public function testUpdatePasswordPersonalDataPolicyDisable(): void
    {
        $this->updatePasswordPersonalDataPolicy(true);

        $response = $this->updatePasswordPersonalDataPolicy(false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $this->getPolicy('password-personal-data')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authPersonalDataCheck']);
    }

    public function testUpdatePasswordPersonalDataPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordPersonalDataPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePasswordPersonalDataPolicyWithoutAuth(): void
    {
        $response = $this->updatePasswordPersonalDataPolicy(true, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Password Pwned Policy
    // =========================================================================

    public function testUpdatePasswordPwnedPolicyEnable(): void
    {
        $response = $this->updatePasswordPwnedPolicy(['enabled' => true]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame(true, $policy['body']['enabled']);
        $this->assertSame(false, $policy['body']['sessions']);
        $this->assertSame(false, $policy['body']['users']);

        // Cleanup
        $this->updatePasswordPwnedPolicy(['enabled' => false]);
    }

    public function testUpdatePasswordPwnedPolicyDisable(): void
    {
        $this->updatePasswordPwnedPolicy(['enabled' => true]);

        $response = $this->updatePasswordPwnedPolicy(['enabled' => false]);

        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame(false, $policy['body']['enabled']);
    }

    public function testUpdatePasswordPwnedPolicyDefaults(): void
    {
        $this->resetPasswordPwnedPolicy();

        $policy = $this->getPolicy('password-pwned');

        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame('password-pwned', $policy['body']['$id']);
        $this->assertSame(true, $policy['body']['enabled']);
        $this->assertSame(false, $policy['body']['sessions']);
        $this->assertSame(false, $policy['body']['users']);
    }

    public function testUpdatePasswordPwnedPolicySessions(): void
    {
        $response = $this->updatePasswordPwnedPolicy(['sessions' => true]);

        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(true, $policy['body']['sessions']);

        $response = $this->updatePasswordPwnedPolicy(['sessions' => false]);

        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(false, $policy['body']['sessions']);
    }

    public function testUpdatePasswordPwnedPolicyOptionPreservesOtherOptions(): void
    {
        $response = $this->updatePasswordPwnedPolicy([
            'sessions' => true,
            'users' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->updatePasswordPwnedPolicy(['enabled' => true]);

        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(true, $policy['body']['enabled']);
        $this->assertSame(true, $policy['body']['sessions']);
        $this->assertSame(true, $policy['body']['users']);

        // Cleanup
        $this->resetPasswordPwnedPolicy();
    }

    public function testUpdatePasswordPwnedPolicyEmptyBody(): void
    {
        $this->resetPasswordPwnedPolicy();

        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/password-pwned', $this->buildHeaders(), []);

        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->getPolicy('password-pwned');
        $this->assertSame(true, $policy['body']['enabled']);
        $this->assertSame(false, $policy['body']['sessions']);
        $this->assertSame(false, $policy['body']['users']);
    }

    public function testUpdatePasswordPwnedPolicyInvalidType(): void
    {
        foreach (['enabled', 'sessions', 'users'] as $option) {
            $response = $this->updatePasswordPwnedPolicy([$option => 'not-a-boolean']);

            $this->assertSame(400, $response['headers']['status-code'], $option);
        }
    }

    public function testUpdatePasswordPwnedPolicyWithoutAuth(): void
    {
        $response = $this->updatePasswordPwnedPolicy(['enabled' => true], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Session Alert Policy
    // =========================================================================

    public function testUpdateSessionAlertPolicyEnable(): void
    {
        $response = $this->updateSessionAlertPolicy(true);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $this->getPolicy('session-alert')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(true, $project['body']['authSessionAlerts']);

        // Cleanup
        $this->updateSessionAlertPolicy(false);
    }

    public function testUpdateSessionAlertPolicyDisable(): void
    {
        $this->updateSessionAlertPolicy(true);

        $response = $this->updateSessionAlertPolicy(false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $this->getPolicy('session-alert')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authSessionAlerts']);
    }

    public function testUpdateSessionAlertPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionAlertPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionAlertPolicyWithoutAuth(): void
    {
        $response = $this->updateSessionAlertPolicy(true, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Deny Realtime Guests Policy
    // =========================================================================

    public function testUpdateDenyRealtimeGuestsPolicy(): void
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->updateDenyRealtimeGuestsPolicy(true);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/deny-realtime-guests', $this->buildHeaders());
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame('deny-realtime-guests', $policy['body']['$id']);
        $this->assertTrue($policy['body']['enabled']);

        $response = $this->updateDenyRealtimeGuestsPolicy(false);
        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/deny-realtime-guests', $this->buildHeaders());
        $this->assertFalse($policy['body']['enabled']);

        /**
         * Test for FAILURE
         */
        $invalid = $this->client->call(Client::METHOD_PATCH, '/project/policies/deny-realtime-guests', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);

        $this->assertSame(401, $this->updateDenyRealtimeGuestsPolicy(true, false)['headers']['status-code']);
    }

    // =========================================================================
    // Session Duration Policy
    // =========================================================================

    public function testUpdateSessionDurationPolicy(): void
    {
        $response = $this->updateSessionDurationPolicy(3600);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(3600, $this->getPolicy('session-duration')['body']['duration']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(3600, $project['body']['authDuration']);

        // Cleanup (reset to default 1 year)
        $this->updateSessionDurationPolicy(31536000);
    }

    public function testUpdateSessionDurationPolicyMin(): void
    {
        $response = $this->updateSessionDurationPolicy(60);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(60, $this->getPolicy('session-duration')['body']['duration']);

        // Cleanup
        $this->updateSessionDurationPolicy(31536000);
    }

    public function testUpdateSessionDurationPolicyMax(): void
    {
        $response = $this->updateSessionDurationPolicy(31536000);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(31536000, $this->getPolicy('session-duration')['body']['duration']);
    }

    public function testUpdateSessionDurationPolicyBelowMin(): void
    {
        $response = $this->updateSessionDurationPolicy(59);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionDurationPolicyAboveMax(): void
    {
        $response = $this->updateSessionDurationPolicy(31536001);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionDurationPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $this->buildHeaders(), [
            'duration' => 'not-a-number',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionDurationPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionDurationPolicyWithoutAuth(): void
    {
        $response = $this->updateSessionDurationPolicy(3600, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Session Invalidation Policy
    // =========================================================================

    public function testUpdateSessionInvalidationPolicyEnable(): void
    {
        $response = $this->updateSessionInvalidationPolicy(true);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $this->getPolicy('session-invalidation')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(true, $project['body']['authInvalidateSessions']);

        // Cleanup
        $this->updateSessionInvalidationPolicy(false);
    }

    public function testUpdateSessionInvalidationPolicyDisable(): void
    {
        $this->updateSessionInvalidationPolicy(true);

        $response = $this->updateSessionInvalidationPolicy(false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $this->getPolicy('session-invalidation')['body']['enabled']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authInvalidateSessions']);
    }

    public function testUpdateSessionInvalidationPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionInvalidationPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionInvalidationPolicyWithoutAuth(): void
    {
        $response = $this->updateSessionInvalidationPolicy(true, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Session Limit Policy
    // =========================================================================

    public function testUpdateSessionLimitPolicy(): void
    {
        $response = $this->updateSessionLimitPolicy(5);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(5, $this->getPolicy('session-limit')['body']['total']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(5, $project['body']['authSessionsLimit']);

        // Cleanup (reset to default)
        $this->updateSessionLimitPolicy(10);
    }

    public function testUpdateSessionLimitPolicyMin(): void
    {
        $response = $this->updateSessionLimitPolicy(1);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $this->getPolicy('session-limit')['body']['total']);

        // Cleanup
        $this->updateSessionLimitPolicy(10);
    }

    public function testUpdateSessionLimitPolicyMax(): void
    {
        $response = $this->updateSessionLimitPolicy(100);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(100, $this->getPolicy('session-limit')['body']['total']);

        // Cleanup
        $this->updateSessionLimitPolicy(10);
    }

    public function testUpdateSessionLimitPolicyBelowMin(): void
    {
        $response = $this->updateSessionLimitPolicy(0);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionLimitPolicyAboveMax(): void
    {
        $response = $this->updateSessionLimitPolicy(101);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionLimitPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', $this->buildHeaders(), [
            'total' => 'not-a-number',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionLimitPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSessionLimitPolicyWithoutAuth(): void
    {
        $response = $this->updateSessionLimitPolicy(5, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // User Limit Policy
    // =========================================================================

    public function testUpdateUserLimitPolicy(): void
    {
        $response = $this->updateUserLimitPolicy(100);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(100, $this->getPolicy('user-limit')['body']['total']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(100, $project['body']['authLimit']);

        // Cleanup
        $this->updateUserLimitPolicy(null);
    }

    public function testUpdateUserLimitPolicyMin(): void
    {
        $response = $this->updateUserLimitPolicy(1);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(1, $this->getPolicy('user-limit')['body']['total']);

        // Cleanup
        $this->updateUserLimitPolicy(null);
    }

    public function testUpdateUserLimitPolicyMax(): void
    {
        $response = $this->updateUserLimitPolicy(10000);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(10000, $this->getPolicy('user-limit')['body']['total']);

        // Cleanup
        $this->updateUserLimitPolicy(null);
    }

    public function testUpdateUserLimitPolicyDisable(): void
    {
        $this->updateUserLimitPolicy(100);

        $response = $this->updateUserLimitPolicy(null);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $this->getPolicy('user-limit')['body']['total']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(0, $project['body']['authLimit']);
    }

    public function testUpdateUserLimitPolicyZeroMeansUnlimited(): void
    {
        $response = $this->updateUserLimitPolicy(0);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $this->getPolicy('user-limit')['body']['total']);
    }

    public function testUpdateUserLimitPolicyBelowMin(): void
    {
        $response = $this->updateUserLimitPolicy(-1);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateUserLimitPolicyAboveMax(): void
    {
        $response = $this->updateUserLimitPolicy(10001);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateUserLimitPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $this->buildHeaders(), [
            'total' => 'not-a-number',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateUserLimitPolicyMissingParam(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $this->buildHeaders(), []);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateUserLimitPolicyWithoutAuth(): void
    {
        $response = $this->updateUserLimitPolicy(100, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Membership Privacy Policy
    // =========================================================================

    public function testUpdateMembershipPrivacyPolicyAllEnabled(): void
    {
        $response = $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertSame(true, $policy['userId']);
        $this->assertSame(true, $policy['userEmail']);
        $this->assertSame(true, $policy['userPhone']);
        $this->assertSame(true, $policy['userName']);
        $this->assertSame(true, $policy['userMFA']);
        $this->assertSame(true, $policy['userAccessedAt']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(true, $project['body']['authMembershipsUserId']);
        $this->assertSame(true, $project['body']['authMembershipsUserEmail']);
        $this->assertSame(true, $project['body']['authMembershipsUserPhone']);
        $this->assertSame(true, $project['body']['authMembershipsUserName']);
        $this->assertSame(true, $project['body']['authMembershipsMfa']);
        $this->assertSame(true, $project['body']['authMembershipsUserAccessedAt']);
    }

    public function testUpdateMembershipPrivacyPolicyAllDisabled(): void
    {
        $response = $this->updateMembershipPrivacyPolicy([
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertSame(false, $policy['userId']);
        $this->assertSame(false, $policy['userEmail']);
        $this->assertSame(false, $policy['userPhone']);
        $this->assertSame(false, $policy['userName']);
        $this->assertSame(false, $policy['userMFA']);
        $this->assertSame(false, $policy['userAccessedAt']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authMembershipsUserId']);
        $this->assertSame(false, $project['body']['authMembershipsUserEmail']);
        $this->assertSame(false, $project['body']['authMembershipsUserPhone']);
        $this->assertSame(false, $project['body']['authMembershipsUserName']);
        $this->assertSame(false, $project['body']['authMembershipsMfa']);
        $this->assertSame(false, $project['body']['authMembershipsUserAccessedAt']);

        // Cleanup (restore defaults)
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);
    }

    public function testUpdateMembershipPrivacyPolicyMixed(): void
    {
        $response = $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => false,
            'userPhone' => true,
            'userName' => false,
            'userMFA' => true,
            'userAccessedAt' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertSame(true, $policy['userId']);
        $this->assertSame(false, $policy['userEmail']);
        $this->assertSame(true, $policy['userPhone']);
        $this->assertSame(false, $policy['userName']);
        $this->assertSame(true, $policy['userMFA']);
        $this->assertSame(false, $policy['userAccessedAt']);

        // Cleanup
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);
    }

    public function testUpdateMembershipPrivacyPolicyIndividualFields(): void
    {
        // Start from a known baseline where every field is enabled
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);

        $fields = ['userId', 'userEmail', 'userPhone', 'userName', 'userMFA', 'userAccessedAt'];

        // Each field can be toggled individually without clobbering the others
        foreach ($fields as $param) {
            $response = $this->updateMembershipPrivacyPolicy([$param => false]);
            $this->assertSame(200, $response['headers']['status-code']);
            $policy = $this->getPolicy('membership-privacy')['body'];
            foreach ($fields as $field) {
                $this->assertSame($field !== $param, $policy[$field], $field.' after only '.$param.' was updated');
            }

            // Restore the field before the next iteration
            $restore = $this->updateMembershipPrivacyPolicy([$param => true]);
            $this->assertSame(200, $restore['headers']['status-code']);
            $this->assertSame(true, $this->getPolicy('membership-privacy')['body'][$param]);
        }
    }

    public function testUpdateMembershipPrivacyPolicyMultipleFields(): void
    {
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);

        $response = $this->updateMembershipPrivacyPolicy([
            'userId' => false,
            'userPhone' => false,
            'userAccessedAt' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertSame(false, $policy['userId']);
        $this->assertSame(false, $policy['userPhone']);
        $this->assertSame(false, $policy['userAccessedAt']);
        $this->assertSame(true, $policy['userEmail']);
        $this->assertSame(true, $policy['userName']);
        $this->assertSame(true, $policy['userMFA']);

        // Cleanup
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);
    }

    public function testUpdateMembershipPrivacyPolicyEmptyBody(): void
    {
        // PATCH with no fields should be a no-op, leaving state unchanged
        $this->updateMembershipPrivacyPolicy([
            'userId' => false,
            'userEmail' => false,
            'userPhone' => false,
            'userName' => false,
            'userMFA' => false,
            'userAccessedAt' => false,
        ]);

        $response = $this->updateMembershipPrivacyPolicy([]);
        $this->assertSame(200, $response['headers']['status-code']);
        $policy = $this->getPolicy('membership-privacy')['body'];
        $this->assertSame(false, $policy['userId']);
        $this->assertSame(false, $policy['userEmail']);
        $this->assertSame(false, $policy['userPhone']);
        $this->assertSame(false, $policy['userName']);
        $this->assertSame(false, $policy['userMFA']);
        $this->assertSame(false, $policy['userAccessedAt']);

        // Cleanup
        $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
            'userAccessedAt' => true,
        ]);
    }

    public function testUpdateMembershipPrivacyPolicyInvalidType(): void
    {
        $response = $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $this->buildHeaders(), [
            'userId' => 'not-a-boolean',
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateMembershipPrivacyPolicyWithoutAuth(): void
    {
        $response = $this->updateMembershipPrivacyPolicy([
            'userId' => true,
            'userEmail' => true,
            'userPhone' => true,
            'userName' => true,
            'userMFA' => true,
        ], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // =========================================================================
    // Video DRM providers: a project connects one per type, so each test starts from none
    // =========================================================================

    private const VIDEO_AXINOM_KEY_ID = 'aa0151d7-081c-4699-a049-fc584556c9d2';

    /** 32 bytes, made for these tests. */
    private const VIDEO_AXINOM_KEY = 'RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=';

    /** Licence services' addresses: never called by these tests, only validated. */
    private const VIDEO_WIDEVINE_ENDPOINT = 'https://example.com/widevine/AcquireLicense';

    private const VIDEO_PLAYREADY_ENDPOINT = 'https://example.com/playready/AcquireLicense';

    private const VIDEO_FAIRPLAY_ENDPOINT = 'https://example.com/fairplay/AcquireLicense';

    /** A certificate signed by itself for these tests, DER in base64. */
    private static function videoFairPlayCertificate(): string
    {
        return \trim((string) \file_get_contents(__DIR__ . '/../../../resources/drm/certificate.txt'));
    }

    /** The private key of that certificate, DER in base64: what must never be stored in its place. */
    private static function videoFairPlayPrivateKey(): string
    {
        return \trim((string) \file_get_contents(__DIR__ . '/../../../resources/drm/private-key.txt'));
    }

    private function clearVideoDrmProviders(): void
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders());
        $this->assertSame(200, $list['headers']['status-code']);

        foreach ($list['body']['providers'] as $provider) {
            $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $provider['$id'], $this->buildHeaders());
        }
    }

    /**
     * @param array<string, mixed> $params
     * @return array<string, mixed>
     */
    private function createVideoDrmProvider(string $type, array $params = []): array
    {
        $defaults = match ($type) {
            'axinom' => [
                'communicationKeyId' => self::VIDEO_AXINOM_KEY_ID,
                'communicationKey' => self::VIDEO_AXINOM_KEY,
                'widevineEndpoint' => self::VIDEO_WIDEVINE_ENDPOINT,
            ],
            default => [],
        };

        return $this->client->call(Client::METHOD_POST, '/project/videos/providers/' . $type, $this->buildHeaders(), \array_merge([
            'providerId' => Id::unique(),
            'name' => \ucfirst($type),
        ], $defaults, $params));
    }

    /**
     * @return array<string, mixed>
     */
    private function getVideoDrmProvider(string $providerId): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/providers/' . $providerId, $this->buildHeaders());
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNoVideoDrmProviderSecrets($response);

        return $response['body'];
    }

    private function countVideoDrmProviders(): int
    {
        $list = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders());
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertNoVideoDrmProviderSecrets($list);
        $this->assertCount($list['body']['total'], $list['body']['providers']);

        return $list['body']['total'];
    }

    /**
     * No answer may carry a credential, whatever it is asked.
     *
     * @param array<string, mixed> $response
     */
    private function assertNoVideoDrmProviderSecrets(array $response): void
    {
        $body = (string) \json_encode($response['body'], JSON_UNESCAPED_SLASHES);

        $this->assertStringNotContainsString(self::VIDEO_AXINOM_KEY, $body);
        $this->assertStringNotContainsString('credentials', $body);
        $this->assertStringNotContainsString('communicationKey"', $body);
    }

    public function testCreateAxinomVideoDrmProvider(): void
    {
        $this->clearVideoDrmProviders();
        $options = [
            'communicationKeyId' => self::VIDEO_AXINOM_KEY_ID,
            'widevineEndpoint' => self::VIDEO_WIDEVINE_ENDPOINT,
            'playreadyEndpoint' => self::VIDEO_PLAYREADY_ENDPOINT,
            'fairplayEndpoint' => self::VIDEO_FAIRPLAY_ENDPOINT,
            'fairplayCertificate' => self::videoFairPlayCertificate(),
            'duration' => 3600,
        ];

        $created = $this->createVideoDrmProvider('axinom', $options);

        $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']) ?: '');
        $this->assertSame('axinom', $created['body']['provider']);
        $this->assertSame('Axinom', $created['body']['name']);
        $this->assertTrue($created['body']['enabled']);
        $this->assertSame($options, $created['body']['options']);
        $this->assertNoVideoDrmProviderSecrets($created);

        $stored = $this->getVideoDrmProvider($created['body']['$id']);
        $this->assertSame($created['body']['$id'], $stored['$id']);
        $this->assertSame($options, $stored['options']);
        $this->assertTrue($stored['enabled']);
        $this->assertSame(1, $this->countVideoDrmProviders());
    }

    /**
     * An enabled provider licenses something: it has the tenant's key and at
     * least one licence service, and FairPlay comes with its certificate.
     */
    public function testAxinomVideoDrmProviderEnabledNeedsEverything(): void
    {
        $this->clearVideoDrmProviders();

        // Test for FAILURE

        $noService = $this->createVideoDrmProvider('axinom', ['widevineEndpoint' => '']);
        $this->assertSame(400, $noService['headers']['status-code']);
        $this->assertSame('video_drm_provider_missing_credentials', $noService['body']['type']);
        $this->assertStringContainsString('a licence service endpoint', $noService['body']['message']);

        $noCertificate = $this->createVideoDrmProvider('axinom', ['fairplayEndpoint' => self::VIDEO_FAIRPLAY_ENDPOINT]);
        $this->assertSame(400, $noCertificate['headers']['status-code']);
        $this->assertSame('video_drm_provider_missing_credentials', $noCertificate['body']['type']);
        $this->assertStringContainsString('fairplayCertificate', $noCertificate['body']['message']);

        $this->assertSame(0, $this->countVideoDrmProviders());

        // Test for SUCCESS

        // Switched off, it may wait for what it lacks.
        $waiting = $this->createVideoDrmProvider('axinom', ['widevineEndpoint' => '', 'enabled' => false]);
        $this->assertSame(201, $waiting['headers']['status-code'], \json_encode($waiting['body']) ?: '');
        $this->assertFalse($waiting['body']['enabled']);
        $id = $waiting['body']['$id'];
        $path = '/project/videos/providers/axinom/' . $id;

        $early = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), ['enabled' => true]);
        $this->assertSame(400, $early['headers']['status-code']);
        $this->assertSame('video_drm_provider_missing_credentials', $early['body']['type']);
        $this->assertFalse($this->getVideoDrmProvider($id)['enabled']);

        $complete = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'playreadyEndpoint' => self::VIDEO_PLAYREADY_ENDPOINT,
            'communicationKey' => self::VIDEO_AXINOM_KEY,
            'enabled' => true,
        ]);
        $this->assertSame(200, $complete['headers']['status-code'], \json_encode($complete['body']) ?: '');
        $this->assertNoVideoDrmProviderSecrets($complete);

        $stored = $this->getVideoDrmProvider($id);
        $this->assertTrue($stored['enabled']);
        $this->assertSame(self::VIDEO_PLAYREADY_ENDPOINT, $stored['options']['playreadyEndpoint']);
        $this->assertArrayNotHasKey('widevineEndpoint', $stored['options']);
    }

    public function testCreateAxinomVideoDrmProviderInvalidCredentials(): void
    {
        $this->clearVideoDrmProviders();
        $certificate = (string) \base64_decode(self::videoFairPlayCertificate(), true);
        $privateKey = (string) \base64_decode(self::videoFairPlayPrivateKey(), true);

        $refused = [
            'a key ID that is no GUID' => ['communicationKeyId' => \str_repeat('k', 36)],
            'a key ID of another length' => ['communicationKeyId' => 'aa0151d7'],
            'a key that is not base64' => ['communicationKey' => \str_repeat('*', 44)],
            'a key of another length' => ['communicationKey' => \base64_encode(\random_bytes(16))],
            'a key of 33 bytes' => ['communicationKey' => \base64_encode(\random_bytes(33))],
            'a certificate that is not base64' => ['fairplayCertificate' => '***'],
            'a certificate that is none' => ['fairplayCertificate' => \base64_encode('certificate')],
            // Devices fetch the certificate: a private key given in its place, or
            // left behind it, would be published to every one of them.
            'a private key' => ['fairplayCertificate' => self::videoFairPlayPrivateKey()],
            'a private key behind the certificate' => ['fairplayCertificate' => \base64_encode($certificate . $privateKey)],
            'a duration below none' => ['duration' => -1],
        ];

        foreach ($refused as $what => $params) {
            // Switched off as well: what cannot be used is not stored to wait.
            foreach ([true, false] as $enabled) {
                $response = $this->createVideoDrmProvider('axinom', \array_merge($params, ['enabled' => $enabled]));

                $this->assertSame(400, $response['headers']['status-code'], $what);
                $this->assertSame('general_argument_invalid', $response['body']['type'], $what);
                // What it refuses is not repeated in the reason. (In development the trace beside it holds the request itself.)
                $this->assertStringNotContainsString((string) ($params['communicationKey'] ?? self::VIDEO_AXINOM_KEY), $response['body']['message'], $what);
            }
        }

        $this->assertSame(0, $this->countVideoDrmProviders());
    }

    /**
     * Appwrite connects to a licence service on the project's behalf, so the
     * address is one it may connect to.
     */
    public function testCreateAxinomVideoDrmProviderPrivateEndpoint(): void
    {
        $this->clearVideoDrmProviders();

        foreach (['widevineEndpoint', 'playreadyEndpoint', 'fairplayEndpoint'] as $param) {
            foreach (['http://10.0.0.1/AcquireLicense', 'https://192.168.1.10/AcquireLicense', 'http://localhost.example/AcquireLicense', 'ftp://example.com/AcquireLicense', 'AcquireLicense'] as $endpoint) {
                $response = $this->createVideoDrmProvider('axinom', [$param => $endpoint, 'enabled' => false]);

                $this->assertSame(400, $response['headers']['status-code'], $param . ' ' . $endpoint);
                $this->assertSame('general_argument_invalid', $response['body']['type'], $param . ' ' . $endpoint);
                $this->assertStringContainsString($param, $response['body']['message']);
            }
        }

        $this->assertSame(0, $this->countVideoDrmProviders());

        // An update is held to the same.
        $id = $this->createVideoDrmProvider('axinom')['body']['$id'];

        $moved = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/axinom/' . $id, $this->buildHeaders(), [
            'widevineEndpoint' => 'https://192.168.1.10/AcquireLicense',
            'communicationKey' => self::VIDEO_AXINOM_KEY,
        ]);
        $this->assertSame(400, $moved['headers']['status-code']);
        $this->assertSame(self::VIDEO_WIDEVINE_ENDPOINT, $this->getVideoDrmProvider($id)['options']['widevineEndpoint']);
    }

    /**
     * The e2e stack runs in development mode, the only one that offers it.
     */
    public function testCreateClearKeyVideoDrmProvider(): void
    {
        $this->clearVideoDrmProviders();

        $created = $this->createVideoDrmProvider('clearkey');

        $this->assertSame(201, $created['headers']['status-code'], \json_encode($created['body']) ?: '');
        $this->assertSame('clearkey', $created['body']['provider']);
        $this->assertTrue($created['body']['enabled']);
        $this->assertSame([], $created['body']['options']);

        $stored = $this->getVideoDrmProvider($created['body']['$id']);
        $this->assertSame('clearkey', $stored['provider']);
        $this->assertSame('Clearkey', $stored['name']);

        $renamed = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/clearkey/' . $stored['$id'], $this->buildHeaders(), [
            'name' => 'Clear Key',
            'enabled' => false,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code'], \json_encode($renamed['body']) ?: '');

        $stored = $this->getVideoDrmProvider($stored['$id']);
        $this->assertSame('Clear Key', $stored['name']);
        $this->assertFalse($stored['enabled']);
    }

    public function testCreateVideoDrmProviderOncePerType(): void
    {
        $this->clearVideoDrmProviders();
        $id = Id::unique();

        $this->assertSame(201, $this->createVideoDrmProvider('axinom', ['providerId' => $id, 'name' => 'First tenant'])['headers']['status-code']);

        // Test for FAILURE

        $second = $this->createVideoDrmProvider('axinom', ['name' => 'Second tenant']);
        $this->assertSame(409, $second['headers']['status-code']);
        $this->assertSame('video_drm_provider_already_exists', $second['body']['type']);

        // Switched off, a second one is one too many all the same.
        $waiting = $this->createVideoDrmProvider('axinom', ['name' => 'Second tenant', 'enabled' => false]);
        $this->assertSame(409, $waiting['headers']['status-code']);

        $sameId = $this->createVideoDrmProvider('clearkey', ['providerId' => $id]);
        $this->assertSame(409, $sameId['headers']['status-code']);
        $this->assertSame('video_drm_provider_already_exists', $sameId['body']['type']);

        $this->assertSame(1, $this->countVideoDrmProviders());
        $this->assertSame('First tenant', $this->getVideoDrmProvider($id)['name']);
        $this->assertSame('axinom', $this->getVideoDrmProvider($id)['provider']);

        // Test for SUCCESS

        // Each type licenses systems of its own, so one of each stands beside the other.
        $this->assertSame(201, $this->createVideoDrmProvider('clearkey')['headers']['status-code']);
        $this->assertSame(2, $this->countVideoDrmProviders());
    }

    public function testUpdateAxinomVideoDrmProvider(): void
    {
        $this->clearVideoDrmProviders();
        $id = $this->createVideoDrmProvider('axinom', ['duration' => 3600])['body']['$id'];
        $path = '/project/videos/providers/axinom/' . $id;

        // Left out, a value is kept.
        $renamed = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'name' => 'Axinom production',
            'duration' => 600,
        ]);
        $this->assertSame(200, $renamed['headers']['status-code'], \json_encode($renamed['body']) ?: '');
        $this->assertNoVideoDrmProviderSecrets($renamed);

        $stored = $this->getVideoDrmProvider($id);
        $this->assertSame('Axinom production', $stored['name']);
        $this->assertTrue($stored['enabled']);
        $this->assertSame([
            'communicationKeyId' => self::VIDEO_AXINOM_KEY_ID,
            'widevineEndpoint' => self::VIDEO_WIDEVINE_ENDPOINT,
            'duration' => 600,
        ], $stored['options']);

        // Zero leaves the duration to the tenant, so none is stored.
        $unlimited = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), ['duration' => 0]);
        $this->assertSame(200, $unlimited['headers']['status-code']);
        $this->assertArrayNotHasKey('duration', $this->getVideoDrmProvider($id)['options']);

        // Without its key the provider cannot stay enabled, and nothing of the change is kept.
        $cleared = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'name' => 'Without a key',
            'communicationKey' => '',
        ]);
        $this->assertSame(400, $cleared['headers']['status-code']);
        $this->assertSame('video_drm_provider_missing_credentials', $cleared['body']['type']);
        $this->assertSame('Axinom production', $this->getVideoDrmProvider($id)['name']);
        $this->assertTrue($this->getVideoDrmProvider($id)['enabled']);

        $disabled = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'communicationKey' => '',
            'enabled' => false,
        ]);
        $this->assertSame(200, $disabled['headers']['status-code']);
        $this->assertFalse($this->getVideoDrmProvider($id)['enabled']);

        // The key is gone, so enabling asks for it by name.
        $enabled = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), ['enabled' => true]);
        $this->assertSame(400, $enabled['headers']['status-code']);
        $this->assertSame('video_drm_provider_missing_credentials', $enabled['body']['type']);
        $this->assertStringContainsString('communicationKey', $enabled['body']['message']);
        $this->assertFalse($this->getVideoDrmProvider($id)['enabled']);

        $restored = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'communicationKey' => self::VIDEO_AXINOM_KEY,
            'enabled' => true,
        ]);
        $this->assertSame(200, $restored['headers']['status-code']);
        $this->assertNoVideoDrmProviderSecrets($restored);
        $this->assertTrue($this->getVideoDrmProvider($id)['enabled']);

        // What cannot be used is not stored over what can.
        $invalid = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'communicationKeyId' => 'not-a-guid',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $invalid['body']['type']);
        $this->assertSame(self::VIDEO_AXINOM_KEY_ID, $this->getVideoDrmProvider($id)['options']['communicationKeyId']);
    }

    /**
     * A stored key is only reused for the licence services it was given for:
     * whoever may change a provider cannot have it sign for a service of theirs.
     */
    public function testUpdateAxinomVideoDrmProviderEndpointNeedsTheKey(): void
    {
        $this->clearVideoDrmProviders();
        $id = $this->createVideoDrmProvider('axinom')['body']['$id'];
        $path = '/project/videos/providers/axinom/' . $id;

        // Test for FAILURE

        $moved = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'widevineEndpoint' => 'https://example.org/widevine/AcquireLicense',
        ]);
        $this->assertSame(400, $moved['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $moved['body']['type']);
        $this->assertStringContainsString('"communicationKey" is required when changing an endpoint', $moved['body']['message']);

        // Another system's service is one more the key would be used for.
        $added = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'playreadyEndpoint' => self::VIDEO_PLAYREADY_ENDPOINT,
        ]);
        $this->assertSame(400, $added['headers']['status-code']);

        $this->assertSame([
            'communicationKeyId' => self::VIDEO_AXINOM_KEY_ID,
            'widevineEndpoint' => self::VIDEO_WIDEVINE_ENDPOINT,
        ], $this->getVideoDrmProvider($id)['options']);

        // Test for SUCCESS

        $given = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'widevineEndpoint' => 'https://example.org/widevine/AcquireLicense',
            'playreadyEndpoint' => self::VIDEO_PLAYREADY_ENDPOINT,
            'communicationKey' => self::VIDEO_AXINOM_KEY,
        ]);
        $this->assertSame(200, $given['headers']['status-code'], \json_encode($given['body']) ?: '');
        $this->assertNoVideoDrmProviderSecrets($given);
        $this->assertSame('https://example.org/widevine/AcquireLicense', $this->getVideoDrmProvider($id)['options']['widevineEndpoint']);

        // Sent again as it is stored, an endpoint is not changed.
        $same = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), [
            'widevineEndpoint' => 'https://example.org/widevine/AcquireLicense',
            'name' => 'Same services',
        ]);
        $this->assertSame(200, $same['headers']['status-code']);

        // A cleared endpoint points the key at no service, so clearing needs no key.
        $cleared = $this->client->call(Client::METHOD_PATCH, $path, $this->buildHeaders(), ['widevineEndpoint' => '']);
        $this->assertSame(200, $cleared['headers']['status-code']);

        $stored = $this->getVideoDrmProvider($id);
        $this->assertSame('Same services', $stored['name']);
        $this->assertTrue($stored['enabled']);
        $this->assertSame([
            'communicationKeyId' => self::VIDEO_AXINOM_KEY_ID,
            'playreadyEndpoint' => self::VIDEO_PLAYREADY_ENDPOINT,
        ], $stored['options']);
    }

    public function testUpdateVideoDrmProviderIncorrectType(): void
    {
        $this->clearVideoDrmProviders();
        $id = $this->createVideoDrmProvider('axinom')['body']['$id'];

        $response = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/clearkey/' . $id, $this->buildHeaders(), [
            'name' => 'Clear Key',
            'enabled' => false,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('video_drm_provider_incorrect_type', $response['body']['type']);

        $stored = $this->getVideoDrmProvider($id);
        $this->assertSame('Axinom', $stored['name']);
        $this->assertSame('axinom', $stored['provider']);
        $this->assertTrue($stored['enabled']);
    }

    public function testListVideoDrmProviders(): void
    {
        $this->clearVideoDrmProviders();
        $this->assertSame(201, $this->createVideoDrmProvider('axinom', ['name' => 'Tenant'])['headers']['status-code']);
        $this->assertSame(201, $this->createVideoDrmProvider('clearkey', ['name' => 'Development', 'enabled' => false])['headers']['status-code']);

        $this->assertSame(2, $this->countVideoDrmProviders());

        $enabled = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders(), [
            'queries' => [Query::equal('enabled', [true])->toString()],
        ]);
        $this->assertSame(['axinom'], \array_column($enabled['body']['providers'], 'provider'));
        $this->assertSame(1, $enabled['body']['total']);

        $byType = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders(), [
            'queries' => [Query::equal('provider', ['clearkey'])->toString()],
        ]);
        $this->assertSame(['clearkey'], \array_column($byType['body']['providers'], 'provider'));

        $searched = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders(), [
            'queries' => [Query::search('search', 'Development')->toString()],
        ]);
        $this->assertSame(['clearkey'], \array_column($searched['body']['providers'], 'provider'));

        $uncounted = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders(), ['total' => false]);
        $this->assertSame(0, $uncounted['body']['total']);
        $this->assertCount(2, $uncounted['body']['providers']);

        // What is never read back is nothing to filter on either.
        foreach (['credentials', 'options'] as $attribute) {
            $invalid = $this->client->call(Client::METHOD_GET, '/project/videos/providers', $this->buildHeaders(), [
                'queries' => [Query::equal($attribute, ['x'])->toString()],
            ]);
            $this->assertSame(400, $invalid['headers']['status-code'], $attribute);
        }
    }

    public function testVideoDrmProviderNotFound(): void
    {
        $response = $this->client->call(Client::METHOD_GET, '/project/videos/providers/unknown', $this->buildHeaders());
        $this->assertSame(404, $response['headers']['status-code']);
        $this->assertSame('video_drm_provider_not_found', $response['body']['type']);

        foreach (['axinom', 'clearkey'] as $type) {
            $update = $this->client->call(Client::METHOD_PATCH, '/project/videos/providers/' . $type . '/unknown', $this->buildHeaders(), ['name' => 'x']);
            $this->assertSame(404, $update['headers']['status-code'], $type);
            $this->assertSame('video_drm_provider_not_found', $update['body']['type'], $type);
        }

        $delete = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/unknown', $this->buildHeaders());
        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('video_drm_provider_not_found', $delete['body']['type']);
    }

    public function testDeleteVideoDrmProvider(): void
    {
        $this->clearVideoDrmProviders();
        $id = $this->createVideoDrmProvider('axinom')['body']['$id'];
        $other = $this->createVideoDrmProvider('clearkey')['body']['$id'];

        $deleted = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $id, $this->buildHeaders());
        $this->assertSame(204, $deleted['headers']['status-code']);

        $gone = $this->client->call(Client::METHOD_GET, '/project/videos/providers/' . $id, $this->buildHeaders());
        $this->assertSame(404, $gone['headers']['status-code']);

        $again = $this->client->call(Client::METHOD_DELETE, '/project/videos/providers/' . $id, $this->buildHeaders());
        $this->assertSame(404, $again['headers']['status-code']);

        // The other provider is untouched, and the type is free again.
        $this->assertSame($other, $this->getVideoDrmProvider($other)['$id']);
        $this->assertSame(1, $this->countVideoDrmProviders());
        $this->assertSame(201, $this->createVideoDrmProvider('axinom')['headers']['status-code']);
        $this->assertSame(2, $this->countVideoDrmProviders());
    }

    // =========================================================================
    // Helpers
    // =========================================================================

    protected function buildHeaders(bool $authenticated = true): array
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $headers;
    }

    protected function getProjectDocument(): array
    {
        return $this->client->call(Client::METHOD_GET, '/projects/'.$this->getProject()['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console='.$this->getRoot()['session'],
            'x-appwrite-response-format' => '1.9.4',
        ]);
    }

    protected function listPolicies(?array $queries = null, ?bool $total = null, bool $authenticated = true): mixed
    {
        $params = [];

        if ($queries !== null) {
            $params['queries'] = $queries;
        }

        if ($total !== null) {
            $params['total'] = $total;
        }

        return $this->client->call(Client::METHOD_GET, '/project/policies', $this->buildHeaders($authenticated), $params);
    }

    protected function getPolicy(string $policyId, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_GET, '/project/policies/'.$policyId, $this->buildHeaders($authenticated));
    }

    protected function updatePasswordDictionaryPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/password-dictionary', $this->buildHeaders($authenticated), [
            'enabled' => $enabled,
        ]);
    }

    protected function updatePasswordHistoryPolicy(?int $total, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/password-history', $this->buildHeaders($authenticated), [
            'total' => $total,
        ]);
    }

    /**
     * @param  array<string, bool|int>  $params
     */
    protected function updatePasswordStrengthPolicy(array $params, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/password-strength', $this->buildHeaders($authenticated), $params);
    }

    protected function resetPasswordStrengthPolicy(): void
    {
        $this->updatePasswordStrengthPolicy([
            'min' => 8,
            'uppercase' => false,
            'lowercase' => false,
            'number' => false,
            'symbols' => false,
        ]);
    }

    protected function updatePasswordPersonalDataPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/password-personal-data', $this->buildHeaders($authenticated), [
            'enabled' => $enabled,
        ]);
    }

    /**
     * @param  array<string, bool|int|string>  $params
     */
    protected function updatePasswordPwnedPolicy(array $params, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/password-pwned', $this->buildHeaders($authenticated), $params);
    }

    protected function resetPasswordPwnedPolicy(): void
    {
        $this->updatePasswordPwnedPolicy([
            'enabled' => true,
            'sessions' => false,
            'users' => false,
        ]);
    }

    protected function updateSessionAlertPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/session-alert', $this->buildHeaders($authenticated), [
            'enabled' => $enabled,
        ]);
    }

    protected function updateDenyRealtimeGuestsPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/deny-realtime-guests', $this->buildHeaders($authenticated), [
            'enabled' => $enabled,
        ]);
    }

    protected function updateSessionDurationPolicy(int $duration, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/session-duration', $this->buildHeaders($authenticated), [
            'duration' => $duration,
        ]);
    }

    protected function updateSessionInvalidationPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/session-invalidation', $this->buildHeaders($authenticated), [
            'enabled' => $enabled,
        ]);
    }

    protected function updateSessionLimitPolicy(?int $total, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/session-limit', $this->buildHeaders($authenticated), [
            'total' => $total,
        ]);
    }

    protected function updateUserLimitPolicy(?int $total, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/user-limit', $this->buildHeaders($authenticated), [
            'total' => $total,
        ]);
    }

    /**
     * @param  array<string, bool>  $params
     */
    protected function updateMembershipPrivacyPolicy(array $params, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/membership-privacy', $this->buildHeaders($authenticated), $params);
    }

    // Update prefs tests

    public function testUpdatePrefs(): void
    {
        $response = $this->updatePrefs([
            'funcKey1' => 'funcValue1',
            'funcKey2' => 'funcValue2',
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('funcValue1', $response['body']['funcKey1']);
        $this->assertSame('funcValue2', $response['body']['funcKey2']);

        // Cleanup
        $this->updatePrefs([]);
    }

    public function testUpdatePrefsReplace(): void
    {
        $response = $this->updatePrefs(['alpha' => 'a', 'beta' => 'b']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['alpha' => 'a', 'beta' => 'b'], $response['body']);

        // Replace with new prefs; previous keys are dropped
        $response = $this->updatePrefs(['gamma' => 'g']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['gamma' => 'g'], $response['body']);

        $response = $this->getPrefs();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['gamma' => 'g'], $response['body']);

        // Cleanup
        $this->updatePrefs([]);
    }

    public function testUpdatePrefsNested(): void
    {
        $prefs = [
            'theme' => 'dark',
            'notifications' => ['email' => true, 'push' => false],
            'columns' => ['name', 'status'],
            'limit' => 25,
        ];

        $response = $this->updatePrefs($prefs);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($prefs, $response['body']);

        $response = $this->getPrefs();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($prefs, $response['body']);

        // Cleanup
        $this->updatePrefs([]);
    }

    public function testUpdatePrefsEmpty(): void
    {
        $response = $this->updatePrefs(['toRemove' => 'value']);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('value', $response['body']['toRemove']);

        // Clear all prefs
        $response = $this->updatePrefs([]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']);

        $response = $this->getPrefs();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame([], $response['body']);
    }

    public function testUpdatePrefsIdempotent(): void
    {
        $prefs = ['stable' => true, 'env' => 'production'];

        $first = $this->updatePrefs($prefs);
        $this->assertSame(200, $first['headers']['status-code']);

        $second = $this->updatePrefs($prefs);
        $this->assertSame(200, $second['headers']['status-code']);

        $this->assertSame($first['body'], $second['body']);

        // Cleanup
        $this->updatePrefs([]);
    }

    public function testUpdatePrefsWithoutAuthentication(): void
    {
        $response = $this->updatePrefs(['unauthorized' => true], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdatePrefsInvalidType(): void
    {
        $response = $this->updatePrefs('bad-string');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePrefsInvalidKeepsPrevious(): void
    {
        $response = $this->updatePrefs(['theme' => 'dark']);

        $this->assertSame(200, $response['headers']['status-code']);

        foreach (['$id' => 5, '$permissions' => 'invalid'] as $key => $value) {
            $response = $this->updatePrefs(['theme' => 'light', $key => $value]);

            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);

            $response = $this->getPrefs();

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(['theme' => 'dark'], $response['body']);
        }
    }

    public function testUpdatePrefsMissing(): void
    {
        $response = $this->client->call(Client::METHOD_PUT, '/project/prefs', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdatePrefsTooLarge(): void
    {
        $response = $this->updatePrefs(['data' => \str_repeat('a', 65536)]);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    // Get prefs tests

    public function testGetPrefs(): void
    {
        $response = $this->updatePrefs(['theme' => 'light']);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->getPrefs();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['theme' => 'light'], $response['body']);

        // Cleanup
        $this->updatePrefs([]);
    }

    public function testGetPrefsEmptyObject(): void
    {
        $response = $this->updatePrefs([]);
        $this->assertSame(200, $response['headers']['status-code']);

        // Empty prefs serialize as a JSON object, not an array
        $response = $this->getPrefs(decode: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('{}', $response['body']);
    }

    public function testGetPrefsWithoutAuthentication(): void
    {
        $response = $this->getPrefs(false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // Project model

    public function testUpdatePrefsProjectModel(): void
    {
        $response = $this->updatePrefs(['theme' => 'dark']);
        $this->assertSame(200, $response['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_GET, '/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(['theme' => 'dark'], $response['body']['prefs']);

        // Cleanup
        $this->updatePrefs([]);

        $response = $this->client->call(Client::METHOD_GET, '/project', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [], false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('"prefs":{}', $response['body']);
    }

    // Helpers

    protected function updatePrefs(mixed $prefs, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/prefs', $headers, [
            'prefs' => $prefs,
        ]);
    }

    protected function getPrefs(bool $authenticated = true, bool $decode = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/prefs', $headers, [], $decode);
    }

    protected static array $protocols = ['rest', 'graphql', 'websocket'];

    // Success flow

    public function testDisableProtocol(): void
    {
        foreach (self::$protocols as $protocol) {
            $response = $this->updateProtocolStatus($protocol, false);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(false, $this->switches($response, 'protocols')[$protocol]);
        }

        // Cleanup
        foreach (self::$protocols as $protocol) {
            $this->updateProtocolStatus($protocol, true);
        }
    }

    public function testEnableProtocol(): void
    {
        // Disable first
        foreach (self::$protocols as $protocol) {
            $this->updateProtocolStatus($protocol, false);
        }

        // Re-enable
        foreach (self::$protocols as $protocol) {
            $response = $this->updateProtocolStatus($protocol, true);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(true, $this->switches($response, 'protocols')[$protocol]);
        }
    }

    public function testDisableProtocolIdempotent(): void
    {
        $first = $this->updateProtocolStatus('rest', false);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(false, $this->switches($first, 'protocols')['rest']);

        $second = $this->updateProtocolStatus('rest', false);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(false, $this->switches($second, 'protocols')['rest']);

        // Cleanup
        $this->updateProtocolStatus('rest', true);
    }

    public function testEnableProtocolIdempotent(): void
    {
        $first = $this->updateProtocolStatus('rest', true);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $this->switches($first, 'protocols')['rest']);

        $second = $this->updateProtocolStatus('rest', true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $this->switches($second, 'protocols')['rest']);
    }

    public function testDisabledRestBlocksClientRequest(): void
    {
        $this->updateProtocolStatus('rest', false);

        $response = $this->client->call(Client::METHOD_GET, '/locale/countries', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('general_api_disabled', $response['body']['type']);

        // Cleanup
        $this->updateProtocolStatus('rest', true);
    }

    public function testEnabledRestAllowsClientRequest(): void
    {
        $this->updateProtocolStatus('rest', false);
        $this->updateProtocolStatus('rest', true);

        $response = $this->client->call(Client::METHOD_GET, '/locale/countries', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
    }

    public function testDisabledGraphqlBlocksClientRequest(): void
    {
        $this->updateProtocolStatus('graphql', false);

        $response = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'query' => '{ localeListCountries { total } }',
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('general_api_disabled', $response['body']['type']);

        // Cleanup
        $this->updateProtocolStatus('graphql', true);
    }

    public function testDisableOneProtocolDoesNotAffectOther(): void
    {
        $this->updateProtocolStatus('graphql', false);

        // REST should still work
        $response = $this->client->call(Client::METHOD_GET, '/locale/countries', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(200, $response['headers']['status-code']);

        // Cleanup
        $this->updateProtocolStatus('graphql', true);
    }

    public function testDisabledRestBlocksAllServiceEndpoints(): void
    {
        $endpoints = [
            'account'    => '/account',
            'teams'      => '/teams',
            'databases'  => '/databases',
            'storage'    => '/storage/buckets',
            'functions'  => '/functions',
            'sites'      => '/sites',
            'locale'     => '/locale',
            'health'     => '/health',
            'users'      => '/users',
            'messaging'  => '/messaging/providers',
            'migrations' => '/migrations',
        ];

        $this->updateProtocolStatus('rest', false);

        foreach ($endpoints as $service => $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            $this->assertSame(403, $response['headers']['status-code'], 'Disabled REST protocol should block ' . $service . ' endpoint (got ' . $response['headers']['status-code'] . ')');
            $this->assertSame('general_api_disabled', $response['body']['type'], 'Disabled REST protocol should return general_api_disabled for ' . $service);
        }

        // Cleanup
        $this->updateProtocolStatus('rest', true);
    }

    public function testReenabledRestAllowsAllServiceEndpoints(): void
    {
        $endpoints = [
            'teams'      => '/teams',
            'databases'  => '/databases',
            'functions'  => '/functions',
            'locale'     => '/locale',
        ];

        $this->updateProtocolStatus('rest', false);
        $this->updateProtocolStatus('rest', true);

        foreach ($endpoints as $service => $path) {
            $response = $this->client->call(Client::METHOD_GET, $path, array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertNotEquals(403, $response['headers']['status-code'], 'Re-enabled REST protocol should not block ' . $service . ' endpoint');
        }
    }

    public function testDisabledGraphqlBlocksMutationRequest(): void
    {
        $this->updateProtocolStatus('graphql', false);

        $response = $this->client->call(Client::METHOD_POST, '/graphql', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'query' => 'mutation { teamsCreate(teamId: "unique()", name: "Test") { _id } }',
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('general_api_disabled', $response['body']['type']);

        // Cleanup
        $this->updateProtocolStatus('graphql', true);
    }

    public function testProtocolsResponseModel(): void
    {
        $response = $this->updateProtocolStatus('rest', false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        $this->assertEqualsCanonicalizing(self::$protocols, \array_keys($this->switches($response, 'protocols')));

        // Cleanup
        $this->updateProtocolStatus('rest', true);
    }

    // Failure flow

    public function testUpdateProtocolWithoutAuthentication(): void
    {
        $response = $this->updateProtocolStatus('rest', false, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateProtocolInvalidProtocolId(): void
    {
        $response = $this->updateProtocolStatus('invalid', false);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateProtocolEmptyProtocolId(): void
    {
        $response = $this->updateProtocolStatus('', false);

        $this->assertSame(404, $response['headers']['status-code']);
    }

    // Backwards compatibility

    public function testUpdateProtocolLegacyStatusPath(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders());

        // Disable via the legacy `/status` alias
        $response = $this->client->call(Client::METHOD_PATCH, '/project/protocols/rest/status', $headers, [
            'enabled' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(false, $response['body']['protocolStatusForRest']);

        // Re-enable via the legacy `/status` alias
        $response = $this->client->call(Client::METHOD_PATCH, '/project/protocols/rest/status', $headers, [
            'enabled' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['protocolStatusForRest']);
    }

    // Helpers

    /**
     * Whether each auth method, protocol or service of a project's answer is enabled, by ID.
     *
     * @return array<string, bool>
     */
    protected function switches(array $response, string $map): array
    {
        return \array_column($response['body'][$map], 'enabled', '$id');
    }

    protected function updateProtocolStatus(string $protocolId, bool $enabled, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PATCH, '/project/protocols/' . $protocolId, $headers, [
            'enabled' => $enabled,
        ]);
    }

    // The ProjectCustom trait reuses the same project across tests in a class.
    // Since the SMTP PATCH endpoint is additive (unset fields are preserved),
    // state leaks across tests. Reset to a known-good, maildev-compatible
    // configuration before each test so tests that don't specify credentials
    // still connect cleanly.
    #[Before(priority: -1)]
    protected function resetProjectSMTP(): void
    {
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'user',
            password: 'password',
            enabled: false,
        );
    }

    // Update SMTP status tests

    public function testUpdateSMTPStatusEnable(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $response['body']['smtpEnabled']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPStatusDisable(): void
    {
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );

        $response = $this->updateSMTP(enabled: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(false, $response['body']['smtpEnabled']);
    }

    public function testUpdateSMTPStatusEnableIdempotent(): void
    {
        $first = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $first['body']['smtpEnabled']);

        $second = $this->updateSMTP(enabled: true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $second['body']['smtpEnabled']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPStatusDisableIdempotent(): void
    {
        $first = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(false, $first['body']['smtpEnabled']);

        $second = $this->updateSMTP(enabled: false);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(false, $second['body']['smtpEnabled']);
    }

    public function testUpdateSMTPStatusResponseModel(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'user',
            password: 'password',
            enabled: true,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        $this->assertArrayHasKey('smtpEnabled', $response['body']);
        $this->assertArrayHasKey('smtpSenderName', $response['body']);
        $this->assertArrayHasKey('smtpSenderEmail', $response['body']);
        $this->assertArrayHasKey('smtpReplyToEmail', $response['body']);
        $this->assertArrayHasKey('smtpReplyToName', $response['body']);
        $this->assertArrayHasKey('smtpHost', $response['body']);
        $this->assertArrayHasKey('smtpPort', $response['body']);
        $this->assertArrayHasKey('smtpUsername', $response['body']);
        $this->assertArrayHasKey('smtpPassword', $response['body']);
        // smtpPassword is write-only: the stored password must never leak in responses
        $this->assertSame('', $response['body']['smtpPassword']);
        $this->assertArrayHasKey('smtpSecure', $response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPStatusWithoutAuthentication(): void
    {
        $response = $this->updateSMTP(enabled: true, authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // Update SMTP tests

    public function testUpdateSMTPCredentials(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(true, $response['body']['smtpEnabled']);
        $this->assertSame('Test Sender', $response['body']['smtpSenderName']);
        $this->assertSame('sender@example.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
        $this->assertSame(1025, $response['body']['smtpPort']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPWithOptionalReplyTo(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Full Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            replyToEmail: 'reply@example.com',
            replyToName: 'Full Reply',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);
        $this->assertSame('Full Sender', $response['body']['smtpSenderName']);
        $this->assertSame('sender@example.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('reply@example.com', $response['body']['smtpReplyToEmail']);
        $this->assertSame('Full Reply', $response['body']['smtpReplyToName']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
        $this->assertSame(1025, $response['body']['smtpPort']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPOverwritesPreviousSettings(): void
    {
        $this->updateSMTP(
            senderName: 'First Sender',
            senderEmail: 'first@example.com',
            host: 'maildev',
            port: 1025,
        );

        $response = $this->updateSMTP(
            senderName: 'Second Sender',
            senderEmail: 'second@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Second Sender', $response['body']['smtpSenderName']);
        $this->assertSame('second@example.com', $response['body']['smtpSenderEmail']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPEnablesSMTP(): void
    {
        // Ensure SMTP is disabled
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPResponseModel(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'user',
            password: 'password',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        $this->assertArrayHasKey('smtpEnabled', $response['body']);
        $this->assertArrayHasKey('smtpSenderName', $response['body']);
        $this->assertArrayHasKey('smtpSenderEmail', $response['body']);
        $this->assertArrayHasKey('smtpReplyToEmail', $response['body']);
        $this->assertArrayHasKey('smtpReplyToName', $response['body']);
        $this->assertArrayHasKey('smtpHost', $response['body']);
        $this->assertArrayHasKey('smtpPort', $response['body']);
        $this->assertArrayHasKey('smtpUsername', $response['body']);
        $this->assertArrayHasKey('smtpPassword', $response['body']);
        // smtpPassword is write-only: the stored password must never leak in responses
        $this->assertSame('', $response['body']['smtpPassword']);
        $this->assertArrayHasKey('smtpSecure', $response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPWithoutAuthentication(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            authenticated: false,
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateSMTPInvalidSenderEmail(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'not-an-email',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPEmptySenderName(): void
    {
        // Empty sender name is valid — an address may carry no display name.
        $response = $this->updateSMTP(
            senderName: '',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['smtpSenderName']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPEmptySenderEmail(): void
    {
        // Empty senderEmail clears the stored value; connection test is skipped when
        // there is no valid From address, so this is accepted even without enabled=false.
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: '',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['smtpSenderEmail']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPEmptyHost(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: '',
            port: 1025,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPInvalidHost(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'https://myhost.com/v1',
            port: 1025,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPInvalidReplyToEmail(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            replyToEmail: 'not-an-email',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPReplyToEmailCanBeCleared(): void
    {
        // Step 1: Set a custom replyToEmail.
        $set = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            replyToEmail: 'reply@example.com',
        );
        $this->assertSame(200, $set['headers']['status-code']);
        $this->assertSame('reply@example.com', $set['body']['smtpReplyToEmail']);

        // Step 2: Clear it with an empty string.
        $clear = $this->updateSMTP(replyToEmail: '');
        $this->assertSame(200, $clear['headers']['status-code']);
        $this->assertSame('', $clear['body']['smtpReplyToEmail']);

        // Step 3: Verify the cleared value persists.
        $verify = $this->updateSMTP();
        $this->assertSame(200, $verify['headers']['status-code']);
        $this->assertSame('', $verify['body']['smtpReplyToEmail']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPSenderEmailCanBeClearedWhenDisabled(): void
    {
        // Step 1: Configure SMTP with a sender email, then disable it.
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        // Step 2: Clear senderEmail while keeping SMTP disabled.
        // enabled=false skips the connection check so empty senderEmail is valid.
        $clear = $this->updateSMTP(
            senderEmail: '',
            enabled: false,
        );
        $this->assertSame(200, $clear['headers']['status-code']);
        $this->assertSame('', $clear['body']['smtpSenderEmail']);

        // Step 3: Verify the cleared value persists.
        $verify = $this->updateSMTP(enabled: false);
        $this->assertSame(200, $verify['headers']['status-code']);
        $this->assertSame('', $verify['body']['smtpSenderEmail']);
    }

    public function testUpdateSMTPInvalidSecure(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            secure: 'invalid',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPSenderNameMinLength(): void
    {
        $response = $this->updateSMTP(
            senderName: 'A',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('A', $response['body']['smtpSenderName']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPSenderNameMaxLength(): void
    {
        $name = str_repeat('a', 256);
        $response = $this->updateSMTP(
            senderName: $name,
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($name, $response['body']['smtpSenderName']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPSenderNameTooLong(): void
    {
        $response = $this->updateSMTP(
            senderName: str_repeat('a', 257),
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPUsernameMinLength(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'u',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('u', $response['body']['smtpUsername']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPUsernameMaxLength(): void
    {
        $username = str_repeat('a', 256);
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: $username,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($username, $response['body']['smtpUsername']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPUsernameTooLong(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: str_repeat('a', 257),
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPUsernameEmpty(): void
    {
        // Empty string clears a previously-set username (no-auth SMTP).
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: '',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['smtpUsername']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPPasswordMinLength(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: 'p',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        // smtpPassword is write-only: the accepted password must not be echoed back
        $this->assertSame('', $response['body']['smtpPassword']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPPasswordMaxLength(): void
    {
        $password = str_repeat('a', 256);
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: $password,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        // smtpPassword is write-only: the accepted password must not be echoed back
        $this->assertSame('', $response['body']['smtpPassword']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPPasswordTooLong(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: str_repeat('a', 257),
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateSMTPPasswordEmpty(): void
    {
        // Empty string clears a previously-set password (no-auth SMTP).
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: '',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        // smtpPassword is write-only and never echoed back.
        $this->assertSame('', $response['body']['smtpPassword']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPCredentialsCanBeCleared(): void
    {
        // Step 1: Set username and password.
        $set = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'myuser',
            password: 'mypassword',
        );
        $this->assertSame(200, $set['headers']['status-code']);
        $this->assertSame('myuser', $set['body']['smtpUsername']);

        // Step 2: Clear both credentials by passing empty strings.
        $clear = $this->updateSMTP(
            username: '',
            password: '',
        );
        $this->assertSame(200, $clear['headers']['status-code']);
        $this->assertSame('', $clear['body']['smtpUsername']);
        // smtpPassword is write-only and never echoed back regardless.
        $this->assertSame('', $clear['body']['smtpPassword']);

        // Step 3: Verify the cleared username persists (a no-params PATCH must not restore it).
        $verify = $this->updateSMTP();
        $this->assertSame(200, $verify['headers']['status-code']);
        $this->assertSame('', $verify['body']['smtpUsername']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPWithoutSecure(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['smtpSecure']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPInvalidConnectionEnabled(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'localhost',
            port: 12345,
            password: 'password',
            enabled: true,
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('project_smtp_config_invalid', $response['body']['type']);
    }

    public function testUpdateSMTPPrivateHost(): void
    {
        // Outside the dev allowlist of internal addresses
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: '169.254.169.254',
            port: 25,
            password: 'password',
            enabled: true,
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('project_smtp_config_invalid', $response['body']['type']);
        $this->assertStringContainsString('private or reserved', $response['body']['message']);

        // Without an explicit enable the configuration is stored, not enabled
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: '169.254.169.254',
            port: 25,
            password: 'password',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPRefusedCredentialsDoNotEchoServer(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            username: 'user',
            password: 'password',
            secure: 'ssl',
            enabled: true,
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('project_smtp_config_invalid', $response['body']['type']);
        $this->assertStringStartsWith('Could not connect to SMTP server maildev:1025', $response['body']['message']);
    }

    public function testCreateSMTPTestPrivateHost(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $response = $this->client->call(Client::METHOD_POST, '/project/smtp/tests', $headers, [
            'emails' => ['recipient@example.com'],
            'senderName' => 'Sender',
            'senderEmail' => 'sender@example.com',
            'host' => '169.254.169.254',
            'port' => 25,
        ]);

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
        $this->assertStringContainsString('private or reserved', $response['body']['message']);
    }

    public function testUpdateSMTPInvalidConnectionDisabled(): void
    {
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'localhost',
            port: 12345,
            password: 'password',
            enabled: false,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);
        $this->assertSame('Test', $response['body']['smtpSenderName']);
        $this->assertSame('sender@example.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('localhost', $response['body']['smtpHost']);
        $this->assertSame(12345, $response['body']['smtpPort']);
    }

    public function testUpdateSMTPLegacyReplyToAndResponseFormat(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders());

        // Legacy client sends `replyTo` (not `replyToEmail`). Request filter maps it.
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            $headers,
            [
                'enabled' => true,
                'senderName' => 'Legacy Sender',
                'senderEmail' => 'legacy-sender@example.com',
                'host' => 'maildev',
                'port' => 1025,
                'replyTo' => 'legacy-reply@example.com',
            ],
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);
        $this->assertSame('Legacy Sender', $response['body']['smtpSenderName']);
        $this->assertSame('legacy-sender@example.com', $response['body']['smtpSenderEmail']);

        // Response filter must expose smtpReplyTo and strip smtpReplyToEmail / smtpReplyToName.
        $this->assertArrayHasKey('smtpReplyTo', $response['body']);
        $this->assertArrayNotHasKey('smtpReplyToEmail', $response['body']);
        $this->assertArrayNotHasKey('smtpReplyToName', $response['body']);
        $this->assertSame('legacy-reply@example.com', $response['body']['smtpReplyTo']);

        // Sanity-check: a modern (non-legacy) read sees the new field names.
        $modern = $this->updateSMTP(enabled: true);
        $this->assertArrayHasKey('smtpReplyToEmail', $modern['body']);
        $this->assertSame('legacy-reply@example.com', $modern['body']['smtpReplyToEmail']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestLegacyInlineParams(): void
    {
        // Seed the project with a distinct SMTP config so we can prove the
        // inline (1.9.1-style) params take precedence over project config.
        $this->updateSMTP(
            senderName: 'Project Sender',
            senderEmail: 'project-sender@example.com',
            host: 'maildev',
            port: 1025,
            replyToEmail: 'project-reply@example.com',
            replyToName: 'Project Reply',
            enabled: false,
        );

        $recipient = 'legacy-smtp-' . \uniqid() . '@appwrite.io';

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.1',
        ], $this->getHeaders());

        $response = $this->client->call(
            Client::METHOD_POST,
            '/project/smtp/tests',
            $headers,
            [
                'emails' => [$recipient],
                'senderName' => 'Inline Legacy Sender',
                'senderEmail' => 'inline-legacy@appwrite.io',
                'replyTo' => 'inline-legacy-reply@appwrite.io',
                'host' => 'maildev',
                'port' => 1025,
                'username' => 'user',
                'password' => 'password',
            ],
        );

        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Verify the email was sent using the inline params (not project SMTP).
        $email = $this->getLastEmailByAddress($recipient, function ($email) {
            $this->assertSame('Custom SMTP email sample', $email['subject']);
        });

        $this->assertSame('inline-legacy@appwrite.io', $email['from'][0]['address']);
        $this->assertSame('Inline Legacy Sender', $email['from'][0]['name']);
        $this->assertSame('inline-legacy-reply@appwrite.io', $email['replyTo'][0]['address']);
        $this->assertSame('Inline Legacy Sender', $email['replyTo'][0]['name']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPBackwardsCompatibilityDisable(): void
    {
        // First enable SMTP
        $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );

        // Use the deprecated enabled=false parameter to disable
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);
    }

    public function testUpdateSMTPRequiredFieldsOptionalAfterConfigured(): void
    {
        // Seed with a known configuration so required fields (host, port, senderEmail) are stored.
        $this->updateSMTP(
            senderName: 'Initial Sender',
            senderEmail: 'initial@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );

        // Partial update: only update senderName, omitting host/port/senderEmail.
        // Required fields should not be re-required because they are already stored.
        $response = $this->updateSMTP(senderName: 'Updated Sender');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Updated Sender', $response['body']['smtpSenderName']);
        $this->assertSame('initial@example.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
        $this->assertSame(1025, $response['body']['smtpPort']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPAllParamsOptionalAfterConfigured(): void
    {
        // Seed a configuration so all fields are stored.
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: true,
        );

        // Issue a PATCH with no params at all. Once previously configured, this must succeed.
        $response = $this->updateSMTP();

        $this->assertSame(200, $response['headers']['status-code']);
        // Previously-set values are preserved
        $this->assertSame('Test Sender', $response['body']['smtpSenderName']);
        $this->assertSame('sender@example.com', $response['body']['smtpSenderEmail']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
        $this->assertSame(1025, $response['body']['smtpPort']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testUpdateSMTPEnabledTrueWithInvalidCredentials(): void
    {
        // Explicitly enabling SMTP with unreachable host/port must throw.
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'localhost',
            port: 12345,
            password: 'password',
            enabled: true,
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('project_smtp_config_invalid', $response['body']['type']);
    }

    public function testUpdateSMTPEnabledFalseWithInvalidCredentials(): void
    {
        // enabled=false means SMTP is not in use, so invalid credentials must be accepted.
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'localhost',
            port: 12345,
            password: 'password',
            enabled: false,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);
        $this->assertSame('localhost', $response['body']['smtpHost']);
        $this->assertSame(12345, $response['body']['smtpPort']);

        // Cleanup (restore valid disabled config)
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: 'password',
            enabled: false,
        );
    }

    public function testUpdateSMTPEnabledNullWithInvalidCredentialsDoesNotThrow(): void
    {
        // Ensure SMTP is currently disabled so we aren't enforcing validation on an enabled config.
        $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        // With enabled omitted (null) and invalid credentials, the request must not throw.
        // SMTP remains disabled because the credentials could not be validated.
        $response = $this->updateSMTP(
            senderName: 'Test',
            senderEmail: 'sender@example.com',
            host: 'localhost',
            port: 12345,
            password: 'password',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);

        // Cleanup (restore valid disabled config)
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            password: 'password',
            enabled: false,
        );
    }

    public function testUpdateSMTPEnabledNullWithValidCredentialsAutoEnables(): void
    {
        // Start from a disabled state.
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        // With enabled omitted (null) and valid credentials, SMTP must be auto-enabled.
        $response = $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    /**
     * @return iterable<string, array{string}>
     */
    public static function passwordProvider(): iterable
    {
        yield 'ordinary password' => ['password'];
        yield 'zero password' => ['0'];
    }

    #[DataProvider('passwordProvider')]
    public function testUpdateSMTPServerChangeRequiresPassword(string $password): void
    {
        $response = $this->updateSMTP(password: $password, enabled: false);
        $this->assertSame(200, $response['headers']['status-code']);

        /**
         * Test for FAILURE
         */
        foreach ([['host' => 'localhost'], ['port' => 2525], ['secure' => 'tls']] as $change) {
            $response = $this->updateSMTP(
                host: $change['host'] ?? null,
                port: $change['port'] ?? null,
                secure: $change['secure'] ?? null,
                enabled: false,
            );

            $this->assertSame(400, $response['headers']['status-code'], \json_encode($change));
            $this->assertSame('general_argument_invalid', $response['body']['type']);
        }

        $project = $this->updateSMTP(enabled: false);
        $this->assertSame('maildev', $project['body']['smtpHost']);
        $this->assertSame(1025, $project['body']['smtpPort']);
        $this->assertSame('', $project['body']['smtpSecure']);

        /**
         * Test for SUCCESS
         */
        $response = $this->updateSMTP(
            senderName: 'Same Server',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Same Server', $response['body']['smtpSenderName']);

        $response = $this->updateSMTP(
            host: 'localhost',
            password: 'password',
            enabled: false,
        );
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('localhost', $response['body']['smtpHost']);

        $this->updateSMTP(password: '', enabled: false);
        $response = $this->updateSMTP(
            host: 'maildev',
            enabled: false,
        );
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('maildev', $response['body']['smtpHost']);
    }

    // Create SMTP test tests

    public function testCreateSMTPTest(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $response = $this->createSMTPTest(['recipient@example.com']);

        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestMultipleRecipients(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $response = $this->createSMTPTest([
            'recipient1@example.com',
            'recipient2@example.com',
            'recipient3@example.com',
        ]);

        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestWhenSMTPDisabled(): void
    {
        // Ensure SMTP is disabled
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
            enabled: false,
        );

        $response = $this->createSMTPTest(['recipient@example.com']);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateSMTPTestWithoutAuthentication(): void
    {
        $response = $this->createSMTPTest(['recipient@example.com'], false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateSMTPTestEmptyEmails(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $response = $this->createSMTPTest([]);

        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestInvalidEmail(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $response = $this->createSMTPTest(['not-an-email']);

        $this->assertSame(400, $response['headers']['status-code']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestExceedsMaxEmails(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $emails = [];
        for ($i = 1; $i <= 11; $i++) {
            $emails[] = "recipient{$i}@example.com";
        }

        $response = $this->createSMTPTest($emails);

        $this->assertSame(400, $response['headers']['status-code']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testCreateSMTPTestMaxEmails(): void
    {
        // First configure SMTP
        $this->updateSMTP(
            senderName: 'Test Sender',
            senderEmail: 'sender@example.com',
            host: 'maildev',
            port: 1025,
        );

        $emails = [];
        for ($i = 1; $i <= 10; $i++) {
            $emails[] = "recipient{$i}@example.com";
        }

        $response = $this->createSMTPTest($emails);

        $this->assertSame(204, $response['headers']['status-code']);
        $this->assertEmpty($response['body']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    // Integration tests

    public function testCreateSMTPTestEmailDelivery(): void
    {
        $senderName = 'SMTP Test Sender';
        $senderEmail = 'smtptest@appwrite.io';
        $replyToEmail = 'smtpreply@appwrite.io';
        $replyToName = 'SMTP Reply Team';
        $recipientEmail = 'smtpdelivery-' . \uniqid() . '@appwrite.io';

        // Configure SMTP with reply-to and auth credentials
        $response = $this->updateSMTP(
            senderName: $senderName,
            senderEmail: $senderEmail,
            host: 'maildev',
            port: 1025,
            replyToEmail: $replyToEmail,
            replyToName: $replyToName,
            username: 'user',
            password: 'password',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);

        // Trigger test email
        $response = $this->createSMTPTest([$recipientEmail]);

        $this->assertSame(204, $response['headers']['status-code']);

        // Verify email arrived via maildev
        $email = $this->getLastEmailByAddress($recipientEmail, function ($email) {
            $this->assertSame('Custom SMTP email sample', $email['subject']);
        });

        $this->assertSame($senderEmail, $email['from'][0]['address']);
        $this->assertSame($senderName, $email['from'][0]['name']);
        $this->assertSame($replyToEmail, $email['replyTo'][0]['address']);
        $this->assertSame($replyToName, $email['replyTo'][0]['name']);
        $this->assertSame('Custom SMTP email sample', $email['subject']);
        $this->assertStringContainsStringIgnoringCase('working correctly', $email['text']);
        $this->assertStringContainsStringIgnoringCase('working correctly', $email['html']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    public function testMagicURLLoginUsesCustomSMTP(): void
    {
        $senderName = 'Custom Auth Mailer';
        $senderEmail = 'authmailer@appwrite.io';
        $recipientEmail = 'magicurl-' . \uniqid() . '@appwrite.io';

        // Configure custom SMTP with auth credentials
        $response = $this->updateSMTP(
            senderName: $senderName,
            senderEmail: $senderEmail,
            host: 'maildev',
            port: 1025,
            username: 'user',
            password: 'password',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['smtpEnabled']);

        // Trigger MagicURL login as a client (no auth headers needed)
        $response = $this->client->call(Client::METHOD_POST, '/account/tokens/magic-url', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], [
            'userId' => Id::unique(),
            'email' => $recipientEmail,
        ]);

        $this->assertSame(201, $response['headers']['status-code']);

        // Verify the email arrived with custom SMTP sender details
        $email = $this->getLastEmailByAddress($recipientEmail, function ($email) {
            $this->assertStringContainsString('Login', $email['subject']);
        });

        $this->assertSame($senderEmail, $email['from'][0]['address']);
        $this->assertSame($senderName, $email['from'][0]['name']);
        $this->assertSame($this->getProject()['name'] . ' Login', $email['subject']);

        // Cleanup
        $this->updateSMTP(enabled: false);
    }

    // Helpers

    protected function updateSMTP(
        ?string $senderName = null,
        ?string $senderEmail = null,
        ?string $host = null,
        ?int $port = null,
        ?string $replyToEmail = null,
        ?string $replyToName = null,
        ?string $username = null,
        ?string $password = null,
        ?string $secure = null,
        ?bool $enabled = null,
        bool $authenticated = true,
    ): mixed {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        $params = [];

        foreach (['senderName', 'senderEmail', 'host', 'port', 'replyToEmail', 'replyToName', 'username', 'password', 'secure', 'enabled'] as $key) {
            if (!\is_null(${$key})) {
                $params[$key] = ${$key};
            }
        }

        return $this->client->call(Client::METHOD_PATCH, '/project/smtp', $headers, $params);
    }

    /**
     * @param array<string> $emails
     */
    protected function createSMTPTest(array $emails, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/smtp/tests', $headers, [
            'emails' => $emails,
        ]);
    }

    /**
     * Optional services that can be toggled.
     */
    protected static array $optionalServices = [
        'account',
        'avatars',
        'databases',
        'tablesdb',
        'locale',
        'health',
        'project',
        'storage',
        'teams',
        'users',
        'vcs',
        'sites',
        'functions',
        'proxy',
        'migrations',
        'messaging',
    ];

    // Success flow

    public function testDisableService(): void
    {
        foreach (self::$optionalServices as $service) {
            $response = $this->updateServiceStatus($service, false);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(false, $this->switches($response, 'services')[$service]);
        }

        // Cleanup
        foreach (self::$optionalServices as $service) {
            $this->updateServiceStatus($service, true);
        }
    }

    public function testEnableService(): void
    {
        // Disable first
        foreach (self::$optionalServices as $service) {
            $this->updateServiceStatus($service, false);
        }

        // Re-enable
        foreach (self::$optionalServices as $service) {
            $response = $this->updateServiceStatus($service, true);

            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertNotEmpty($response['body']['$id']);
            $this->assertSame(true, $this->switches($response, 'services')[$service]);
        }
    }

    public function testDisableServiceIdempotent(): void
    {
        $first = $this->updateServiceStatus('teams', false);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(false, $this->switches($first, 'services')['teams']);

        $second = $this->updateServiceStatus('teams', false);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(false, $this->switches($second, 'services')['teams']);

        // Cleanup
        $this->updateServiceStatus('teams', true);
    }

    public function testEnableServiceIdempotent(): void
    {
        $first = $this->updateServiceStatus('teams', true);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $this->switches($first, 'services')['teams']);

        $second = $this->updateServiceStatus('teams', true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $this->switches($second, 'services')['teams']);
    }

    public function testDisabledServiceBlocksClientRequest(): void
    {
        $this->updateServiceStatus('teams', false);

        $response = $this->client->call(Client::METHOD_GET, '/teams', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ]);

        $this->assertSame(403, $response['headers']['status-code']);
        $this->assertSame('general_service_disabled', $response['body']['type']);

        // Cleanup
        $this->updateServiceStatus('teams', true);
    }

    public function testDisabledTeamsBlocksTeamPhotoRoutes(): void
    {
        $this->updateServiceStatus('teams', false);

        $path = '/avatars/teams/' . Id::unique() . '/photo';
        foreach ([Client::METHOD_GET, Client::METHOD_PUT, Client::METHOD_DELETE] as $method) {
            $response = $this->client->call($method, $path, [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            $this->assertSame(403, $response['headers']['status-code'], $method . ' ' . $path);
            $this->assertSame('general_service_disabled', $response['body']['type'], $method . ' ' . $path);
        }

        // Cleanup
        $this->updateServiceStatus('teams', true);
    }

    public function testEnabledServiceAllowsClientRequest(): void
    {
        $this->updateServiceStatus('teams', false);
        $this->updateServiceStatus('teams', true);

        $response = $this->client->call(Client::METHOD_GET, '/teams', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertSame(200, $response['headers']['status-code']);
    }

    public function testDisableOneServiceDoesNotAffectOther(): void
    {
        $this->updateServiceStatus('teams', false);

        $response = $this->client->call(Client::METHOD_GET, '/functions', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertSame(200, $response['headers']['status-code']);

        // Cleanup
        $this->updateServiceStatus('teams', true);
    }

    public function testEachDisabledServiceBlocksItsEndpoint(): void
    {
        $serviceEndpoints = [
            'account'    => ['method' => Client::METHOD_GET,  'path' => '/account'],
            'avatars'    => ['method' => Client::METHOD_GET,  'path' => '/avatars/initials'],
            'databases'  => ['method' => Client::METHOD_GET,  'path' => '/databases'],
            'tablesdb'   => ['method' => Client::METHOD_GET,  'path' => '/tablesdb'],
            'locale'     => ['method' => Client::METHOD_GET,  'path' => '/locale'],
            'project'    => ['method' => Client::METHOD_GET,  'path' => '/project/platforms'],
            'storage'    => ['method' => Client::METHOD_GET,  'path' => '/storage/buckets'],
            'teams'      => ['method' => Client::METHOD_GET,  'path' => '/teams'],
            'users'      => ['method' => Client::METHOD_GET,  'path' => '/users'],
            'vcs'        => ['method' => Client::METHOD_GET,  'path' => '/vcs/installations'],
            'sites'      => ['method' => Client::METHOD_GET,  'path' => '/sites'],
            'functions'  => ['method' => Client::METHOD_GET,  'path' => '/functions'],
            'proxy'      => ['method' => Client::METHOD_GET,  'path' => '/proxy/rules'],
            'migrations' => ['method' => Client::METHOD_GET,  'path' => '/migrations'],
            'messaging'  => ['method' => Client::METHOD_GET,  'path' => '/messaging/providers'],
        ];

        foreach ($serviceEndpoints as $service => $endpoint) {
            $this->updateServiceStatus($service, false);

            $response = $this->client->call($endpoint['method'], $endpoint['path'], [
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ]);

            $this->assertSame(403, $response['headers']['status-code'], 'Service ' . $service . ' should block requests when disabled (got ' . $response['headers']['status-code'] . ')');
            $this->assertSame('general_service_disabled', $response['body']['type'], 'Service ' . $service . ' should return general_service_disabled error type');

            // Cleanup
            $this->updateServiceStatus($service, true);
        }
    }

    public function testEachReenabledServiceAllowsRequest(): void
    {
        $serviceEndpoints = [
            'account'    => ['method' => Client::METHOD_GET,  'path' => '/account'],
            'avatars'    => ['method' => Client::METHOD_GET,  'path' => '/avatars/initials'],
            'databases'  => ['method' => Client::METHOD_GET,  'path' => '/databases'],
            'tablesdb'   => ['method' => Client::METHOD_GET,  'path' => '/tablesdb'],
            'locale'     => ['method' => Client::METHOD_GET,  'path' => '/locale'],
            'project'    => ['method' => Client::METHOD_GET,  'path' => '/project/platforms'],
            'storage'    => ['method' => Client::METHOD_GET,  'path' => '/storage/buckets'],
            'teams'      => ['method' => Client::METHOD_GET,  'path' => '/teams'],
            'users'      => ['method' => Client::METHOD_GET,  'path' => '/users'],
            'vcs'        => ['method' => Client::METHOD_GET,  'path' => '/vcs/installations'],
            'sites'      => ['method' => Client::METHOD_GET,  'path' => '/sites'],
            'functions'  => ['method' => Client::METHOD_GET,  'path' => '/functions'],
            'proxy'      => ['method' => Client::METHOD_GET,  'path' => '/proxy/rules'],
            'migrations' => ['method' => Client::METHOD_GET,  'path' => '/migrations'],
            'messaging'  => ['method' => Client::METHOD_GET,  'path' => '/messaging/providers'],
        ];

        foreach ($serviceEndpoints as $service => $endpoint) {
            $this->updateServiceStatus($service, false);
            $this->updateServiceStatus($service, true);

            $response = $this->client->call($endpoint['method'], $endpoint['path'], array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertNotEquals(403, $response['headers']['status-code'], 'Service ' . $service . ' should allow requests after re-enabling');
        }
    }

    public function testServicesResponseModel(): void
    {
        $response = $this->updateServiceStatus('teams', false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('$id', $response['body']);
        $this->assertArrayHasKey('name', $response['body']);
        $this->assertArrayHasKey('teams', $this->switches($response, 'services'));

        // Cleanup
        $this->updateServiceStatus('teams', true);
    }

    // Failure flow

    public function testUpdateServiceWithoutAuthentication(): void
    {
        $response = $this->updateServiceStatus('teams', false, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateServiceInvalidServiceId(): void
    {
        $response = $this->updateServiceStatus('invalid', false);

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateServiceEmptyServiceId(): void
    {
        $response = $this->updateServiceStatus('', false);

        $this->assertSame(404, $response['headers']['status-code']);
    }

    // Backwards compatibility

    public function testUpdateServiceLegacyStatusPath(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '1.9.4',
        ], $this->getHeaders());

        // Disable via the legacy `/status` alias
        $response = $this->client->call(Client::METHOD_PATCH, '/project/services/teams/status', $headers, [
            'enabled' => false,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(false, $response['body']['serviceStatusForTeams']);

        // Re-enable via the legacy `/status` alias
        $response = $this->client->call(Client::METHOD_PATCH, '/project/services/teams/status', $headers, [
            'enabled' => true,
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(true, $response['body']['serviceStatusForTeams']);
    }

    // Helpers

    protected function updateServiceStatus(string $serviceId, bool $enabled, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PATCH, '/project/services/' . $serviceId, $headers, [
            'enabled' => $enabled,
        ]);
    }

    public function testDeleteSessions(): void
    {
        // A dedicated project keeps the project-wide sign-out from disturbing the
        // sessions of any test running in parallel against the shared project.
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $publicHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ];

        $accountHeaders = function (string $sessionSecret) use ($projectId): array {
            return [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $projectId,
                'cookie' => 'a_session_' . $projectId . '=' . $sessionSecret,
            ];
        };

        $getAccount = function (string $sessionSecret) use ($accountHeaders): array {
            return $this->client->call(Client::METHOD_GET, '/account', $accountHeaders($sessionSecret));
        };

        $password = 'Password123!';

        $login = function (string $email) use ($publicHeaders, $projectId, $password): string {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $publicHeaders, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);

            return $session['cookies']['a_session_' . $projectId];
        };

        // Setup: two users with a session each
        $email1 = 'sessions-delete-' . uniqid() . '@localhost.test';
        $email2 = 'sessions-delete-' . uniqid() . '@localhost.test';

        $user1 = $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email1,
            'password' => $password,
            'name' => 'Sessions Delete User 1',
        ]);
        $this->assertSame(201, $user1['headers']['status-code']);
        $userId1 = $user1['body']['$id'];

        $user2 = $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email2,
            'password' => $password,
            'name' => 'Sessions Delete User 2',
        ]);
        $this->assertSame(201, $user2['headers']['status-code']);

        $session1 = $login($email1);
        $session2 = $login($email2);

        /**
         * Test for SUCCESS
         */

        // Sessions work before the deletion
        $this->assertSame(200, $getAccount($session1)['headers']['status-code']);
        $this->assertSame(200, $getAccount($session2)['headers']['status-code']);

        // Mint a JWT before the deletion
        $jwtResponse = $this->client->call(Client::METHOD_POST, '/account/jwt', $accountHeaders($session1), []);
        $this->assertSame(201, $jwtResponse['headers']['status-code']);
        $jwt = $jwtResponse['body']['jwt'];

        // Delete every session in the project
        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', $projectHeaders, []);
        $this->assertSame(204, $response['headers']['status-code']);

        // Every pre-existing session stops authenticating immediately, before the
        // worker deletes the session documents
        $this->assertEventually(function () use ($getAccount, $session1, $session2) {
            $this->assertSame(401, $getAccount($session1)['headers']['status-code']);
            $this->assertSame(401, $getAccount($session2)['headers']['status-code']);
        }, 15_000, 500);

        // JWTs minted from the deleted sessions are rejected too
        $jwtHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-jwt' => $jwt,
        ];
        $this->assertEventually(function () use ($jwtHeaders) {
            $response = $this->client->call(Client::METHOD_GET, '/account', $jwtHeaders, []);
            $this->assertSame(401, $response['headers']['status-code']);
        }, 15_000, 500);

        // The project keeps working: users can sign in again right away
        $newSession = $login($email1);
        $this->assertSame(200, $getAccount($newSession)['headers']['status-code']);

        // The worker removes the deleted session documents, so they stop being listed
        $this->assertEventually(function () use ($projectHeaders, $userId1) {
            $sessions = $this->client->call(Client::METHOD_GET, '/users/' . $userId1 . '/sessions', $projectHeaders, []);
            $this->assertSame(200, $sessions['headers']['status-code']);
            $this->assertSame(1, $sessions['body']['total']);
        }, 60_000, 1000);
    }

    public function testDeleteSessionsScopeFailures(): void
    {
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        /**
         * Test for FAILURE
         */

        // A key without the users.write scope is rejected
        $readKey = $this->getNewKey(['sessions.read']);
        $readKeyHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'x-appwrite-key' => $readKey,
        ];
        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', $readKeyHeaders, []);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // An ordinary user session is rejected
        $email = 'sessions-delete-' . uniqid() . '@localhost.test';
        $password = 'Password123!';

        $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Sessions Delete Member',
        ]);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $session['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_' . $projectId . '=' . $session['cookies']['a_session_' . $projectId],
        ], []);
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $response['body']['type']);

        // No credentials at all are rejected
        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], []);
        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testDeleteSessionsCrossProjectIsolation(): void
    {
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];
        $password = 'Password123!';

        $otherProject = $this->getProject(true);
        $otherProjectId = $otherProject['$id'];
        $otherProjectHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $otherProjectId,
            'x-appwrite-key' => $otherProject['apiKey'],
        ];

        $projectHeaders = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $login = function (string $email, array $headers, string $cookieProjectId) use ($password): string {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);

            return $session['cookies']['a_session_' . $cookieProjectId];
        };

        $getAccount = function (string $sessionSecret, string $cookieProjectId): array {
            return $this->client->call(Client::METHOD_GET, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $cookieProjectId,
                'cookie' => 'a_session_' . $cookieProjectId . '=' . $sessionSecret,
            ], []);
        };

        // Setup: a user with a session in each project
        $email = 'sessions-delete-' . uniqid() . '@localhost.test';
        $otherEmail = 'sessions-delete-' . uniqid() . '@localhost.test';

        $this->client->call(Client::METHOD_POST, '/users', $projectHeaders, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'Sessions Delete Isolated User',
        ]);

        $this->client->call(Client::METHOD_POST, '/users', $otherProjectHeaders, [
            'userId' => Id::unique(),
            'email' => $otherEmail,
            'password' => $password,
            'name' => 'Sessions Delete Other User',
        ]);

        $session = $login($email, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $projectId);

        $otherSession = $login($otherEmail, [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $otherProjectId,
        ], $otherProjectId);

        /**
         * Test for SUCCESS
         */

        $this->assertSame(200, $getAccount($session, $projectId)['headers']['status-code']);
        $this->assertSame(200, $getAccount($otherSession, $otherProjectId)['headers']['status-code']);

        // Delete every session of the first project only
        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', $projectHeaders, []);
        $this->assertSame(204, $response['headers']['status-code']);

        // The first project's session is gone, the other project's session survives
        $this->assertEventually(function () use ($getAccount, $session, $projectId, $otherSession, $otherProjectId) {
            $this->assertSame(401, $getAccount($session, $projectId)['headers']['status-code']);
            $this->assertSame(200, $getAccount($otherSession, $otherProjectId)['headers']['status-code']);
        }, 15_000, 500);
    }

    public function testDeleteSessionsKeepsConsoleSessions(): void
    {
        self::$project = $this->getProject(true);
        $projectId = $this->getProject()['$id'];

        $consoleHeaders = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            'x-appwrite-mode' => 'admin',
        ];

        /**
         * Test for SUCCESS
         */

        // The console session works on the project before the deletion
        $before = $this->client->call(Client::METHOD_GET, '/project', $consoleHeaders, []);
        $this->assertSame(200, $before['headers']['status-code']);

        $response = $this->client->call(Client::METHOD_DELETE, '/project/sessions', $consoleHeaders, []);
        $this->assertSame(204, $response['headers']['status-code']);

        // A project-wide sign-out must not end the console members' own sessions:
        // those belong to the console project, not to the project being wiped
        $after = $this->client->call(Client::METHOD_GET, '/project', $consoleHeaders, []);
        $this->assertSame(200, $after['headers']['status-code']);
    }

    // Get email template tests

    #[Group('projectReads')]
    public function testGetEmailTemplateDefault(): void
    {
        $response = $this->getEmailTemplate('verification', 'en');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertRustRead($response);
        $this->assertSame('verification', $response['body']['templateId']);
        $this->assertSame('en', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
        $this->assertNotEmpty($response['body']['message']);
    }

    public function testGetEmailTemplateDefaultLocale(): void
    {
        // When locale is omitted, the fallback locale (en) is applied server-side.
        $response = $this->getEmailTemplate('recovery');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('recovery', $response['body']['templateId']);
        $this->assertSame('en', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
        $this->assertNotEmpty($response['body']['message']);
    }

    public function testGetEmailTemplateAllSupportedTypes(): void
    {
        $types = [
            'verification',
            'magicSession',
            'recovery',
            'invitation',
            'mfaChallenge',
            'sessionAlert',
            'otpSession',
            'otpVerification',
            'otpRecovery',
        ];

        foreach ($types as $type) {
            $response = $this->getEmailTemplate($type, 'en');

            $this->assertSame(200, $response['headers']['status-code'], "type={$type}");
            $this->assertSame($type, $response['body']['templateId']);
            $this->assertSame('en', $response['body']['locale']);
            $this->assertNotEmpty($response['body']['subject'], "type={$type} must have default subject");
            $this->assertNotEmpty($response['body']['message'], "type={$type} must have default message");
        }
    }

    public function testGetEmailTemplateNonDefaultLocale(): void
    {
        // Even a non-en locale that has no custom template must return defaults.
        $response = $this->getEmailTemplate('verification', 'fr');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('verification', $response['body']['templateId']);
        $this->assertSame('fr', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
        $this->assertNotEmpty($response['body']['message']);
    }

    public function testGetEmailTemplateResponseModel(): void
    {
        $response = $this->getEmailTemplate('verification', 'en');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('templateId', $response['body']);
        $this->assertArrayHasKey('locale', $response['body']);
        $this->assertArrayHasKey('subject', $response['body']);
        $this->assertArrayHasKey('message', $response['body']);
        $this->assertArrayHasKey('senderName', $response['body']);
        $this->assertArrayHasKey('senderEmail', $response['body']);
        $this->assertArrayHasKey('replyToEmail', $response['body']);
        $this->assertArrayHasKey('replyToName', $response['body']);
    }

    public function testGetEmailTemplateInvalidType(): void
    {
        $response = $this->getEmailTemplate('notATemplate', 'en');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetEmailTemplateInvalidLocale(): void
    {
        $response = $this->getEmailTemplate('verification', 'not-a-locale');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetEmailTemplateWithoutAuthentication(): void
    {
        $response = $this->getEmailTemplate('verification', 'en', false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testGetEmailTemplateReturnsCustomValues(): void
    {
        $this->ensureSMTPEnabled();

        $subject = 'Custom invitation subject ' . \uniqid();
        $message = 'Custom invitation body ' . \uniqid();

        $update = $this->updateEmailTemplate(
            templateId: 'invitation',
            locale: 'en',
            subject: $subject,
            message: $message,
            senderName: 'Invitation Sender',
            senderEmail: 'invitation@appwrite.io',
            replyToEmail: 'reply-invitation@appwrite.io',
            replyToName: 'Invitation Reply',
        );
        $this->assertSame(200, $update['headers']['status-code']);

        $get = $this->getEmailTemplate('invitation', 'en');

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('invitation', $get['body']['templateId']);
        $this->assertSame('en', $get['body']['locale']);
        $this->assertSame($subject, $get['body']['subject']);
        $this->assertSame($message, $get['body']['message']);
        $this->assertSame('Invitation Sender', $get['body']['senderName']);
        $this->assertSame('invitation@appwrite.io', $get['body']['senderEmail']);
        $this->assertSame('reply-invitation@appwrite.io', $get['body']['replyToEmail']);
        $this->assertSame('Invitation Reply', $get['body']['replyToName']);
    }

    public function testGetEmailTemplateCustomizationIsLocaleScoped(): void
    {
        $this->ensureSMTPEnabled();

        $enSubject = 'EN only subject ' . \uniqid();
        $update = $this->updateEmailTemplate(
            templateId: 'mfaChallenge',
            locale: 'en',
            subject: $enSubject,
            message: 'EN only message',
        );
        $this->assertSame(200, $update['headers']['status-code']);

        // Another locale must still return its defaults — not the en customization.
        $other = $this->getEmailTemplate('mfaChallenge', 'de');
        $this->assertSame(200, $other['headers']['status-code']);
        $this->assertSame('de', $other['body']['locale']);
        $this->assertNotSame($enSubject, $other['body']['subject']);
    }

    // Update email template tests

    public function testUpdateEmailTemplateRequiredFields(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Please verify your email',
            message: 'Click here to verify: {{url}}',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('verification', $response['body']['templateId']);
        $this->assertSame('en', $response['body']['locale']);
        $this->assertSame('Please verify your email', $response['body']['subject']);
        $this->assertSame('Click here to verify: {{url}}', $response['body']['message']);
    }

    public function testUpdateEmailTemplateAllFields(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'en',
            subject: 'Password reset',
            message: 'Reset your password',
            senderName: 'Security Team',
            senderEmail: 'security@appwrite.io',
            replyToEmail: 'noreply@appwrite.io',
            replyToName: 'No Reply',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Password reset', $response['body']['subject']);
        $this->assertSame('Reset your password', $response['body']['message']);
        $this->assertSame('Security Team', $response['body']['senderName']);
        $this->assertSame('security@appwrite.io', $response['body']['senderEmail']);
        $this->assertSame('noreply@appwrite.io', $response['body']['replyToEmail']);
        $this->assertSame('No Reply', $response['body']['replyToName']);
    }

    public function testUpdateEmailTemplateDefaultLocale(): void
    {
        $this->ensureSMTPEnabled();

        // Omit locale entirely; server falls back to `en`.
        $response = $this->updateEmailTemplate(
            templateId: 'sessionAlert',
            locale: null,
            subject: 'Session alert',
            message: 'Someone signed in',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('sessionAlert', $response['body']['templateId']);
        $this->assertSame('en', $response['body']['locale']);
    }

    public function testUpdateEmailTemplateOverwritesPrevious(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();
        $firstSubject = "First subject {$runId}";
        $firstBody = "First body {$runId}";
        $secondSubject = "Second subject {$runId}";
        $secondBody = "Second body {$runId}";

        $first = $this->updateEmailTemplate(
            templateId: 'otpSession',
            locale: 'en',
            subject: $firstSubject,
            message: $firstBody,
        );
        $this->assertSame(200, $first['headers']['status-code']);

        $second = $this->updateEmailTemplate(
            templateId: 'otpSession',
            locale: 'en',
            subject: $secondSubject,
            message: $secondBody,
        );
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame($secondSubject, $second['body']['subject']);
        $this->assertSame($secondBody, $second['body']['message']);

        $get = $this->getEmailTemplate('otpSession', 'en');
        $this->assertSame($secondSubject, $get['body']['subject']);
        $this->assertSame($secondBody, $get['body']['message']);
    }

    public function testUpdateEmailTemplatePartialAfterSeed(): void
    {
        $this->ensureSMTPEnabled();

        // Seed a fully configured template.
        $seed = $this->updateEmailTemplate(
            templateId: 'magicSession',
            locale: 'en',
            subject: 'Magic subject',
            message: 'Magic body',
            senderName: 'Magic Sender',
            senderEmail: 'magic@appwrite.io',
            replyToEmail: 'magic-reply@appwrite.io',
            replyToName: 'Magic Reply',
        );
        $this->assertSame(200, $seed['headers']['status-code']);

        // Once seeded, sending just one field is fine: previous subject/message persist.
        $response = $this->updateEmailTemplate(
            templateId: 'magicSession',
            locale: 'en',
            senderName: 'Updated Sender',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('Updated Sender', $response['body']['senderName']);
        $this->assertSame('Magic subject', $response['body']['subject']);
        $this->assertSame('Magic body', $response['body']['message']);
        $this->assertSame('magic@appwrite.io', $response['body']['senderEmail']);
        $this->assertSame('magic-reply@appwrite.io', $response['body']['replyToEmail']);
        $this->assertSame('Magic Reply', $response['body']['replyToName']);
    }

    public function testUpdateEmailTemplateDifferentLocales(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();
        $enSubject = "English subject {$runId}";
        $frSubject = "Sujet francais {$runId}";

        $enUpdate = $this->updateEmailTemplate(
            templateId: 'invitation',
            locale: 'en',
            subject: $enSubject,
            message: 'English body',
        );
        $this->assertSame(200, $enUpdate['headers']['status-code']);
        $this->assertSame('en', $enUpdate['body']['locale']);
        $this->assertSame($enSubject, $enUpdate['body']['subject']);

        $frUpdate = $this->updateEmailTemplate(
            templateId: 'invitation',
            locale: 'fr',
            subject: $frSubject,
            message: 'Corps francais',
        );
        $this->assertSame(200, $frUpdate['headers']['status-code']);
        $this->assertSame('fr', $frUpdate['body']['locale']);
        $this->assertSame($frSubject, $frUpdate['body']['subject']);

        // Locales remain independent.
        $enGet = $this->getEmailTemplate('invitation', 'en');
        $this->assertSame($enSubject, $enGet['body']['subject']);

        $frGet = $this->getEmailTemplate('invitation', 'fr');
        $this->assertSame($frSubject, $frGet['body']['subject']);
    }

    public function testUpdateEmailTemplateResponseModel(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Model check subject',
            message: 'Model check body',
            senderName: 'Sender',
            senderEmail: 'sender@appwrite.io',
            replyToEmail: 'reply@appwrite.io',
            replyToName: 'Reply',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('templateId', $response['body']);
        $this->assertArrayHasKey('locale', $response['body']);
        $this->assertArrayHasKey('subject', $response['body']);
        $this->assertArrayHasKey('message', $response['body']);
        $this->assertArrayHasKey('senderName', $response['body']);
        $this->assertArrayHasKey('senderEmail', $response['body']);
        $this->assertArrayHasKey('replyToEmail', $response['body']);
        $this->assertArrayHasKey('replyToName', $response['body']);
    }

    public function testUpdateEmailTemplateSubjectMaxLength(): void
    {
        $this->ensureSMTPEnabled();

        $subject = \str_repeat('a', 255);
        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: $subject,
            message: 'Body',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame($subject, $response['body']['subject']);
    }

    public function testUpdateEmailTemplateSubjectTooLong(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: \str_repeat('a', 256),
            message: 'Body',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateSenderNameEmptyAllowed(): void
    {
        $this->ensureSMTPEnabled();

        // senderName validator explicitly allows empty strings (Text(255, 0)).
        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            senderName: '',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['senderName']);
    }

    public function testUpdateEmailTemplateReplyToNameEmptyAllowed(): void
    {
        $this->ensureSMTPEnabled();

        // replyToName validator explicitly allows empty strings (Text(255, 0)).
        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            replyToName: '',
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('', $response['body']['replyToName']);
    }

    public function testUpdateEmailTemplateSenderNameTooLong(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            senderName: \str_repeat('a', 256),
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateInvalidType(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'notATemplate',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateInvalidLocale(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'not-a-locale',
            subject: 'Subject',
            message: 'Message',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateMissingSubjectOnFirstWrite(): void
    {
        $this->ensureSMTPEnabled();

        // 'recovery'/'de' was never customized, so there is no persisted subject
        // to fall back on — the endpoint must reject the request.
        $response = $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'de',
            subject: null,
            message: 'Body only',
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateEmailTemplateMissingMessageOnFirstWrite(): void
    {
        $this->ensureSMTPEnabled();

        // 'invitation'/'es' was never customized, so there is no persisted message
        // to fall back on — the endpoint must reject the request.
        $response = $this->updateEmailTemplate(
            templateId: 'invitation',
            locale: 'es',
            subject: 'Subject only',
            message: null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);
    }

    public function testUpdateEmailTemplateEmptySubject(): void
    {
        $this->ensureSMTPEnabled();

        // Text(255) validator requires min length 1 — empty subject is rejected.
        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: '',
            message: 'Body',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateEmptyMessage(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: '',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateInvalidSenderEmail(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            senderEmail: 'not-an-email',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateInvalidReplyToEmail(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            replyToEmail: 'not-an-email',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateWithoutAuthentication(): void
    {
        $response = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Subject',
            message: 'Message',
            authenticated: false,
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testUpdateEmailTemplateSenderFieldsCanBeCleared(): void
    {
        $this->ensureSMTPEnabled();

        // Step 1: Set a custom en verification template with sender and reply-to fields.
        $first = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Verify your email',
            message: 'Please verify: {{url}}',
            senderName: 'Custom Sender',
            senderEmail: 'custom-sender@appwrite.io',
            replyToName: 'Custom Reply',
            replyToEmail: 'custom-reply@appwrite.io',
        );
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame('Custom Sender', $first['body']['senderName']);
        $this->assertSame('custom-sender@appwrite.io', $first['body']['senderEmail']);
        $this->assertSame('Custom Reply', $first['body']['replyToName']);
        $this->assertSame('custom-reply@appwrite.io', $first['body']['replyToEmail']);

        // Step 2: GET en verification template and ensure it reflects the custom values.
        $get = $this->getEmailTemplate('verification', 'en');
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Custom Sender', $get['body']['senderName']);
        $this->assertSame('custom-sender@appwrite.io', $get['body']['senderEmail']);
        $this->assertSame('Custom Reply', $get['body']['replyToName']);
        $this->assertSame('custom-reply@appwrite.io', $get['body']['replyToEmail']);

        // Step 3: Update the same template, clearing sender and reply-to fields to empty strings.
        $clear = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            senderName: '',
            senderEmail: '',
            replyToName: '',
            replyToEmail: '',
        );
        $this->assertSame(200, $clear['headers']['status-code']);
        $this->assertSame('', $clear['body']['senderName']);
        $this->assertSame('', $clear['body']['senderEmail']);
        $this->assertSame('', $clear['body']['replyToName']);
        $this->assertSame('', $clear['body']['replyToEmail']);

        // Step 4: GET again to confirm the cleared values persist.
        $getAfter = $this->getEmailTemplate('verification', 'en');
        $this->assertSame(200, $getAfter['headers']['status-code']);
        $this->assertSame('', $getAfter['body']['senderName']);
        $this->assertSame('', $getAfter['body']['senderEmail']);
        $this->assertSame('', $getAfter['body']['replyToName']);
        $this->assertSame('', $getAfter['body']['replyToEmail']);
    }

    public function testUpdateEmailTemplateBlockedWhenSMTPDisabled(): void
    {
        // Custom templates only make sense alongside a custom SMTP configuration.
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            ['enabled' => false],
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(false, $response['body']['smtpEnabled']);

        try {
            $response = $this->updateEmailTemplate(
                templateId: 'verification',
                locale: 'en',
                subject: 'Should be blocked',
                message: 'Should be blocked',
            );

            $this->assertSame(400, $response['headers']['status-code']);
            $this->assertSame('general_argument_invalid', $response['body']['type']);
            $this->assertStringContainsStringIgnoringCase('SMTP', $response['body']['message']);
        } finally {
            $this->ensureSMTPEnabled();
        }
    }

    // List email template tests

    public function testListEmailTemplatesReturnsSeededTemplate(): void
    {
        $this->ensureSMTPEnabled();

        $subject = 'List subject ' . \uniqid();
        $seed = $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: $subject,
            message: 'List body',
        );
        $this->assertSame(200, $seed['headers']['status-code']);

        $response = $this->listEmailTemplates();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('templates', $response['body']);
        $this->assertArrayHasKey('total', $response['body']);
        $this->assertIsArray($response['body']['templates']);
        $this->assertIsInt($response['body']['total']);
        $this->assertGreaterThanOrEqual(1, $response['body']['total']);

        $found = null;
        foreach ($response['body']['templates'] as $template) {
            if (
                $template['templateId'] === 'verification'
                && $template['locale'] === 'en'
                && $template['subject'] === $subject
            ) {
                $found = $template;
                break;
            }
        }
        $this->assertNotNull($found, 'seeded verification/en template must appear in the list');
    }

    public function testListEmailTemplatesResponseModel(): void
    {
        $this->ensureSMTPEnabled();

        $seed = $this->updateEmailTemplate(
            templateId: 'invitation',
            locale: 'en',
            subject: 'Shape subject ' . \uniqid(),
            message: 'Shape body',
            senderName: 'Shape Sender',
            senderEmail: 'shape@appwrite.io',
            replyToEmail: 'shape-reply@appwrite.io',
            replyToName: 'Shape Reply',
        );
        $this->assertSame(200, $seed['headers']['status-code']);

        $response = $this->listEmailTemplates();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['templates']);

        foreach ($response['body']['templates'] as $template) {
            $this->assertArrayHasKey('templateId', $template);
            $this->assertArrayHasKey('locale', $template);
            $this->assertArrayHasKey('subject', $template);
            $this->assertArrayHasKey('message', $template);
            $this->assertArrayHasKey('senderName', $template);
            $this->assertArrayHasKey('senderEmail', $template);
            $this->assertArrayHasKey('replyToEmail', $template);
            $this->assertArrayHasKey('replyToName', $template);
        }
    }

    public function testListEmailTemplatesSeparatesLocales(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();
        $enSubject = "Multi-locale EN {$runId}";
        $frSubject = "Multi-locale FR {$runId}";

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'en',
            subject: $enSubject,
            message: 'EN body',
        )['headers']['status-code']);

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'fr',
            subject: $frSubject,
            message: 'FR body',
        )['headers']['status-code']);

        $response = $this->listEmailTemplates();
        $this->assertSame(200, $response['headers']['status-code']);

        $foundEn = \array_filter(
            $response['body']['templates'],
            fn ($template) => $template['templateId'] === 'recovery'
                && $template['locale'] === 'en'
                && $template['subject'] === $enSubject
        );
        $foundFr = \array_filter(
            $response['body']['templates'],
            fn ($template) => $template['templateId'] === 'recovery'
                && $template['locale'] === 'fr'
                && $template['subject'] === $frSubject
        );

        $this->assertNotEmpty($foundEn, 'recovery/en must appear in the list');
        $this->assertNotEmpty($foundFr, 'recovery/fr must appear in the list');
    }

    public function testListEmailTemplatesUpdateDoesNotDuplicate(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();
        $firstSubject = "First {$runId}";
        $secondSubject = "Second {$runId}";

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'mfaChallenge',
            locale: 'en',
            subject: $firstSubject,
            message: 'Body',
        )['headers']['status-code']);

        $before = $this->listEmailTemplates();
        $this->assertSame(200, $before['headers']['status-code']);
        $beforeTotal = $before['body']['total'];

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'mfaChallenge',
            locale: 'en',
            subject: $secondSubject,
            message: 'Body',
        )['headers']['status-code']);

        $after = $this->listEmailTemplates();
        $this->assertSame(200, $after['headers']['status-code']);

        // Same templateId/locale must remain a single entry, not accumulate.
        $this->assertSame($beforeTotal, $after['body']['total']);

        $matches = \array_values(\array_filter(
            $after['body']['templates'],
            fn ($t) => $t['templateId'] === 'mfaChallenge' && $t['locale'] === 'en',
        ));
        $this->assertCount(1, $matches);
        $this->assertSame($secondSubject, $matches[0]['subject']);
    }

    public function testListEmailTemplatesKeepsOrderAfterUpdate(): void
    {
        $this->ensureSMTPEnabled();

        foreach (['de', 'es', 'it'] as $locale) {
            $response = $this->updateEmailTemplate('mfaChallenge', $locale, "Order {$locale}", 'Order body');
            $this->assertSame(200, $response['headers']['status-code']);
        }

        $before = $this->listEmailTemplates([Query::limit(100)->toString()]);
        $this->assertSame(200, $before['headers']['status-code']);
        $this->assertGreaterThanOrEqual(3, $before['body']['total']);

        $first = $before['body']['templates'][0];
        $response = $this->updateEmailTemplate($first['templateId'], $first['locale'], 'Order updated');
        $this->assertSame(200, $response['headers']['status-code']);

        $after = $this->listEmailTemplates([Query::limit(100)->toString()]);
        $this->assertSame(200, $after['headers']['status-code']);
        $this->assertSame('Order updated', $after['body']['templates'][0]['subject']);

        $order = fn (array $list) => \array_map(fn ($template) => $template['templateId'] . '-' . $template['locale'], $list['body']['templates']);
        $this->assertSame($order($before), $order($after));
    }

    public function testListEmailTemplatesTotalFalse(): void
    {
        $this->ensureSMTPEnabled();

        // Ensure at least one template exists so `templates` is non-empty.
        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Total-false subject',
            message: 'Body',
        )['headers']['status-code']);

        $response = $this->listEmailTemplates(total: false);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertIsInt($response['body']['total']);
        $this->assertSame(0, $response['body']['total']);
        $this->assertNotEmpty($response['body']['templates']);
    }

    public function testListEmailTemplatesTotalMatchesCount(): void
    {
        $this->ensureSMTPEnabled();

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: 'Match subject',
            message: 'Body',
        )['headers']['status-code']);

        $response = $this->listEmailTemplates();

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(\count($response['body']['templates']), $response['body']['total']);
    }

    public function testListEmailTemplatesWithLimit(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'verification',
            locale: 'en',
            subject: "Limit verification {$runId}",
            message: 'Body',
        )['headers']['status-code']);

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'en',
            subject: "Limit recovery {$runId}",
            message: 'Body',
        )['headers']['status-code']);

        $response = $this->listEmailTemplates([
            Query::limit(1)->toString(),
        ]);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertCount(1, $response['body']['templates']);
        $this->assertGreaterThanOrEqual(2, $response['body']['total']);
    }

    public function testListEmailTemplatesWithOffset(): void
    {
        $this->ensureSMTPEnabled();

        $runId = \uniqid();

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'magicSession',
            locale: 'en',
            subject: "Offset magic {$runId}",
            message: 'Body',
        )['headers']['status-code']);

        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'sessionAlert',
            locale: 'en',
            subject: "Offset session {$runId}",
            message: 'Body',
        )['headers']['status-code']);

        $listAll = $this->listEmailTemplates();
        $this->assertSame(200, $listAll['headers']['status-code']);
        $totalAll = \count($listAll['body']['templates']);

        $listOffset = $this->listEmailTemplates([
            Query::offset(1)->toString(),
        ]);

        $this->assertSame(200, $listOffset['headers']['status-code']);
        $this->assertCount($totalAll - 1, $listOffset['body']['templates']);
        $this->assertSame($listAll['body']['total'], $listOffset['body']['total']);
    }

    public function testListEmailTemplatesOnlyReturnsCustomizedTemplates(): void
    {
        $this->ensureSMTPEnabled();

        // Seed exactly one template so we have a stable marker to count against.
        $marker = 'Customized-only ' . \uniqid();
        $this->assertSame(200, $this->updateEmailTemplate(
            templateId: 'otpSession',
            locale: 'en',
            subject: $marker,
            message: 'Body',
        )['headers']['status-code']);

        $response = $this->listEmailTemplates();
        $this->assertSame(200, $response['headers']['status-code']);

        // Every returned entry must be a real stored template (has templateId+locale set,
        // not a synthesized default row for every possible type).
        foreach ($response['body']['templates'] as $template) {
            $this->assertNotEmpty($template['templateId']);
            $this->assertNotEmpty($template['locale']);
        }

        // A `(templateId, locale)` pair that has never been customized in this test
        // run must NOT show up. 'otpSession'/'pt-br' has no writer anywhere in the file.
        $uncustomized = \array_filter(
            $response['body']['templates'],
            fn ($t) => $t['templateId'] === 'otpSession' && $t['locale'] === 'pt-br',
        );
        $this->assertEmpty($uncustomized, 'uncustomized (templateId, locale) pairs must not appear');
    }

    public function testListEmailTemplatesWithoutAuthentication(): void
    {
        $response = $this->listEmailTemplates(authenticated: false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    // Backwards compatibility (x-appwrite-response-format: 1.9.1)

    public function testGetEmailTemplateLegacyResponseFormat(): void
    {
        $response = $this->client->call(
            Client::METHOD_GET,
            '/project/templates/email/verification',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.1',
            ], $this->getHeaders()),
        );

        $this->assertSame(200, $response['headers']['status-code']);
        // The 1.9.1 response filter renames templateId -> type and strips replyToName.
        $this->assertArrayHasKey('type', $response['body']);
        $this->assertArrayNotHasKey('templateId', $response['body']);
        $this->assertArrayNotHasKey('replyToName', $response['body']);
        $this->assertSame('verification', $response['body']['type']);
        $this->assertSame('en', $response['body']['locale']);
    }

    public function testUpdateEmailTemplateLegacyRequestAndResponse(): void
    {
        $this->ensureSMTPEnabled();

        // Legacy clients send `type` + `replyTo`; request filter maps both.
        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/templates/email',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.1',
            ], $this->getHeaders()),
            [
                'type' => 'magicSession',
                'locale' => 'en',
                'subject' => 'Legacy subject',
                'message' => 'Legacy body',
                'senderName' => 'Legacy Sender',
                'senderEmail' => 'legacy-sender@appwrite.io',
                'replyTo' => 'legacy-reply@appwrite.io',
            ],
        );

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertArrayHasKey('type', $response['body']);
        $this->assertArrayNotHasKey('templateId', $response['body']);
        $this->assertArrayHasKey('replyTo', $response['body']);
        $this->assertArrayNotHasKey('replyToEmail', $response['body']);
        $this->assertArrayNotHasKey('replyToName', $response['body']);
        $this->assertSame('magicSession', $response['body']['type']);
        $this->assertSame('Legacy subject', $response['body']['subject']);
        $this->assertSame('Legacy body', $response['body']['message']);
        $this->assertSame('Legacy Sender', $response['body']['senderName']);
        $this->assertSame('legacy-sender@appwrite.io', $response['body']['senderEmail']);
        $this->assertSame('legacy-reply@appwrite.io', $response['body']['replyTo']);

        // Modern clients see the new field names for the exact same record.
        $modern = $this->getEmailTemplate('magicSession', 'en');
        $this->assertSame('magicSession', $modern['body']['templateId']);
        $this->assertSame('legacy-reply@appwrite.io', $modern['body']['replyToEmail']);
    }

    public function testUpdateEmailTemplateLegacyInvalidType(): void
    {
        $this->ensureSMTPEnabled();

        $response = $this->client->call(
            Client::METHOD_PATCH,
            '/project/templates/email',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
                'x-appwrite-response-format' => '1.9.1',
            ], $this->getHeaders()),
            [
                'type' => 'notATemplate',
                'locale' => 'en',
                'subject' => 'Subject',
                'message' => 'Message',
            ],
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    // Session alert integration

    public function testSessionAlertUsesCustomTemplatePerLocale(): void
    {
        $this->ensureSMTPEnabled();

        // session-alerts lives under /projects (console scope), so it's driven with the
        // root console session rather than the current test's project-scoped headers.
        $alertsResponse = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $this->getProject()['$id'] . '/auth/session-alerts',
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ],
            ['enabled' => true],
        );
        $this->assertSame(200, $alertsResponse['headers']['status-code'], 'failed to enable session alerts');

        $runId = \uniqid();
        $enSubject = "EN alert subject {$runId}";
        $enMessage = "EN alert body marker {$runId}";
        $skSubject = "SK alert subject {$runId}";
        $skMessage = "SK alert body marker {$runId}";

        // Configure custom EN template via the default-locale path (omit `locale`).
        $enUpdate = $this->updateEmailTemplate(
            templateId: 'sessionAlert',
            locale: null,
            subject: $enSubject,
            message: $enMessage,
        );
        $this->assertSame(200, $enUpdate['headers']['status-code']);
        $this->assertSame('en', $enUpdate['body']['locale']);

        // Configure custom SK template explicitly.
        $skUpdate = $this->updateEmailTemplate(
            templateId: 'sessionAlert',
            locale: 'sk',
            subject: $skSubject,
            message: $skMessage,
        );
        $this->assertSame(200, $skUpdate['headers']['status-code']);

        // Matrix of request-time locales and the custom template each one must resolve to.
        // `de` has no custom template stored, so it must fall back to the `en` custom template.
        $cases = [
            ['requestLocale' => 'en',  'expectedSubject' => $enSubject, 'expectedMessageMarker' => $enMessage],
            ['requestLocale' => null,  'expectedSubject' => $enSubject, 'expectedMessageMarker' => $enMessage],
            ['requestLocale' => 'sk',  'expectedSubject' => $skSubject, 'expectedMessageMarker' => $skMessage],
            ['requestLocale' => 'de',  'expectedSubject' => $enSubject, 'expectedMessageMarker' => $enMessage],
        ];

        foreach ($cases as $case) {
            $localeLabel = $case['requestLocale'] ?? 'none';
            $email = "session-alert-{$runId}-{$localeLabel}@appwrite.io";
            $password = 'password123';

            // Fresh user per case so the session count starts at zero.
            $create = $this->client->call(Client::METHOD_POST, '/account', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'userId' => Id::unique(),
                'email' => $email,
                'password' => $password,
                'name' => 'Session Alert ' . $localeLabel,
            ]);
            $this->assertSame(201, $create['headers']['status-code'], "create user ({$localeLabel})");

            // First session must NOT trigger an alert (count === 1 returns early).
            $first = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $first['headers']['status-code'], "first session ({$localeLabel})");

            // Second session — this one triggers the alert, with the test's request locale.
            $headers = [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ];
            if ($case['requestLocale'] !== null) {
                $headers['x-appwrite-locale'] = $case['requestLocale'];
            }
            $second = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $second['headers']['status-code'], "second session ({$localeLabel})");

            // The custom subject is uniquely tagged per run, so matching it proves both
            // that an alert was sent and that the correct locale template was resolved.
            $received = $this->getLastEmailByAddress($email, function ($mail) use ($case) {
                $this->assertSame($case['expectedSubject'], $mail['subject']);
            });

            $this->assertSame($case['expectedSubject'], $received['subject'], "subject ({$localeLabel})");
            $this->assertStringContainsString(
                $case['expectedMessageMarker'],
                $received['text'] . $received['html'],
                "message marker ({$localeLabel})",
            );
        }
    }

    public function testSessionAlertIgnoresCustomTemplateWhenSMTPDisabled(): void
    {
        $this->ensureSMTPEnabled();

        $alertsResponse = $this->client->call(
            Client::METHOD_PATCH,
            '/projects/' . $this->getProject()['$id'] . '/auth/session-alerts',
            [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'x-appwrite-project' => 'console',
                'cookie' => 'a_session_console=' . $this->getRoot()['session'],
            ],
            ['enabled' => true],
        );
        $this->assertSame(200, $alertsResponse['headers']['status-code'], 'failed to enable session alerts');

        $runId = \uniqid();
        $subject = "Custom alert subject {$runId}";
        $message = "Custom alert body marker {$runId}";

        $update = $this->updateEmailTemplate(
            templateId: 'sessionAlert',
            locale: 'en',
            subject: $subject,
            message: $message,
        );
        $this->assertSame(200, $update['headers']['status-code']);

        // Disabling SMTP keeps the stored template, but it must no longer be applied.
        $smtp = $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            ['enabled' => false],
        );
        $this->assertSame(200, $smtp['headers']['status-code']);
        $this->assertSame(false, $smtp['body']['smtpEnabled']);

        try {
            $email = "session-alert-disabled-{$runId}@appwrite.io";
            $this->triggerSessionAlert($email);

            $received = $this->getLastEmailByAddress($email);

            $this->assertNotSame($subject, $received['subject']);
            $this->assertStringContainsString('Security alert', $received['subject']);
            $this->assertStringNotContainsString($message, $received['text'] . $received['html']);
        } finally {
            $this->ensureSMTPEnabled();
        }

        // With SMTP enabled again, the same stored template applies.
        $email = "session-alert-enabled-{$runId}@appwrite.io";
        $this->triggerSessionAlert($email);

        $received = $this->getLastEmailByAddress($email);

        $this->assertSame($subject, $received['subject']);
        $this->assertStringContainsString($message, $received['text'] . $received['html']);
    }

    // Helpers

    /**
     * Creates a user and two sessions; the second one triggers the session alert.
     */
    protected function triggerSessionAlert(string $email): void
    {
        $headers = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];
        $password = 'password123';

        $create = $this->client->call(Client::METHOD_POST, '/account', $headers, [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertSame(201, $create['headers']['status-code']);

        for ($i = 0; $i < 2; $i++) {
            $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', $headers, [
                'email' => $email,
                'password' => $password,
            ]);
            $this->assertSame(201, $session['headers']['status-code']);
        }
    }

    protected function getEmailTemplate(string $templateId, ?string $locale = null, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = [];
        if ($locale !== null) {
            $params['locale'] = $locale;
        }

        return $this->client->call(Client::METHOD_GET, '/project/templates/email/' . $templateId, $headers, $params);
    }

    protected function listEmailTemplates(?array $queries = null, ?bool $total = null, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = [];
        if ($queries !== null) {
            $params['queries'] = $queries;
        }
        if ($total !== null) {
            $params['total'] = $total;
        }

        return $this->client->call(Client::METHOD_GET, '/project/templates/email', $headers, $params);
    }

    protected function updateEmailTemplate(
        string $templateId,
        ?string $locale = null,
        ?string $subject = null,
        ?string $message = null,
        ?string $senderName = null,
        ?string $senderEmail = null,
        ?string $replyToEmail = null,
        ?string $replyToName = null,
        bool $authenticated = true,
    ): mixed {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = \array_merge($headers, $this->getHeaders());
        }

        $params = ['templateId' => $templateId];

        foreach (['locale', 'subject', 'message', 'senderName', 'senderEmail', 'replyToEmail', 'replyToName'] as $key) {
            if (!\is_null(${$key})) {
                $params[$key] = ${$key};
            }
        }

        return $this->client->call(Client::METHOD_PATCH, '/project/templates/email', $headers, $params);
    }

    // Console email template (default) tests

    public function testGetConsoleEmailTemplate(): void
    {
        $response = $this->getConsoleEmailTemplate('verification', 'en');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('verification', $response['body']['templateId']);
        $this->assertSame('en', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
        $this->assertNotEmpty($response['body']['message']);
        $this->assertSame('', $response['body']['senderName']);
        $this->assertSame('', $response['body']['senderEmail']);
        $this->assertSame('', $response['body']['replyToEmail']);
        $this->assertSame('', $response['body']['replyToName']);
    }

    public function testGetConsoleEmailTemplateIgnoresCustomOverride(): void
    {
        $this->ensureSMTPEnabled();

        // Set a custom override on the project template.
        $this->updateEmailTemplate(
            templateId: 'recovery',
            locale: 'en',
            subject: 'Custom subject',
            message: 'Custom message',
            senderName: 'Custom Sender',
            senderEmail: 'custom@appwrite.io',
        );

        // Console endpoint must always return the built-in default, not the override.
        $response = $this->getConsoleEmailTemplate('recovery', 'en');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('recovery', $response['body']['templateId']);
        $this->assertNotSame('Custom subject', $response['body']['subject']);
        $this->assertSame('', $response['body']['senderName']);
        $this->assertSame('', $response['body']['senderEmail']);
    }

    public function testGetConsoleEmailTemplateDefaultLocale(): void
    {
        $response = $this->getConsoleEmailTemplate('magicSession');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('en', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
    }

    public function testGetConsoleEmailTemplateNonDefaultLocale(): void
    {
        $response = $this->getConsoleEmailTemplate('verification', 'fr');

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame('verification', $response['body']['templateId']);
        $this->assertSame('fr', $response['body']['locale']);
        $this->assertNotEmpty($response['body']['subject']);
        $this->assertNotEmpty($response['body']['message']);
    }

    public function testGetConsoleEmailTemplateAllTypes(): void
    {
        $types = [
            'verification',
            'magicSession',
            'recovery',
            'invitation',
            'mfaChallenge',
            'sessionAlert',
            'otpSession',
            'otpVerification',
            'otpRecovery',
        ];

        foreach ($types as $type) {
            $response = $this->getConsoleEmailTemplate($type, 'en');
            $this->assertSame(200, $response['headers']['status-code'], "type={$type}");
            $this->assertNotEmpty($response['body']['subject'], "type={$type} must have subject");
            $this->assertNotEmpty($response['body']['message'], "type={$type} must have message");
        }
    }

    public function testGetConsoleEmailTemplateInvalidTemplateId(): void
    {
        $response = $this->getConsoleEmailTemplate('invalidTemplate', 'en');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testGetConsoleEmailTemplateInvalidLocale(): void
    {
        $response = $this->getConsoleEmailTemplate('recovery', 'not-a-locale');

        $this->assertSame(400, $response['headers']['status-code']);
    }

    protected function getConsoleEmailTemplate(string $templateId, ?string $locale = null): mixed
    {
        $params = [];
        if ($locale !== null) {
            $params['locale'] = $locale;
        }

        return $this->client->call(Client::METHOD_GET, '/console/templates/email/' . $templateId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $this->getRoot()['session'],
        ], $params);
    }

    protected function ensureSMTPEnabled(): void
    {
        $this->client->call(
            Client::METHOD_PATCH,
            '/project/smtp',
            \array_merge([
                'content-type' => 'application/json',
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()),
            [
                'enabled' => true,
                'senderName' => 'Mailer',
                'senderEmail' => 'mailer@appwrite.io',
                'host' => 'maildev',
                'port' => 1025,
                'username' => 'user',
                'password' => 'password',
            ],
        );
    }

    protected string $stdout = '';

    protected string $stderr = '';

    // Create variable tests

    public function testCreateVariable(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'APP_KEY',
            'my-secret-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertSame('APP_KEY', $variable['body']['key']);
        $this->assertSame(true, $variable['body']['secret']);
        $this->assertSame('', $variable['body']['value']);
        $this->assertSame('project', $variable['body']['resourceType']);
        $this->assertSame('', $variable['body']['resourceId']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($variable['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($variable['body']['$updatedAt']));

        // Verify via GET
        $get = $this->getVariable($variable['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($variable['body']['$id'], $get['body']['$id']);
        $this->assertSame('APP_KEY', $get['body']['key']);

        // Verify via LIST
        $list = $this->listVariables(null, true);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(1, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['variables']));

        // Cleanup
        $this->deleteVariable($variable['body']['$id']);
    }

    public function testCreateVariableNonSecret(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'PUBLIC_KEY',
            'public-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertNotEmpty($variable['body']['$id']);
        $this->assertSame('PUBLIC_KEY', $variable['body']['key']);
        $this->assertSame(false, $variable['body']['secret']);
        $this->assertIsBool($variable['body']['secret']);
        $this->assertSame('public-value', $variable['body']['value']);

        // Cleanup
        $this->deleteVariable($variable['body']['$id']);
    }

    public function testCreateVariableSecretValueHidden(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'SECRET_KEY',
            'hidden-value',
            true
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertSame(true, $variable['body']['secret']);
        $this->assertSame('', $variable['body']['value']);

        // Verify value is also hidden on GET
        $get = $this->getVariable($variable['body']['$id']);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('', $get['body']['value']);

        // Cleanup
        $this->deleteVariable($variable['body']['$id']);
    }

    public function testCreateVariableWithoutAuthentication(): void
    {
        $response = $this->createVariable(
            Id::unique(),
            'NO_AUTH_KEY',
            'no-auth-value',
            null,
            false
        );

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testCreateVariableInvalidId(): void
    {
        $variable = $this->createVariable(
            '!invalid-id!',
            'INVALID_ID_KEY',
            'value',
        );

        $this->assertSame(400, $variable['headers']['status-code']);
    }

    public function testCreateVariableDescription(): void
    {
        /**
         * Test for SUCCESS
         */
        $variable = $this->createVariable(ID::unique(), 'STRIPE_KEY', 'sk_test', false, description: 'Stripe key used at checkout');

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertSame('Stripe key used at checkout', $variable['body']['description']);
        $variableId = $variable['body']['$id'];

        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('Stripe key used at checkout', $get['body']['description']);

        $plain = $this->createVariable(ID::unique(), 'PLAIN_KEY', 'plain', false);

        $this->assertSame(201, $plain['headers']['status-code']);
        $this->assertSame('', $plain['body']['description']);

        /**
         * Test for FAILURE
         */
        $response = $this->createVariable(ID::unique(), 'LONG_DESCRIPTION', 'value', false, description: \str_repeat('a', 1025));

        $this->assertSame(400, $response['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $response['body']['type']);

        // Cleanup
        $this->deleteVariable($variableId);
        $this->deleteVariable($plain['body']['$id']);
    }

    public function testCreateVariableInvalidKey(): void
    {
        // Keys become container env var names; anything that is not a
        // C_IDENTIFIER is refused at the endpoint.
        $keys = [
            '9KEY',
            'MY KEY',
            'MY-KEY',
            'my.key',
            'FOO=BAR',
            "TRAILING_TAB\t",
            'RÉSUMÉ_KEY',
            "A\x00C\x00M\x00E_API_KEY",
        ];

        foreach ($keys as $key) {
            $response = $this->createVariable(Id::unique(), $key, 'value');

            $this->assertSame(400, $response['headers']['status-code'], 'Key ' . \json_encode($key) . ' should be refused');
        }
    }

    public function testUpdateVariableInvalidKeyLeavesVariableUnchanged(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'VALID_KEY',
            'valid-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        $updated = $this->updateVariable($variableId, "BAD KEY\t", 'new-value');
        $this->assertSame(400, $updated['headers']['status-code']);

        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('VALID_KEY', $get['body']['key']);
        $this->assertSame('valid-value', $get['body']['value']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testCreateVariableMissingKey(): void
    {
        $response = $this->createVariable(
            Id::unique(),
            null,
            'some-value',
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateVariableMissingValue(): void
    {
        $response = $this->createVariable(
            Id::unique(),
            'MISSING_VALUE_KEY',
            null,
        );

        $this->assertSame(400, $response['headers']['status-code']);
    }

    public function testCreateVariableDuplicateId(): void
    {
        $variableId = Id::unique();

        $variable = $this->createVariable(
            $variableId,
            'DUP_KEY_1',
            'value1',
        );

        $this->assertSame(201, $variable['headers']['status-code']);

        // Attempt to create with same ID
        $duplicate = $this->createVariable(
            $variableId,
            'DUP_KEY_2',
            'value2',
        );

        $this->assertSame(409, $duplicate['headers']['status-code']);
        $this->assertSame('variable_already_exists', $duplicate['body']['type']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testCreateVariableCustomId(): void
    {
        $customId = 'my-custom-variable-id';

        $variable = $this->createVariable(
            $customId,
            'CUSTOM_ID_KEY',
            'custom-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertSame($customId, $variable['body']['$id']);

        // Verify via GET
        $get = $this->getVariable($customId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($customId, $get['body']['$id']);

        // Cleanup
        $this->deleteVariable($customId);
    }

    // Update variable tests

    public function testUpdateVariable(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'ORIGINAL_KEY',
            'original-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update key and value
        $updated = $this->updateVariable($variableId, 'UPDATED_KEY', 'updated-value');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame($variableId, $updated['body']['$id']);
        $this->assertSame('UPDATED_KEY', $updated['body']['key']);
        $this->assertSame('updated-value', $updated['body']['value']);

        // Verify update persisted via GET
        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('UPDATED_KEY', $get['body']['key']);
        $this->assertSame('updated-value', $get['body']['value']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableKey(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'KEY_BEFORE',
            'unchanged-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only key
        $updated = $this->updateVariable($variableId, 'KEY_AFTER');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('KEY_AFTER', $updated['body']['key']);
        $this->assertSame('unchanged-value', $updated['body']['value']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableValue(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'UNCHANGED_KEY',
            'value-before',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update only value
        $updated = $this->updateVariable($variableId, null, 'value-after');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('UNCHANGED_KEY', $updated['body']['key']);
        $this->assertSame('value-after', $updated['body']['value']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableSetSecret(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'MAKE_SECRET_KEY',
            'some-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $this->assertSame(false, $variable['body']['secret']);
        $variableId = $variable['body']['$id'];

        // Update to secret
        $updated = $this->updateVariable($variableId, null, null, true);

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame(true, $updated['body']['secret']);
        $this->assertSame('', $updated['body']['value']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableCannotUnsetSecret(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'UNSET_SECRET_KEY',
            'secret-value',
            true
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Attempt to unset secret
        $updated = $this->updateVariable($variableId, null, null, false);

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('variable_cannot_unset_secret', $updated['body']['type']);

        // Verify variable is unchanged
        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame(true, $get['body']['secret']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableNoOp(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'NOOP_KEY',
            'noop-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Update with no parameters should fail with 400
        $updated = $this->updateVariable($variableId);

        $this->assertSame(400, $updated['headers']['status-code']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableWithoutAuthentication(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'AUTH_UPDATE_KEY',
            'auth-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Attempt update without authentication
        $response = $this->updateVariable($variableId, 'UPDATED_KEY', null, null, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableDescription(): void
    {
        $variable = $this->createVariable(ID::unique(), 'STRIPE_KEY', 'sk_test', false, description: 'Stripe key used at checkout');

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        /**
         * Test for SUCCESS
         */
        $updated = $this->updateVariable($variableId, description: 'Rotated quarterly');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Rotated quarterly', $updated['body']['description']);
        $this->assertSame('STRIPE_KEY', $updated['body']['key']);
        $this->assertSame('sk_test', $updated['body']['value']);

        $updated = $this->updateVariable($variableId, value: 'sk_live');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('Rotated quarterly', $updated['body']['description']);

        $updated = $this->updateVariable($variableId, description: '');

        $this->assertSame(200, $updated['headers']['status-code']);
        $this->assertSame('', $updated['body']['description']);

        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame('', $get['body']['description']);

        /**
         * Test for FAILURE
         */
        $updated = $this->updateVariable($variableId, description: \str_repeat('a', 1025));

        $this->assertSame(400, $updated['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $updated['body']['type']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testUpdateVariableNotFound(): void
    {
        $updated = $this->updateVariable('non-existent-id', 'NEW_KEY', 'new-value');

        $this->assertSame(404, $updated['headers']['status-code']);
        $this->assertSame('variable_not_found', $updated['body']['type']);
    }

    // Get variable tests

    public function testGetVariable(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'GET_TEST_KEY',
            'get-test-value',
            false
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        $get = $this->getVariable($variableId);

        $this->assertSame(200, $get['headers']['status-code']);
        $this->assertSame($variableId, $get['body']['$id']);
        $this->assertSame('GET_TEST_KEY', $get['body']['key']);
        $this->assertSame('get-test-value', $get['body']['value']);
        $this->assertSame(false, $get['body']['secret']);
        $this->assertSame('project', $get['body']['resourceType']);
        $this->assertSame('', $get['body']['resourceId']);

        $dateValidator = new DatetimeValidator();
        $this->assertSame(true, $dateValidator->isValid($get['body']['$createdAt']));
        $this->assertSame(true, $dateValidator->isValid($get['body']['$updatedAt']));

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testGetVariableNotFound(): void
    {
        $get = $this->getVariable('non-existent-id');

        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('variable_not_found', $get['body']['type']);
    }

    public function testGetVariableWithoutAuthentication(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'AUTH_GET_KEY',
            'auth-get-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Attempt GET without authentication
        $response = $this->getVariable($variableId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    // List variables tests

    public function testListVariables(): void
    {
        // Create multiple variables
        $variable1 = $this->createVariable(
            Id::unique(),
            'LIST_KEY_ALPHA',
            'alpha-value',
            false
        );
        $this->assertSame(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable(
            Id::unique(),
            'LIST_KEY_BETA',
            'beta-value',
            true
        );
        $this->assertSame(201, $variable2['headers']['status-code']);

        $variable3 = $this->createVariable(
            Id::unique(),
            'LIST_KEY_GAMMA',
            'gamma-value',
            false
        );
        $this->assertSame(201, $variable3['headers']['status-code']);

        // List all
        $list = $this->listVariables(null, true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertGreaterThanOrEqual(3, $list['body']['total']);
        $this->assertGreaterThanOrEqual(3, \count($list['body']['variables']));
        $this->assertIsArray($list['body']['variables']);

        // Verify structure of returned variables
        foreach ($list['body']['variables'] as $variable) {
            $this->assertArrayHasKey('$id', $variable);
            $this->assertArrayHasKey('$createdAt', $variable);
            $this->assertArrayHasKey('$updatedAt', $variable);
            $this->assertArrayHasKey('key', $variable);
            $this->assertArrayHasKey('value', $variable);
            $this->assertArrayHasKey('secret', $variable);
            $this->assertArrayHasKey('resourceType', $variable);
            $this->assertArrayHasKey('resourceId', $variable);
        }

        // Cleanup
        $this->deleteVariable($variable1['body']['$id']);
        $this->deleteVariable($variable2['body']['$id']);
        $this->deleteVariable($variable3['body']['$id']);
    }

    public function testListVariablesWithLimit(): void
    {
        $variable1 = $this->createVariable(
            Id::unique(),
            'LIMIT_KEY_1',
            'limit-value-1',
        );
        $this->assertSame(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable(
            Id::unique(),
            'LIMIT_KEY_2',
            'limit-value-2',
        );
        $this->assertSame(201, $variable2['headers']['status-code']);

        // List with limit of 1
        $list = $this->listVariables([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertCount(1, $list['body']['variables']);
        $this->assertGreaterThanOrEqual(2, $list['body']['total']);

        // Cleanup
        $this->deleteVariable($variable1['body']['$id']);
        $this->deleteVariable($variable2['body']['$id']);
    }

    public function testListVariablesWithOffset(): void
    {
        $variable1 = $this->createVariable(
            Id::unique(),
            'OFFSET_KEY_1',
            'offset-value-1',
        );
        $this->assertSame(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable(
            Id::unique(),
            'OFFSET_KEY_2',
            'offset-value-2',
        );
        $this->assertSame(201, $variable2['headers']['status-code']);

        // List all to get total
        $listAll = $this->listVariables(null, true);
        $this->assertSame(200, $listAll['headers']['status-code']);
        $totalAll = \count($listAll['body']['variables']);

        // List with offset
        $listOffset = $this->listVariables([
            Query::offset(1)->toString(),
        ], true);

        $this->assertSame(200, $listOffset['headers']['status-code']);
        $this->assertCount($totalAll - 1, $listOffset['body']['variables']);

        // Cleanup
        $this->deleteVariable($variable1['body']['$id']);
        $this->deleteVariable($variable2['body']['$id']);
    }

    public function testListVariablesWithoutTotal(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'NO_TOTAL_KEY',
            'no-total-value',
        );
        $this->assertSame(201, $variable['headers']['status-code']);

        // List with total=false
        $list = $this->listVariables(null, false);

        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertGreaterThanOrEqual(1, \count($list['body']['variables']));

        // Cleanup
        $this->deleteVariable($variable['body']['$id']);
    }

    public function testListVariablesCursorPagination(): void
    {
        $variable1 = $this->createVariable(
            Id::unique(),
            'CURSOR_KEY_1',
            'cursor-value-1',
        );
        $this->assertSame(201, $variable1['headers']['status-code']);

        $variable2 = $this->createVariable(
            Id::unique(),
            'CURSOR_KEY_2',
            'cursor-value-2',
        );
        $this->assertSame(201, $variable2['headers']['status-code']);

        // Get first page with limit 1
        $page1 = $this->listVariables([
            Query::limit(1)->toString(),
        ], true);

        $this->assertSame(200, $page1['headers']['status-code']);
        $this->assertCount(1, $page1['body']['variables']);
        $cursorId = $page1['body']['variables'][0]['$id'];

        // Get next page using cursor
        $page2 = $this->listVariables([
            Query::limit(1)->toString(),
            Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
        ], true);

        $this->assertSame(200, $page2['headers']['status-code']);
        $this->assertCount(1, $page2['body']['variables']);
        $this->assertNotEquals($cursorId, $page2['body']['variables'][0]['$id']);

        // Cleanup
        $this->deleteVariable($variable1['body']['$id']);
        $this->deleteVariable($variable2['body']['$id']);
    }

    public function testListVariablesWithoutAuthentication(): void
    {
        $response = $this->listVariables(null, null, false);

        $this->assertSame(401, $response['headers']['status-code']);
    }

    public function testListVariablesInvalidCursor(): void
    {
        $list = $this->listVariables([
            Query::cursorAfter(new Document(['$id' => 'non-existent-id']))->toString(),
        ], true);

        $this->assertSame(400, $list['headers']['status-code']);
    }

    // Delete variable tests

    public function testDeleteVariable(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'DELETE_KEY',
            'delete-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Verify it exists
        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Delete
        $delete = $this->deleteVariable($variableId);
        $this->assertSame(204, $delete['headers']['status-code']);
        $this->assertEmpty($delete['body']);

        // Verify it no longer exists
        $get = $this->getVariable($variableId);
        $this->assertSame(404, $get['headers']['status-code']);
        $this->assertSame('variable_not_found', $get['body']['type']);
    }

    public function testDeleteVariableNotFound(): void
    {
        $delete = $this->deleteVariable('non-existent-id');

        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('variable_not_found', $delete['body']['type']);
    }

    public function testDeleteVariableWithoutAuthentication(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'DELETE_AUTH_KEY',
            'delete-auth-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Attempt DELETE without authentication
        $response = $this->deleteVariable($variableId, false);

        $this->assertSame(401, $response['headers']['status-code']);

        // Verify it still exists
        $get = $this->getVariable($variableId);
        $this->assertSame(200, $get['headers']['status-code']);

        // Cleanup
        $this->deleteVariable($variableId);
    }

    public function testDeleteVariableRemovedFromList(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'DELETE_LIST_KEY',
            'delete-list-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // Get list count before delete
        $listBefore = $this->listVariables(null, true);
        $this->assertSame(200, $listBefore['headers']['status-code']);
        $countBefore = $listBefore['body']['total'];

        // Delete
        $delete = $this->deleteVariable($variableId);
        $this->assertSame(204, $delete['headers']['status-code']);

        // Get list count after delete
        $listAfter = $this->listVariables(null, true);
        $this->assertSame(200, $listAfter['headers']['status-code']);
        $this->assertSame($countBefore - 1, $listAfter['body']['total']);

        // Verify the deleted variable is not in the list
        $ids = \array_column($listAfter['body']['variables'], '$id');
        $this->assertNotContains($variableId, $ids);
    }

    public function testDeleteVariableDoubleDelete(): void
    {
        $variable = $this->createVariable(
            Id::unique(),
            'DOUBLE_DELETE_KEY',
            'double-delete-value',
        );

        $this->assertSame(201, $variable['headers']['status-code']);
        $variableId = $variable['body']['$id'];

        // First delete succeeds
        $delete = $this->deleteVariable($variableId);
        $this->assertSame(204, $delete['headers']['status-code']);

        // Second delete returns 404
        $delete = $this->deleteVariable($variableId);
        $this->assertSame(404, $delete['headers']['status-code']);
        $this->assertSame('variable_not_found', $delete['body']['type']);
    }

    // Helpers

    protected function createVariable(string $variableId, ?string $key, ?string $value, ?bool $secret = null, bool $authenticated = true, ?string $description = null): mixed
    {
        $params = [
            'variableId' => $variableId,
        ];

        if ($key !== null) {
            $params['key'] = $key;
        }

        if ($value !== null) {
            $params['value'] = $value;
        }

        if ($secret !== null) {
            $params['secret'] = $secret;
        }

        if ($description !== null) {
            $params['description'] = $description;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_POST, '/project/variables', $headers, $params);
    }

    protected function updateVariable(string $variableId, ?string $key = null, ?string $value = null, ?bool $secret = null, bool $authenticated = true, ?string $description = null): mixed
    {
        $params = [];

        if ($key !== null) {
            $params['key'] = $key;
        }

        if ($value !== null) {
            $params['value'] = $value;
        }

        if ($secret !== null) {
            $params['secret'] = $secret;
        }

        if ($description !== null) {
            $params['description'] = $description;
        }

        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_PUT, '/project/variables/' . $variableId, $headers, $params);
    }

    protected function getVariable(string $variableId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/variables/' . $variableId, $headers);
    }

    /**
     * @param array<string>|null $queries
     */
    protected function listVariables(?array $queries, ?bool $total, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_GET, '/project/variables', $headers, [
            'queries' => $queries,
            'total' => $total,
        ]);
    }

    protected function deleteVariable(string $variableId, bool $authenticated = true): mixed
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders());
        }

        return $this->client->call(Client::METHOD_DELETE, '/project/variables/' . $variableId, $headers);
    }

    protected function packageCode(string $type, string $name): CURLFile
    {
        $folderPath = realpath(__DIR__ . '/../../../resources/' . $type) . "/$name";
        $tarPath = \sys_get_temp_dir() . '/appwrite-' . $type . '-' . $name . '-' . \getmypid() . '-' . \uniqid('', true) . '.tar.gz';

        $tar = (new Command('tar'))
            ->option('--exclude', 'code.tar.gz')
            ->option('--exclude', 'node_modules')
            ->flag('-czf')
            ->argument($tarPath)
            ->option('-C', $folderPath)
            ->argument('.');
        Console::execute($tar, '', $this->stdout, $this->stderr);

        if (filesize($tarPath) > 1024 * 1024 * 5) {
            throw new \Exception('Code package is too large. Use the chunked upload method instead.');
        }

        register_shutdown_function(static function () use ($tarPath) {
            if (\is_file($tarPath)) {
                @\unlink($tarPath);
            }
        });

        return new CURLFile($tarPath, 'application/x-gzip', \basename($tarPath));
    }
}
