<?php

namespace Tests\E2E\Services\Project;

use Tests\E2E\Client;
use Utopia\Database\Query;

trait PoliciesBase
{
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
            'email-change-verification' => ['enabled'],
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
        $this->assertSame(true, $response['body']['authPasswordDictionary']);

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
        $this->assertSame(false, $response['body']['authPasswordDictionary']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(false, $project['body']['authPasswordDictionary']);
    }

    public function testUpdatePasswordDictionaryPolicyIdempotent(): void
    {
        $first = $this->updatePasswordDictionaryPolicy(true);
        $this->assertSame(200, $first['headers']['status-code']);
        $this->assertSame(true, $first['body']['authPasswordDictionary']);

        $second = $this->updatePasswordDictionaryPolicy(true);
        $this->assertSame(200, $second['headers']['status-code']);
        $this->assertSame(true, $second['body']['authPasswordDictionary']);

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
        $this->assertSame(5, $response['body']['authPasswordHistory']);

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
        $this->assertSame(1, $response['body']['authPasswordHistory']);

        // Cleanup
        $this->updatePasswordHistoryPolicy(null);
    }

    public function testUpdatePasswordHistoryPolicyMax(): void
    {
        $response = $this->updatePasswordHistoryPolicy(20);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(20, $response['body']['authPasswordHistory']);

        // Cleanup
        $this->updatePasswordHistoryPolicy(null);
    }

    public function testUpdatePasswordHistoryPolicyDisable(): void
    {
        $this->updatePasswordHistoryPolicy(5);

        $response = $this->updatePasswordHistoryPolicy(null);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['authPasswordHistory']);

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
        $this->assertSame(true, $response['body']['authPersonalDataCheck']);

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
        $this->assertSame(false, $response['body']['authPersonalDataCheck']);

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
        $this->assertSame(true, $response['body']['authSessionAlerts']);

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
        $this->assertSame(false, $response['body']['authSessionAlerts']);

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
    // Email Change Verification Policy
    // =========================================================================

    public function testUpdateEmailChangeVerificationPolicy(): void
    {
        /**
         * Test for SUCCESS
         */
        $response = $this->updateEmailChangeVerificationPolicy(true);
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/email-change-verification', $this->buildHeaders());
        $this->assertSame(200, $policy['headers']['status-code']);
        $this->assertSame('email-change-verification', $policy['body']['$id']);
        $this->assertTrue($policy['body']['enabled']);

        $response = $this->updateEmailChangeVerificationPolicy(false);
        $this->assertSame(200, $response['headers']['status-code']);

        $policy = $this->client->call(Client::METHOD_GET, '/project/policies/email-change-verification', $this->buildHeaders());
        $this->assertFalse($policy['body']['enabled']);

        /**
         * Test for FAILURE
         */
        $invalid = $this->client->call(Client::METHOD_PATCH, '/project/policies/email-change-verification', $this->buildHeaders(), [
            'enabled' => 'not-a-boolean',
        ]);
        $this->assertSame(400, $invalid['headers']['status-code']);

        $this->assertSame(401, $this->updateEmailChangeVerificationPolicy(true, false)['headers']['status-code']);
    }

    // =========================================================================
    // Session Duration Policy
    // =========================================================================

    public function testUpdateSessionDurationPolicy(): void
    {
        $response = $this->updateSessionDurationPolicy(3600);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertNotEmpty($response['body']['$id']);
        $this->assertSame(3600, $response['body']['authDuration']);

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
        $this->assertSame(60, $response['body']['authDuration']);

        // Cleanup
        $this->updateSessionDurationPolicy(31536000);
    }

    public function testUpdateSessionDurationPolicyMax(): void
    {
        $response = $this->updateSessionDurationPolicy(31536000);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(31536000, $response['body']['authDuration']);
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
        $this->assertSame(true, $response['body']['authInvalidateSessions']);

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
        $this->assertSame(false, $response['body']['authInvalidateSessions']);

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
        $this->assertSame(5, $response['body']['authSessionsLimit']);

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
        $this->assertSame(1, $response['body']['authSessionsLimit']);

        // Cleanup
        $this->updateSessionLimitPolicy(10);
    }

    public function testUpdateSessionLimitPolicyMax(): void
    {
        $response = $this->updateSessionLimitPolicy(100);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(100, $response['body']['authSessionsLimit']);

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
        $this->assertSame(100, $response['body']['authLimit']);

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
        $this->assertSame(1, $response['body']['authLimit']);

        // Cleanup
        $this->updateUserLimitPolicy(null);
    }

    public function testUpdateUserLimitPolicyMax(): void
    {
        $response = $this->updateUserLimitPolicy(10000);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(10000, $response['body']['authLimit']);

        // Cleanup
        $this->updateUserLimitPolicy(null);
    }

    public function testUpdateUserLimitPolicyDisable(): void
    {
        $this->updateUserLimitPolicy(100);

        $response = $this->updateUserLimitPolicy(null);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['authLimit']);

        $project = $this->getProjectDocument();
        $this->assertSame(200, $project['headers']['status-code']);
        $this->assertSame(0, $project['body']['authLimit']);
    }

    public function testUpdateUserLimitPolicyZeroMeansUnlimited(): void
    {
        $response = $this->updateUserLimitPolicy(0);

        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertSame(0, $response['body']['authLimit']);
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
        $this->assertSame(true, $response['body']['authMembershipsUserId']);
        $this->assertSame(true, $response['body']['authMembershipsUserEmail']);
        $this->assertSame(true, $response['body']['authMembershipsUserPhone']);
        $this->assertSame(true, $response['body']['authMembershipsUserName']);
        $this->assertSame(true, $response['body']['authMembershipsMfa']);
        $this->assertSame(true, $response['body']['authMembershipsUserAccessedAt']);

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
        $this->assertSame(false, $response['body']['authMembershipsUserId']);
        $this->assertSame(false, $response['body']['authMembershipsUserEmail']);
        $this->assertSame(false, $response['body']['authMembershipsUserPhone']);
        $this->assertSame(false, $response['body']['authMembershipsUserName']);
        $this->assertSame(false, $response['body']['authMembershipsMfa']);
        $this->assertSame(false, $response['body']['authMembershipsUserAccessedAt']);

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
        $this->assertSame(true, $response['body']['authMembershipsUserId']);
        $this->assertSame(false, $response['body']['authMembershipsUserEmail']);
        $this->assertSame(true, $response['body']['authMembershipsUserPhone']);
        $this->assertSame(false, $response['body']['authMembershipsUserName']);
        $this->assertSame(true, $response['body']['authMembershipsMfa']);
        $this->assertSame(false, $response['body']['authMembershipsUserAccessedAt']);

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

        $fields = [
            'userId' => 'authMembershipsUserId',
            'userEmail' => 'authMembershipsUserEmail',
            'userPhone' => 'authMembershipsUserPhone',
            'userName' => 'authMembershipsUserName',
            'userMFA' => 'authMembershipsMfa',
            'userAccessedAt' => 'authMembershipsUserAccessedAt',
        ];

        // Each field can be toggled individually without clobbering the others
        foreach ($fields as $param => $attribute) {
            $response = $this->updateMembershipPrivacyPolicy([$param => false]);
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame(false, $response['body'][$attribute]);

            foreach ($fields as $otherParam => $otherAttribute) {
                if ($otherParam === $param) {
                    continue;
                }
                $this->assertSame(true, $response['body'][$otherAttribute], $otherAttribute.' should be untouched while only '.$param.' was updated');
            }

            // Restore the field before the next iteration
            $restore = $this->updateMembershipPrivacyPolicy([$param => true]);
            $this->assertSame(200, $restore['headers']['status-code']);
            $this->assertSame(true, $restore['body'][$attribute]);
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
        $this->assertSame(false, $response['body']['authMembershipsUserId']);
        $this->assertSame(false, $response['body']['authMembershipsUserPhone']);
        $this->assertSame(false, $response['body']['authMembershipsUserAccessedAt']);
        $this->assertSame(true, $response['body']['authMembershipsUserEmail']);
        $this->assertSame(true, $response['body']['authMembershipsUserName']);
        $this->assertSame(true, $response['body']['authMembershipsMfa']);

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
        $this->assertSame(false, $response['body']['authMembershipsUserId']);
        $this->assertSame(false, $response['body']['authMembershipsUserEmail']);
        $this->assertSame(false, $response['body']['authMembershipsUserPhone']);
        $this->assertSame(false, $response['body']['authMembershipsUserName']);
        $this->assertSame(false, $response['body']['authMembershipsMfa']);
        $this->assertSame(false, $response['body']['authMembershipsUserAccessedAt']);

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
    // Helpers
    // =========================================================================

    protected function buildHeaders(bool $authenticated = true): array
    {
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ];

        if ($authenticated) {
            $headers = array_merge($headers, $this->getHeaders(), [
                'x-appwrite-response-format' => '1.9.4',
            ]);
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

    protected function updateEmailChangeVerificationPolicy(bool $enabled, bool $authenticated = true): mixed
    {
        return $this->client->call(Client::METHOD_PATCH, '/project/policies/email-change-verification', $this->buildHeaders($authenticated), [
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
}
