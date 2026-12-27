<?php

namespace Tests\E2E\Services\Proxy;

use Appwrite\Platform\Modules\Proxy\Action;
use Swoole\Coroutine;
use Tests\E2E\Client;
use Tests\E2E\Support\Proxy\ProxyHelpers;
use Tests\E2E\Traits\WithoutHandover;
use Utopia\Database\DateTime;
use Utopia\Database\Document;
use Utopia\Database\Query;
use Utopia\Database\Validator\Authorization;
use Utopia\System\System;

use function Swoole\Coroutine\run;

trait ProxyBase
{
    use ProxyHelpers;
    use WithoutHandover;

    private const string CONTESTED_ZONE = 'contested.webapp.com';
    private const string HOLDER_PROOF_ZONE = 'holder-proof-%s.webapp.com';
    private const string CLAIMANT_PROOF_ZONE = 'claimant-proof-%s.webapp.com';
    private const string HOLDER_PROJECT = 'proxy-holder-%s';
    private const string CLAIMANT_PROJECT = 'proxy-claimant-%s';

    protected function tearDown(): void
    {
        // Cleanup fixture rules left by failed verification tests
        $rules = $this->listRules([
            'queries' => [
                Query::endsWith('domain', 'webapp.com')->toString(),
                Query::limit(1000)->toString(),
            ]
        ]);
        $this->assertEquals(200, $rules['headers']['status-code']);
        foreach ($rules['body']['rules'] as $rule) {
            $ruleId = $rule['$id'];
            $response = $this->deleteRule($ruleId);
            $this->assertEquals(204, $response['headers']['status-code']);
        }

        if ($rules['body']['total'] > 0) {
            $rules = $this->listRules([
                'queries' => [
                    Query::endsWith('domain', 'webapp.com')->toString(),
                    Query::limit(1)->toString()
                ]
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertSame(0, count($rules['body']['rules']));
            $this->assertEquals(0, $rules['body']['total']);
        }
    }

    public function testCreateRule(): void
    {
        $domain = \uniqid() . '-api.myapp.com';
        $rule = $this->createAPIRule($domain);

        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals($domain, $rule['body']['domain']);
        $this->assertEquals('manual', $rule['body']['trigger']);
        $this->assertArrayHasKey('$id', $rule['body']);
        $this->assertArrayHasKey('domain', $rule['body']);
        $this->assertArrayHasKey('type', $rule['body']);
        $this->assertArrayHasKey('redirectUrl', $rule['body']);
        $this->assertArrayHasKey('redirectStatusCode', $rule['body']);
        $this->assertArrayHasKey('deploymentResourceType', $rule['body']);
        $this->assertArrayHasKey('deploymentId', $rule['body']);
        $this->assertArrayHasKey('deploymentResourceId', $rule['body']);
        $this->assertArrayHasKey('deploymentVcsProviderBranch', $rule['body']);
        $this->assertArrayHasKey('logs', $rule['body']);
        $this->assertArrayHasKey('renewAt', $rule['body']);

        $ruleId = $rule['body']['$id'];

        $rule = $this->createAPIRule($domain);
        $this->assertEquals(409, $rule['headers']['status-code']);

        $rule = $this->deleteRule($ruleId);

        $this->assertEquals(204, $rule['headers']['status-code']);
    }

    public function testCreateRuleDeletesOrphanedRule(): void
    {
        $domain = \uniqid() . '-orphan-api.custom.localhost';
        $orphanProject = $this->getProject(true);

        $orphanRule = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $orphanProject['$id'],
            'x-appwrite-key' => $orphanProject['apiKey'],
        ], [
            'domain' => $domain,
        ]);

        $this->assertEquals(201, $orphanRule['headers']['status-code']);
        $this->assertEquals($domain, $orphanRule['body']['domain']);

        $duplicateRule = $this->createAPIRule($domain);
        $this->assertEquals(409, $duplicateRule['headers']['status-code']);

        $deleteProject = $this->client->call(Client::METHOD_DELETE, '/projects/' . $orphanProject['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $orphanProject['$id'],
            'x-appwrite-key' => $orphanProject['apiKey'],
        ]);

        $this->assertEquals(204, $deleteProject['headers']['status-code']);

        // Project deletion removes the project document synchronously, while rule cleanup is queued.
        // Creating the same domain now should clean up that orphaned rule before retrying.
        $rule = $this->createAPIRule($domain);

        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals($domain, $rule['body']['domain']);

        $rules = $this->listRules([
            'queries' => [
                Query::equal('domain', [$domain])->toString(),
            ],
        ]);

        $this->assertEquals(200, $rules['headers']['status-code']);
        $this->assertEquals(1, $rules['body']['total']);
        $this->assertEquals($rule['body']['$id'], $rules['body']['rules'][0]['$id']);

        $this->cleanupRule($rule['body']['$id']);
    }

    public function testCreateRuleSetup(): void
    {
        $ruleId = $this->setupAPIRule(\uniqid() . '-api2.myapp.com');
        $this->cleanupRule($ruleId);
    }

    public function testCreateRuleApex(): void
    {
        $domain = \uniqid() . '.com';
        $rule = $this->createAPIRule($domain);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
    }

    public function testCreateRuleVcs(): void
    {
        $domain = \uniqid() . '-vcs.myapp.com';

        $setup = $this->setupSite();
        $siteId = $setup['siteId'];
        $deploymentId = $setup['deploymentId'];

        $this->assertNotEmpty($siteId);
        $this->assertNotEmpty($deploymentId);

        $rule = $this->createSiteRule('commit-' . $domain, $siteId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->cleanupRule($rule['body']['$id']);

        $rule = $this->createSiteRule('branch-' . $domain, $siteId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->cleanupRule($rule['body']['$id']);

        $rule = $this->createSiteRule('anything-' . $domain, $siteId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->cleanupRule($rule['body']['$id']);

        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $domain =  \uniqid() . '-vcs.' . $sitesDomain;

        $rule = $this->createSiteRule('commit-' . $domain, $siteId);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createSiteRule('branch-' . $domain, $siteId);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createSiteRule('subdomain.anything-' . $domain, $siteId);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createSiteRule('anything-' . $domain, $siteId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->cleanupRule($rule['body']['$id']);
    }

    public function testCreateAPIRule(): void
    {
        $domain = \uniqid() . '-api.custom.localhost';

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/versions');
        $this->assertEquals(401, $response['headers']['status-code']);

        $ruleId = $this->setupAPIRule($domain);

        $this->assertNotEmpty($ruleId);

        $response = $proxyClient->call(Client::METHOD_GET, '/versions');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(APP_VERSION_STABLE, $response['body']['server']);

        // A real Host header: in development x-appwrite-hostname makes these routes answer as the platform.
        $hostClient = new Client();
        $hostClient->setEndpoint('http://appwrite.test');
        $hostClient->addHeader('host', $domain);
        foreach (['/robots.txt', '/humans.txt'] as $path) {
            $response = $hostClient->call(Client::METHOD_GET, $path);
            $this->assertSame(404, $response['headers']['status-code'], $path);
        }

        $this->cleanupRule($ruleId);

        $rule = $this->createAPIRule('http://' . $domain);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createAPIRule('https://' . $domain);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createAPIRule('wss://' . $domain);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $rule = $this->createAPIRule($domain . '/some-path');
        $this->assertEquals(400, $rule['headers']['status-code']);
    }

    public function testCreateRuleOnFunctionsFallbackDomain(): void
    {
        /**
         * Test for SUCCESS
         */
        $domain = \uniqid() . '.fallback.localhost';
        $ruleId = $this->setupAPIRule($domain);
        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('verified', $rule['body']['status']);
        $this->cleanupRule($ruleId);

        /**
         * Test for FAILURE
         */
        $rule = $this->createAPIRule('fallback.localhost');
        $this->assertSame(400, $rule['headers']['status-code']);

        $rule = $this->createAPIRule('nested.' . \uniqid() . '.fallback.localhost');
        $this->assertSame(400, $rule['headers']['status-code']);

        // A sibling name that merely ends with the platform domain string is not a subdomain of it
        // (here the second label is 'xfallback', not 'fallback'), so it must not be claimed as
        // Appwrite-owned and auto-verified; it takes the normal DNS path like any custom domain.
        $lookalike = $this->createAPIRule(\uniqid() . '.xfallback.localhost');
        $this->assertSame(201, $lookalike['headers']['status-code']);
        $this->assertNotSame('verified', $lookalike['body']['status']);
        $this->cleanupRule($lookalike['body']['$id']);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', 'fallback.localhost');
        $response = $proxyClient->call(Client::METHOD_GET, '/versions');
        $this->assertSame(401, $response['headers']['status-code']);
        $this->assertIsString($response['body']);
        $this->assertStringContainsString('cannot be used for security reasons', $response['body']);
    }

    public function testCreateAPIRuleFoldsDomainCase(): void
    {
        $domain = \uniqid() . '-Case.Custom.LOCALHOST';
        $canonical = \strtolower($domain);

        $rule = $this->createAPIRule($domain);
        $this->assertEquals(201, $rule['headers']['status-code'], \json_encode($rule));
        $this->assertEquals($canonical, $rule['body']['domain']);

        // Re-read, so this pins what was persisted rather than how the create
        // response was shaped. The stored value is what the delete path and the
        // certificate providers are handed.
        $fetched = $this->getRule($rule['body']['$id']);
        $this->assertEquals(200, $fetched['headers']['status-code']);
        $this->assertEquals($canonical, $fetched['body']['domain']);

        // Deleting a mixed-case rule is the path that broke: a non-canonical
        // stored domain must not stop the rule from being removed.
        $this->cleanupRule($rule['body']['$id']);
    }

    public function testDeleteAPIRule(): void
    {
        $domain = \uniqid() . '-delete-api.custom.localhost';
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        /**
         * Test for SUCCESS
         */
        $ruleId = $this->setupAPIRule($domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/versions');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(APP_VERSION_STABLE, $response['body']['server']);

        $client = $this->clientWithoutHandover();
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $rule = $client->call(Client::METHOD_DELETE, '/proxy/rules/' . $ruleId, $headers);
        $this->assertEquals(204, $rule['headers']['status-code']);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/versions');
            $this->assertEquals(401, $response['headers']['status-code']);
        });

        /**
         * Test for FAILURE
         */
        $rule = $this->getRule($ruleId);
        $this->assertEquals(404, $rule['headers']['status-code']);
        $this->assertEquals('rule_not_found', $rule['body']['type']);

        $rule = $client->call(Client::METHOD_DELETE, '/proxy/rules/' . $ruleId, $headers);
        $this->assertEquals(404, $rule['headers']['status-code']);
        $this->assertEquals('rule_not_found', $rule['body']['type']);

        /**
         * Test for SUCCESS
         */
        $ruleId = $this->setupAPIRule($domain);

        $rules = $this->listRules([
            'queries' => [Query::equal('domain', [$domain])->toString()],
        ]);
        $this->assertEquals(1, $rules['body']['total']);
        $this->assertEquals($ruleId, $rules['body']['rules'][0]['$id']);

        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/versions');
            $this->assertEquals(200, $response['headers']['status-code']);
            $this->assertEquals(APP_VERSION_STABLE, $response['body']['server']);
        });

        $this->cleanupRule($ruleId);
    }

    public function testCreateRedirectRule(): void
    {
        $domain = \uniqid() . '-redirect.custom.localhost';

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/todos/1');
        $this->assertEquals(401, $response['headers']['status-code']);

        $siteId = $this->setupSite()['siteId'];

        $ruleId301 = $this->setupRedirectRule($domain, 'https://jsonplaceholder.typicode.com/todos/1', 301, 'site', $siteId);
        $this->assertNotEmpty($ruleId301);

        $response = $proxyClient->call(Client::METHOD_GET, '/todos/1');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['id']);

        $response = $proxyClient->call(Client::METHOD_GET, '/');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals(1, $response['body']['id']);

        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertEquals('https://jsonplaceholder.typicode.com/todos/1', $response['headers']['location']);

        $domain = \uniqid() . '-redirect-307.custom.localhost';
        $ruleId307 = $this->setupRedirectRule($domain, 'https://jsonplaceholder.typicode.com/todos/1', 307, 'site', $siteId);
        $this->assertNotEmpty($ruleId307);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
        $this->assertEquals(307, $response['headers']['status-code']);
        $this->assertEquals('https://jsonplaceholder.typicode.com/todos/1', $response['headers']['location']);

        $rules = $this->listRules([
            'queries' => [
                Query::equal('type', ['redirect'])->toString(),
                Query::equal('trigger', ['manual'])->toString(),
                Query::equal('deploymentResourceType', ['site'])->toString(),
                Query::equal('deploymentResourceId', [$siteId])->toString(),
            ],
        ]);
        $this->assertEquals(200, $rules['headers']['status-code']);
        $this->assertEquals(2, $rules['body']['total']);

        // Delete rules before the site to avoid cascade-delete races.
        $this->cleanupRule($ruleId301);
        $this->cleanupRule($ruleId307);
        $this->cleanupSite($siteId);
    }

    public function testCreateFunctionRule(): void
    {
        $domain = \uniqid() . '-function.custom.localhost';

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/ping');
        $this->assertEquals(401, $response['headers']['status-code']);

        $setup = $this->setupFunction();
        $functionId = $setup['functionId'];
        $deploymentId = $setup['deploymentId'];

        $this->assertNotEmpty($functionId);
        $this->assertNotEmpty($deploymentId);

        $ruleId = $this->setupFunctionRule($domain, $functionId);
        $this->assertNotEmpty($ruleId);

        $response = $proxyClient->call(Client::METHOD_GET, '/ping');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($functionId, $response['body']['APPWRITE_FUNCTION_ID']);

        $this->cleanupRule($ruleId);

        $this->cleanupFunction($functionId);

        $this->assertEventually(function () use ($functionId, $deploymentId) {
            $rules = $this->listRules([
                'queries' => [
                    Query::limit(1)->toString(),
                    Query::equal('type', ['deployment'])->toString(),
                    Query::equal('deploymentResourceType', ['function'])->toString(),
                    Query::equal('deploymentResourceId', [$functionId])->toString(),
                ]
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);

            $rules = $this->listRules([
                'queries' => [
                    Query::limit(1)->toString(),
                    Query::equal('type', ['deployment'])->toString(),
                    Query::equal('deploymentId', [$deploymentId])->toString()
                ]
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);
        });
    }

    public function testCreateSiteRule(): void
    {
        $domain = \uniqid() . '-site.custom.localhost';

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertEquals(401, $response['headers']['status-code']);

        $setup = $this->setupSite();
        $siteId = $setup['siteId'];
        $deploymentId = $setup['deploymentId'];

        $this->assertNotEmpty($siteId);
        $this->assertNotEmpty($deploymentId);

        $ruleId = $this->setupSiteRule($domain, $siteId);
        $this->assertNotEmpty($ruleId);
        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Contact page', $response['body']);

        // Wildcard domains automatically get verified status
        $domains = [
            \uniqid() . '.sites.localhost',
            \uniqid() . '.rebranded.localhost',
        ];
        foreach ($domains as $domain) {
            $wildcardRuleId = $this->setupSiteRule($domain, $siteId);
            $this->assertNotEmpty($wildcardRuleId);
            $rule = $this->getRule($wildcardRuleId);
            $this->assertSame(200, $rule['headers']['status-code']);
            $this->assertSame('verified', $rule['body']['status']);
            $this->cleanupRule($wildcardRuleId);
        }

        $rules = $this->listRules([
            'queries' => [
                Query::limit(1)->toString(),
                Query::equal('trigger', ['deployment'])->toString(),
                Query::equal('type', ['deployment'])->toString(),
                Query::equal('deploymentResourceType', ['site'])->toString(),
                Query::equal('deploymentResourceId', [$siteId])->toString(),
            ]
        ]);
        $this->assertEquals(200, $rules['headers']['status-code']);
        $this->assertGreaterThan(0, $rules['body']['total']);

        $this->cleanupRule($ruleId);

        $this->cleanupSite($siteId);

        $this->assertEventually(function () use ($siteId, $deploymentId) {
            $rules = $this->listRules([
                'queries' => [
                    Query::limit(1)->toString(),
                    Query::equal('type', ['deployment'])->toString(),
                    Query::equal('deploymentResourceType', ['site'])->toString(),
                    Query::equal('deploymentResourceId', [$siteId])->toString(),
                ]
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);

            $rules = $this->listRules([
                'queries' => [
                    Query::limit(1)->toString(),
                    Query::equal('type', ['deployment'])->toString(),
                    Query::equal('deploymentId', [$deploymentId])->toString()
                ]
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);
        });
    }

    public function testContestedCustomDomainRuleIsNotRouted(): void
    {
        $holder = $this->getProject();
        $claimant = $this->getProject(true);
        $siteId = $this->setupSite()['siteId'];

        $domain = \uniqid() . '-site-contested.custom.localhost';
        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);

        $unknown = $proxyClient->call(Client::METHOD_GET, '/contact');

        $ruleId = $this->setupSiteRule($domain, $siteId);
        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Contact page', $response['body']);

        $claim = $this->createAPIRuleFor($claimant['$id'], $domain);
        $this->assertSame(409, $claim['headers']['status-code']);
        $this->assertSame('rule_claim_required', $claim['body']['type']);

        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);
        $this->assertOwnershipRequired($rule['body'], $domain, $holder['$id']);

        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertSame($unknown['headers']['status-code'], $response['headers']['status-code']);
        $body = \is_string($response['body']) ? $response['body'] : \json_encode($response['body']);
        $this->assertStringNotContainsString('Contact page', $body);

        // A failed issuance leaves a certificate that was never issued, which proves nothing
        $this->storeCertificate($ruleId, $domain, null);
        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertSame($unknown['headers']['status-code'], $response['headers']['status-code']);

        // A domain that was issued one keeps serving when another project's claim is refused
        $this->storeCertificate($ruleId, $domain, DateTime::now());
        $response = $proxyClient->call(Client::METHOD_GET, '/contact');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Contact page', $response['body']);

        $rule = $this->getRule($ruleId);
        $this->assertSame('unverified', $rule['body']['status']);
        $this->assertOwnershipRequired($rule['body'], $domain, $holder['$id']);

        $sitesDomain = \uniqid() . '.' . \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $sitesRuleId = $this->setupSiteRule($sitesDomain, $siteId);
        $rule = $this->getRule($sitesRuleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('verified', $rule['body']['status']);

        $sitesClient = new Client();
        $sitesClient->setEndpoint('http://appwrite.test');
        $sitesClient->addHeader('x-appwrite-hostname', $sitesDomain);
        $response = $sitesClient->call(Client::METHOD_GET, '/contact');
        $this->assertSame(200, $response['headers']['status-code']);
        $this->assertStringContainsString('Contact page', $response['body']);

        $this->cleanupRule($ruleId);
        $this->cleanupRule($sitesRuleId);
        $this->cleanupSite($siteId);
    }

    public function testCreateSiteBranchRule(): void
    {
        $domain = \uniqid() . '-site-branch.custom.localhost';

        $setup = $this->setupSite();
        $siteId = $setup['siteId'];
        $deploymentId = $setup['deploymentId'];

        $this->assertNotEmpty($siteId);
        $this->assertNotEmpty($deploymentId);

        $ruleId = $this->setupSiteRule($domain, $siteId, 'dev');
        $this->assertNotEmpty($ruleId);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEmpty($rule['body']['deploymentId'], 'a branch-pinned rule must not adopt the resource\'s manually uploaded deployment');

        $this->cleanupRule($ruleId);
    }

    public function testCreateSiteRuleWithNullBranch(): void
    {
        $setup = $this->setupSite();
        $siteId = $setup['siteId'];
        $this->assertNotEmpty($setup['deploymentId']);

        $omitted = $this->getRule($this->setupSiteRule(\uniqid() . '-site-omitted-branch.custom.localhost', $siteId));
        $this->assertSame(200, $omitted['headers']['status-code']);

        // A null branch behaves like an omitted one instead of failing the deployment lookup
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/site', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'domain' => \uniqid() . '-site-null-branch.custom.localhost',
            'siteId' => $siteId,
            'branch' => null,
        ]);
        $this->assertSame(201, $rule['headers']['status-code']);

        $rule = $this->getRule($rule['body']['$id']);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame($omitted['body']['deploymentId'], $rule['body']['deploymentId']);
        $this->assertSame($omitted['body']['deploymentVcsProviderBranch'], $rule['body']['deploymentVcsProviderBranch']);

        $this->cleanupRule($omitted['body']['$id']);
        $this->cleanupRule($rule['body']['$id']);
        $this->cleanupSite($siteId);
    }

    public function testCreateFunctionBranchRule(): void
    {
        $domain = \uniqid() . '-function-branch.custom.localhost';

        $setup = $this->setupFunction();
        $functionId = $setup['functionId'];
        $deploymentId = $setup['deploymentId'];

        $this->assertNotEmpty($functionId);
        $this->assertNotEmpty($deploymentId);

        $ruleId = $this->setupFunctionRule($domain, $functionId, 'dev');
        $this->assertNotEmpty($ruleId);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEmpty($rule['body']['deploymentId'], 'a branch-pinned rule must not adopt the resource\'s manually uploaded deployment');

        $this->cleanupRule($ruleId);

        $this->cleanupFunction($functionId);
    }

    public function testUpdateSiteRule(): void
    {
        $first = $this->setupSite();
        $second = $this->setupSite();
        $ruleId = $this->setupSiteRule(\uniqid() . '-site-update.custom.localhost', $first['siteId']);

        /**
         * Test for SUCCESS
         */
        $rule = $this->updateSiteRule($ruleId, $second['siteId']);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame($second['siteId'], $rule['body']['deploymentResourceId']);
        $this->assertSame($second['deploymentId'], $rule['body']['deploymentId']);

        /**
         * Test for FAILURE
         */
        $rule = $this->updateSiteRule($ruleId, $second['siteId'], 'dev');
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('deployment_not_found', $rule['body']['type']);
        $this->assertSame($second['deploymentId'], $this->getRule($ruleId)['body']['deploymentId']);

        $rule = $this->updateSiteRule($ruleId, 'missing');
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_resource_not_found', $rule['body']['type']);

        $rule = $this->updateFunctionRule($ruleId, $second['siteId']);
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_not_found', $rule['body']['type']);

        $rule = $this->updateSiteRule('missing', $second['siteId']);
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_not_found', $rule['body']['type']);

        $this->cleanupRule($ruleId);
        $this->cleanupSite($first['siteId']);
        $this->cleanupSite($second['siteId']);
    }

    public function testUpdateFunctionRule(): void
    {
        $first = $this->setupFunction();
        $second = $this->setupFunction();
        $domain = \uniqid() . '-function-update.custom.localhost';
        $ruleId = $this->setupFunctionRule($domain, $first['functionId']);

        /**
         * Test for SUCCESS
         */
        $rule = $this->updateFunctionRule($ruleId, $second['functionId']);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame($second['functionId'], $rule['body']['deploymentResourceId']);
        $this->assertSame($second['deploymentId'], $rule['body']['deploymentId']);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);
        $this->assertEventually(function () use ($proxyClient, $second) {
            $response = $proxyClient->call(Client::METHOD_GET, '/ping');
            $this->assertSame(200, $response['headers']['status-code']);
            $this->assertSame($second['functionId'], $response['body']['APPWRITE_FUNCTION_ID']);
        });

        /**
         * Test for FAILURE
         */
        $rule = $this->updateFunctionRule($ruleId, $second['functionId'], 'dev');
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('deployment_not_found', $rule['body']['type']);

        $rule = $this->updateFunctionRule($ruleId, 'missing');
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_resource_not_found', $rule['body']['type']);

        $rule = $this->updateSiteRule($ruleId, $second['functionId']);
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_not_found', $rule['body']['type']);

        $this->cleanupRule($ruleId);
        $this->cleanupFunction($first['functionId']);
        $this->cleanupFunction($second['functionId']);
    }

    public function testUpdateRedirectRule(): void
    {
        $siteId = $this->setupSite()['siteId'];
        $domain = \uniqid() . '-redirect-update.custom.localhost';
        $ruleId = $this->setupRedirectRule($domain, 'https://jsonplaceholder.typicode.com/todos/1', 301, 'site', $siteId);

        /**
         * Test for SUCCESS
         */
        $rule = $this->updateRedirectRule($ruleId, 'https://jsonplaceholder.typicode.com/todos/2', 307, 'site', $siteId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('https://jsonplaceholder.typicode.com/todos/2', $rule['body']['redirectUrl']);
        $this->assertSame(307, $rule['body']['redirectStatusCode']);

        $proxyClient = new Client();
        $proxyClient->setEndpoint('http://appwrite.test');
        $proxyClient->addHeader('x-appwrite-hostname', $domain);
        $this->assertEventually(function () use ($proxyClient) {
            $response = $proxyClient->call(Client::METHOD_GET, '/', followRedirects: false);
            $this->assertSame(307, $response['headers']['status-code']);
            $this->assertSame('https://jsonplaceholder.typicode.com/todos/2', $response['headers']['location']);
        });

        /**
         * Test for FAILURE
         */
        $rule = $this->updateRedirectRule($ruleId, 'https://jsonplaceholder.typicode.com/todos/2', 307, 'function', 'missing');
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_resource_not_found', $rule['body']['type']);

        $rule = $this->updateRedirectRule($ruleId, 'https://jsonplaceholder.typicode.com/todos/2', 303, 'site', $siteId);
        $this->assertSame(400, $rule['headers']['status-code']);

        $rule = $this->updateSiteRule($ruleId, $siteId);
        $this->assertSame(404, $rule['headers']['status-code']);
        $this->assertSame('rule_not_found', $rule['body']['type']);

        $this->cleanupRule($ruleId);
        $this->cleanupSite($siteId);
    }

    public function testUpdateRule(): void
    {
        // Create function appwrite-network domain
        $functionsDomain = \explode(',', System::getEnv('_APP_DOMAIN_FUNCTIONS', ''))[0];
        $domain = \uniqid() . '-cname-api.' . $functionsDomain;

        $rule = $this->createAPIRule($domain);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verified', $rule['body']['status']);

        $this->cleanupRule($rule['body']['$id']);

        // Create site appwrite-network domain
        $sitesDomain = \explode(',', System::getEnv('_APP_DOMAIN_SITES', ''))[0];
        $domain = \uniqid() . '-cname-api.' . $sitesDomain;

        $rule = $this->createAPIRule($domain);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verified', $rule['body']['status']);

        $this->cleanupRule($rule['body']['$id']);

        // Create + update
        $domain = \uniqid() . '-cname-api.custom.com';

        $rule = $this->createAPIRule($domain);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $ruleId = $rule['body']['$id'];

        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);

        $this->cleanupRule($ruleId);
    }

    public function testGetRule()
    {
        $domain = \uniqid() . '-get.custom.localhost';
        $ruleId = $this->setupAPIRule($domain);

        $this->assertNotEmpty($ruleId);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals($domain, $rule['body']['domain']);
        $this->assertEquals('manual', $rule['body']['trigger']);
        $this->assertSame($ruleId, $rule['body']['$id']);
        $this->assertSame('api', $rule['body']['type']);
        $this->assertArrayNotHasKey('projectInternalId', $rule['body']);
        $this->assertArrayNotHasKey('certificateId', $rule['body']);
        $this->assertArrayHasKey('domain', $rule['body']);
        $this->assertArrayHasKey('redirectUrl', $rule['body']);
        $this->assertArrayHasKey('redirectStatusCode', $rule['body']);
        $this->assertArrayHasKey('deploymentResourceType', $rule['body']);
        $this->assertNull($rule['body']['deploymentResourceType']);
        $this->assertArrayHasKey('deploymentId', $rule['body']);
        $this->assertArrayHasKey('deploymentResourceId', $rule['body']);
        $this->assertArrayHasKey('deploymentVcsProviderBranch', $rule['body']);
        $this->assertArrayHasKey('logs', $rule['body']);
        $this->assertSame('', $rule['body']['renewAt']);
        // No certificate was requested for an unverified domain
        $this->assertArrayHasKey('expireAt', $rule['body']);
        $this->assertSame('', $rule['body']['expireAt']);
        $this->assertArrayHasKey('certificateStatus', $rule['body']);
        $this->assertSame('', $rule['body']['certificateStatus']);

        $this->cleanupRule($ruleId);
    }

    public function testGetRuleResponseFormats(): void
    {
        $ruleId = $this->setupAPIRule(\uniqid() . '-format.custom.localhost');
        try {
            foreach (['1.6.0', '1.7.0'] as $format) {
                $headers = array_merge([
                    'content-type' => 'application/json',
                    'x-appwrite-project' => $this->getProject()['$id'],
                    'x-appwrite-response-format' => $format,
                ], $this->getHeaders());
                $detail = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $headers);
                $list = $this->client->call(Client::METHOD_GET, '/proxy/rules', $headers, [
                    'queries' => [Query::equal('$id', [$ruleId])->toString()],
                ]);
                $this->assertSame(200, $detail['headers']['status-code']);
                $this->assertSame(200, $list['headers']['status-code']);
                $this->assertCount(1, $list['body']['rules']);
                foreach ([$detail['body'], $list['body']['rules'][0]] as $rule) {
                    $this->assertSame($ruleId, $rule['$id']);
                    $this->assertArrayHasKey('redirectUrl', $rule);
                    if ($format === '1.6.0') {
                        $this->assertSame('', $rule['resourceType']);
                        $this->assertSame('', $rule['resourceId']);
                        foreach (['deploymentResourceType', 'deploymentResourceId', 'type', 'trigger', 'triggerData', 'redirectStatusCode', 'deploymentId', 'deploymentVcsProviderBranch'] as $field) {
                            $this->assertArrayNotHasKey($field, $rule);
                        }
                    } else {
                        $this->assertSame('api', $rule['type']);
                        $this->assertNull($rule['deploymentResourceType']);
                        $this->assertArrayHasKey('deploymentResourceId', $rule);
                        $this->assertArrayNotHasKey('resourceType', $rule);
                        $this->assertArrayNotHasKey('resourceId', $rule);
                    }
                }
            }
        } finally {
            $this->cleanupRule($ruleId);
        }
    }

    public function testGetRuleFromOtherProject(): void
    {
        $other = $this->getProject(true);
        $created = $this->createAPIRuleFor($other['$id'], \uniqid() . '-other.custom.localhost');
        $this->assertSame(201, $created['headers']['status-code']);
        $ruleId = $created['body']['$id'];

        try {
            $owned = $this->getRuleFor($other['$id'], $ruleId);
            $this->assertSame(200, $owned['headers']['status-code']);
            $this->assertSame($ruleId, $owned['body']['$id']);

            // A rule belonging to another project looks just like a missing rule.
            foreach ([$ruleId, \uniqid('missing')] as $id) {
                $response = $this->getRule($id);
                $this->assertSame(404, $response['headers']['status-code']);
                $this->assertSame('rule_not_found', $response['body']['type']);
            }
        } finally {
            $this->cleanupRuleFor($other['$id'], $ruleId);
        }
    }

    public function testListRules()
    {
        $prefix = \uniqid();
        $ids = [];

        try {
            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);

            $rule1Domain = $prefix . '-list1.custom.localhost';
            $rule1Id = $this->setupAPIRule($rule1Domain);
            $this->assertNotEmpty($rule1Id);
            $ids[] = $rule1Id;

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(1, $rules['body']['total']);
            $this->assertCount(1, $rules['body']['rules']);
            $this->assertEquals($rule1Domain, $rules['body']['rules'][0]['domain']);

            $this->assertEquals('manual', $rules['body']['rules'][0]['trigger']);
            $this->assertArrayHasKey('$id', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('domain', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('type', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('redirectUrl', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('redirectStatusCode', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('deploymentResourceType', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('deploymentId', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('deploymentResourceId', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('deploymentVcsProviderBranch', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('logs', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('renewAt', $rules['body']['rules'][0]);
            $this->assertArrayHasKey('expireAt', $rules['body']['rules'][0]);
            $this->assertSame('', $rules['body']['rules'][0]['expireAt']);
            $this->assertArrayHasKey('certificateStatus', $rules['body']['rules'][0]);
            $this->assertSame('', $rules['body']['rules'][0]['certificateStatus']);

            $rule2Domain = $prefix . '-list2.custom.localhost';
            $rule2Id = $this->setupAPIRule($rule2Domain);
            $this->assertNotEmpty($rule2Id);
            $ids[] = $rule2Id;

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(2, $rules['body']['total']);
            $this->assertCount(2, $rules['body']['rules']);

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::limit(1)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(2, $rules['body']['total']);
            $this->assertCount(1, $rules['body']['rules']);

            $rules = $this->listRules([
                'queries' => [
                    Query::equal('$id', [$rule1Id])->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(1, $rules['body']['total']);
            $this->assertCount(1, $rules['body']['rules']);
            $this->assertEquals($rule1Domain, $rules['body']['rules'][0]['domain']);

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderDesc('$id')->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertCount(2, $rules['body']['rules']);
            $this->assertEquals($rule2Id, $rules['body']['rules'][0]['$id']);

            $rules = $this->listRules([
                'queries' => [
                    Query::equal('domain', [$rule2Domain])->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(1, $rules['body']['total']);
            $this->assertCount(1, $rules['body']['rules']);
            $this->assertEquals($rule2Id, $rules['body']['rules'][0]['$id']);

            $rules = $this->listRules([
                'search' => $rule1Domain,
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderDesc('$createdAt')->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $ruleIds = \array_column($rules['body']['rules'], '$id');
            $this->assertContains($rule1Id, $ruleIds);

            $rules = $this->listRules([
                'search' => $rule2Domain,
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderDesc('$createdAt')->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $ruleIds = \array_column($rules['body']['rules'], '$id');
            $this->assertContains($rule2Id, $ruleIds);

            $rules = $this->listRules([
                'search' => $rule1Id,
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderDesc('$createdAt')->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $ruleDomains = \array_column($rules['body']['rules'], 'domain');
            $this->assertContains($rule1Domain, $ruleDomains);

            $rules = $this->listRules([
                'search' => $rule2Id,
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderDesc('$createdAt')->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $ruleDomains = \array_column($rules['body']['rules'], 'domain');
            $this->assertContains($rule2Domain, $ruleDomains);

            $rules = $this->listRules([
                'queries' => [
                    Query::search('domain', $rule1Domain)->toString(),
                ],
            ]);
            $this->assertEquals(400, $rules['headers']['status-code']);
            $this->assertSame('general_query_invalid', $rules['body']['type']);

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderAsc('$id')->toString(),
                    Query::limit(1)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertCount(1, $rules['body']['rules']);
            $cursorId = $rules['body']['rules'][0]['$id'];

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                    Query::orderAsc('$id')->toString(),
                    Query::cursorAfter(new Document(['$id' => $cursorId]))->toString(),
                    Query::limit(1)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(2, $rules['body']['total']);
            $this->assertCount(1, $rules['body']['rules']);
            $this->assertNotEquals($cursorId, $rules['body']['rules'][0]['$id']);
            $this->assertContains($rules['body']['rules'][0]['$id'], [$rule1Id, $rule2Id]);

            foreach ($ids as $id) {
                $this->cleanupRule($id);
            }
            $ids = [];

            $rules = $this->listRules([
                'queries' => [
                    Query::startsWith('domain', $prefix)->toString(),
                ],
            ]);
            $this->assertEquals(200, $rules['headers']['status-code']);
            $this->assertEquals(0, $rules['body']['total']);
            $this->assertCount(0, $rules['body']['rules']);
        } finally {
            foreach ($ids as $id) {
                $this->deleteRule($id);
            }
        }
    }

    public function testListRulesFilteredCursorTotals(): void
    {
        $prefix = \uniqid();
        $ids = [];
        try {
            foreach (['a', 'b', 'c'] as $suffix) {
                $ids[] = $this->setupAPIRule($prefix . '-' . $suffix . '.custom.localhost');
            }
            [$first, $second] = $ids;
            $queries = [
                Query::equal('$id', [$first, $second])->toString(),
                Query::orderAsc('domain')->toString(),
                Query::cursorAfter(new Document(['$id' => $first]))->toString(),
                Query::limit(1)->toString(),
            ];
            foreach ([true, false] as $includeTotal) {
                $page = $this->listRules(['queries' => $queries, 'total' => $includeTotal]);
                $this->assertSame(200, $page['headers']['status-code']);
                $this->assertSame($includeTotal ? 2 : 0, $page['body']['total']);
                $this->assertSame([$second], \array_column($page['body']['rules'], '$id'));
            }
        } finally {
            foreach ($ids as $id) {
                $this->cleanupRule($id);
            }
        }
    }

    public function testListRulesCursorFromOtherProject(): void
    {
        $other = $this->getProject(true);
        $otherRule = $this->client->call(Client::METHOD_POST, '/proxy/rules/api', [
            'content-type' => 'application/json',
            'x-appwrite-project' => $other['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ], [
            'domain' => \uniqid() . '-other.custom.localhost',
        ]);
        $this->assertSame(201, $otherRule['headers']['status-code']);

        $ruleId = $this->setupAPIRule(\uniqid() . '-cursor.custom.localhost');

        /**
         * Test for SUCCESS
         */
        $page = $this->listRules([
            'queries' => [
                Query::equal('$id', [$ruleId, $otherRule['body']['$id']])->toString(),
            ],
        ]);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertSame(1, $page['body']['total']);
        $this->assertSame([$ruleId], \array_column($page['body']['rules'], '$id'));

        $rules = $this->listRules([
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $ruleId]))->toString(),
            ],
        ]);
        $this->assertSame(200, $rules['headers']['status-code']);
        $this->assertNotContains($ruleId, \array_column($rules['body']['rules'], '$id'));

        /**
         * Test for FAILURE
         */
        // Another project's rule is no cursor here, as if it did not exist.
        $rules = $this->listRules([
            'queries' => [
                Query::cursorAfter(new Document(['$id' => $otherRule['body']['$id']]))->toString(),
            ],
        ]);
        $this->assertSame(400, $rules['headers']['status-code']);
        $this->assertSame('general_cursor_not_found', $rules['body']['type']);

        $this->cleanupRule($ruleId);
        $deleted = $this->client->call(Client::METHOD_DELETE, '/proxy/rules/' . $otherRule['body']['$id'], [
            'content-type' => 'application/json',
            'x-appwrite-project' => $other['$id'],
            'x-appwrite-key' => $other['apiKey'],
        ]);
        $this->assertSame(204, $deleted['headers']['status-code']);
    }

    public function testRuleVerification(): void
    {
        $fixture = \uniqid($this->getSide() . '-');

        // 1. Site rule can verify
        $site = $this->setupSite();
        $siteId = $site['siteId'];

        $rule = $this->createSiteRule("{$fixture}.stage-site.webapp.com", $siteId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);
        $this->assertNotEmpty($rule['body']['$id']);
        $ruleId = $rule['body']['$id'];

        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals($ruleId, $rule['body']['$id']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);

        $this->cleanupRule($rule['body']['$id']);
        $this->cleanupSite($siteId);

        // 2. Function rule can verify
        $function = $this->setupFunction();
        $functionId = $function['functionId'];

        $rule = $this->createFunctionRule("{$fixture}.stage-function.webapp.com", $functionId);
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);
        $this->cleanupRule($rule['body']['$id']);

        $rule = $this->createAPIRule("{$fixture}.stage-site.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString('has incorrect CNAME value', $rule['body']['logs']);
        $this->cleanupRule($rule['body']['$id']);

        $this->cleanupFunction($functionId);

        // 3. Wrong A record fails to verify, and says so rather than asking for a CNAME
        $rule = $this->createAPIRule("{$fixture}.wrong-a-webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString("has incorrect A value '203.0.0.5'", $rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);
        $this->assertStringContainsString("has incorrect A value '203.0.0.5'", $rule['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $this->cleanupRule($ruleId);

        // 4. Correct A record can verify
        $rule = $this->createAPIRule("{$fixture}.correct-a.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);

        $this->cleanupRule($rule['body']['$id']);

        // 5. Correct CNAME record can verify (no CAA record)
        $rule = $this->createAPIRule("{$fixture}.stage.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);

        $this->cleanupRule($rule['body']['$id']);

        // 6. Missing CNAME record fails to verify
        $rule = $this->createAPIRule("{$fixture}.stage-missing-cname.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString('is missing CNAME record', $rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);
        $this->assertStringContainsString('is missing CNAME record', $rule['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $this->cleanupRule($ruleId);

        // 7. Wrong CNAME record fails to verify
        $rule = $this->createAPIRule("{$fixture}.stage-wrong-cname.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString('has incorrect CNAME value', $rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);
        $this->assertStringContainsString('has incorrect CNAME value', $rule['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $this->cleanupRule($ruleId);

        // 8. Wrong CAA record fails to verify
        $rule = $this->createAPIRule("{$fixture}.stage-wrong-caa.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString('has incorrect CAA value', $rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);
        $this->assertStringContainsString('has incorrect CAA value', $rule['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $this->cleanupRule($ruleId);

        // 9. Correct CAA record can verify
        $rule = $this->createAPIRule("{$fixture}.stage-correct-caa.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('verifying', $rule['body']['status']);
        $this->assertEmpty($rule['body']['logs']);

        $this->cleanupRule($rule['body']['$id']);
    }

    public function testRuleVerificationOfDomainAssignedToAnotherProject(): void
    {
        $fixture = \uniqid($this->getSide() . '-');

        // The domain resolves to the instance, which every project on it shares, so
        // that alone cannot say whose domain it is. Its owner published an ownership
        // proof naming a different project, which settles it against this one.
        $rule = $this->createAPIRule("{$fixture}.claimed.webapp.com");
        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertStringContainsString('is assigned to another project', $rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertEquals(400, $rule['headers']['status-code']);
        $this->assertStringContainsString('is assigned to another project', $rule['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertEquals(200, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);

        $this->cleanupRule($ruleId);
    }

    public function testContestedRuleRequiresOwnershipProof(): void
    {
        $holder = $this->getProject();
        $claimant = $this->getProject(true);
        $domain = \uniqid($this->getSide() . '-') . '.' . self::CONTESTED_ZONE;

        $rule = $this->createAPIRule($domain);
        $this->assertSame(201, $rule['headers']['status-code']);
        $this->assertSame('verifying', $rule['body']['status']);
        $ruleId = $rule['body']['$id'];

        $claim = $this->createAPIRuleFor($claimant['$id'], $domain);
        $this->assertSame(409, $claim['headers']['status-code']);
        $this->assertSame('rule_claim_required', $claim['body']['type']);
        $this->assertStringContainsString(Action::OWNERSHIP_PREFIX . $domain, $claim['body']['message']);
        $this->assertStringContainsString($claimant['$id'], $claim['body']['message']);

        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);
        $this->assertOwnershipRequired($rule['body'], $domain, $holder['$id']);

        // The A record still reaches the instance, but no longer says whose domain it is
        $rule = $this->updateRuleStatus($ruleId);
        $this->assertSame(400, $rule['headers']['status-code']);
        $this->assertSame('rule_verification_failed', $rule['body']['type']);

        $rule = $this->getRule($ruleId);
        $this->assertSame(200, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);
        $this->assertOwnershipRequired($rule['body'], $domain, $holder['$id']);

        $this->cleanupRule($ruleId);
    }

    public function testContestedRuleOfProvenHolderIsKept(): void
    {
        $claimant = $this->getProject(true);
        $holderId = \sprintf(self::HOLDER_PROJECT, $this->getSide());
        $this->setupFixedProject($holderId);
        $domain = \uniqid($this->getSide() . '-') . '.' . \sprintf(self::HOLDER_PROOF_ZONE, $this->getSide());

        try {
            $rule = $this->createAPIRuleFor($holderId, $domain);
            $this->assertSame(201, $rule['headers']['status-code']);
            $this->assertSame('verifying', $rule['body']['status']);
            $ruleId = $rule['body']['$id'];

            $claim = $this->createAPIRuleFor($claimant['$id'], $domain);
            $this->assertSame(409, $claim['headers']['status-code']);
            $this->assertSame('rule_claim_required', $claim['body']['type']);
            $this->assertStringContainsString(Action::OWNERSHIP_PREFIX . $domain, $claim['body']['message']);

            $rule = $this->getRuleFor($holderId, $ruleId);
            $this->assertSame(200, $rule['headers']['status-code']);
            $this->assertNotContains(true, \array_column($this->getOwnershipRecords($rule['body']), 'required'));

            $rule = $this->updateRuleStatusFor($holderId, $ruleId);
            $this->assertSame(200, $rule['headers']['status-code']);
            $this->assertSame('verifying', $rule['body']['status']);

            $this->cleanupRuleFor($holderId, $ruleId);
        } finally {
            $this->cleanupFixedProject($holderId);
        }
    }

    public function testContestedRuleIsTakenByProvenClaimant(): void
    {
        $claimantId = \sprintf(self::CLAIMANT_PROJECT, $this->getSide());
        $domain = \uniqid($this->getSide() . '-') . '.' . \sprintf(self::CLAIMANT_PROOF_ZONE, $this->getSide());

        $rule = $this->createAPIRule($domain);
        $this->assertSame(201, $rule['headers']['status-code']);
        $this->assertSame('unverified', $rule['body']['status']);
        $this->assertStringContainsString('is assigned to another project', $rule['body']['logs']);
        $ruleId = $rule['body']['$id'];

        $this->setupFixedProject($claimantId);

        try {
            $claim = $this->createAPIRuleFor($claimantId, $domain);
            $this->assertSame(201, $claim['headers']['status-code']);
            $this->assertSame('verifying', $claim['body']['status']);
            $claimId = $claim['body']['$id'];

            $rule = $this->getRule($ruleId);
            $this->assertSame(404, $rule['headers']['status-code']);

            $rule = $this->createAPIRule($domain);
            $this->assertSame(409, $rule['headers']['status-code']);
            $this->assertSame('rule_claim_required', $rule['body']['type']);

            $claim = $this->getRuleFor($claimantId, $claimId);
            $this->assertSame(200, $claim['headers']['status-code']);
            $this->assertNotContains(true, \array_column($this->getOwnershipRecords($claim['body']), 'required'));

            $this->cleanupRuleFor($claimantId, $claimId);
        } finally {
            $this->cleanupFixedProject($claimantId);
        }
    }

    /**
     * Attach a certificate to a rule, as no certificate is issued for a test domain
     */
    private function storeCertificate(string $ruleId, string $domain, ?string $issueDate): void
    {
        $store = function () use ($ruleId, $domain, $issueDate): void {
            global $register;
            $authorization = new Authorization();
            $dbForPlatform = $register->get('databaseFactory')($register->get('pools'), $register->get('cache'), $authorization)->platform();

            $authorization->skip(function () use ($dbForPlatform, $ruleId, $domain, $issueDate): void {
                $certificate = $dbForPlatform->createDocument('certificates', new Document([
                    'domain' => $domain,
                    'issueDate' => $issueDate,
                ]));
                $dbForPlatform->updateDocument('rules', $ruleId, new Document(['certificateId' => $certificate->getId()]));
            });
        };

        if (Coroutine::getCid() >= 0) {
            $store();
        } else {
            run($store);
        }
    }

    /**
     * @param array<string, mixed> $rule
     */
    private function assertOwnershipRequired(array $rule, string $domain, string $projectId): void
    {
        $records = $this->getOwnershipRecords($rule);
        $this->assertCount(1, $records, 'Expected one TXT ownership record: ' . \json_encode($rule['records'] ?? []));
        $this->assertSame($domain, $records[0]['name']);
        $this->assertSame($projectId, $records[0]['expected']);
        $this->assertTrue($records[0]['required']);
        $this->assertNotSame('verified', $records[0]['status']);
    }

    /**
     * @param array<string, mixed> $rule
     * @return array<array<string, mixed>>
     */
    private function getOwnershipRecords(array $rule): array
    {
        return \array_values(\array_filter(
            $rule['records'] ?? [],
            fn (array $record): bool => $record['type'] === Action::OWNERSHIP_TYPE,
        ));
    }

    public function testUpdateRuleVerificationWithSameDataUpdatesTimestamp(): void
    {
        $domain = \uniqid() . '-timestamp-test.webapp.com';
        $rule = $this->createAPIRule($domain);

        $this->assertEquals(201, $rule['headers']['status-code']);
        $this->assertEquals('unverified', $rule['body']['status']);
        $this->assertNotEmpty($rule['body']['logs']);

        $ruleId = $rule['body']['$id'];
        $initialUpdatedAt = $rule['body']['$updatedAt'];
        $initiallogs = $rule['body']['logs'];

        sleep(1);

        $updatedRule = $this->updateRuleStatus($ruleId);

        $this->assertEquals(400, $updatedRule['headers']['status-code']);
        $this->assertStringContainsString($initiallogs, $updatedRule['body']['message']);

        $ruleAfterUpdate = $this->getRule($ruleId);
        $this->assertEquals(200, $ruleAfterUpdate['headers']['status-code']);
        $this->assertEquals('unverified', $ruleAfterUpdate['body']['status']);
        $this->assertEquals($initiallogs, $ruleAfterUpdate['body']['logs']);
        $this->assertNotEquals($initialUpdatedAt, $ruleAfterUpdate['body']['$updatedAt']);

        $initialTime = new \DateTime($initialUpdatedAt);
        $updatedTime = new \DateTime($ruleAfterUpdate['body']['$updatedAt']);
        $this->assertGreaterThan($initialTime, $updatedTime);

        $this->cleanupRule($ruleId);
    }
}
