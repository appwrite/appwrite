<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Sites;

use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideClient;
use Utopia\Database\Document;
use Utopia\Database\Query;

final class SitesCustomClientTest extends Scope
{
    use SitesBase;
    use ProjectCustom;
    use SideClient;

    public function testListTemplates()
    {
        /**
         * Test for SUCCESS
         */
        // List all templates
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThan(0, $templates['body']['total']);
        $this->assertIsArray($templates['body']['templates']);

        foreach ($templates['body']['templates'] as $template) {
            $this->assertArrayHasKey('name', $template);
            $this->assertArrayHasKey('key', $template);
            $this->assertArrayHasKey('useCases', $template);
            $this->assertArrayHasKey('vcsProvider', $template);
            $this->assertArrayHasKey('frameworks', $template);
            $this->assertArrayHasKey('variables', $template);
            $this->assertArrayHasKey('screenshotDark', $template);
            $this->assertArrayHasKey('screenshotLight', $template);
            $this->assertArrayHasKey('tagline', $template);
            $this->assertIsArray($template['scopes']);
        }

        // List templates with pagination
        $templatesOffset = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(1)->toString(),
                Query::offset(2)->toString(),
            ],
        ]);
        $this->assertEquals(200, $templatesOffset['headers']['status-code']);
        $this->assertCount(1, $templatesOffset['body']['templates']);
        $this->assertEquals($templates['body']['templates'][2]['key'], $templatesOffset['body']['templates'][0]['key']);

        // List templates with filters
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('useCases', ['starter'])->toString(),
                Query::containsAny('frameworks', ['nuxt'])->toString(),
            ],
        ]);
        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThan(0, $templates['body']['total']);
        $this->assertIsArray($templates['body']['templates']);
        foreach ($templates['body']['templates'] as $template) {
            $this->assertContains($template['useCases'][0], ['starter']);
        }
        $this->assertArrayHasKey('frameworks', $templates['body']['templates'][0]);
        $this->assertContains('Nuxt', array_column($templates['body']['templates'][0]['frameworks'], 'name'));

        // List templates with pagination and filters
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::containsAny('useCases', ['starter'])->toString(),
                Query::containsAny('frameworks', ['nextjs'])->toString(),
                Query::limit(5)->toString(),
                Query::offset(0)->toString(),
            ],
        ]);

        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThan(0, $templates['body']['total']);
        $this->assertIsArray($templates['body']['templates']);
        $this->assertArrayHasKey('frameworks', $templates['body']['templates'][0]);

        foreach ($templates['body']['templates'] as $template) {
            $this->assertContains($template['useCases'][0], ['starter']);
        }

        $this->assertContains('Next.js', array_column($templates['body']['templates'][0]['frameworks'], 'name'));

        /**
         * Test for FAILURE
         */
        // List templates with a field that is not queryable
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::equal('score', [1])->toString(),
            ],
        ]);
        $this->assertEquals(400, $templates['headers']['status-code']);

        // List templates after an unknown cursor
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::cursorAfter(new Document(['$id' => 'unknown']))->toString(),
            ],
        ]);
        $this->assertEquals(400, $templates['headers']['status-code']);
    }

    public function testListTemplatesWithOldParams(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-response-format' => '2.8.0',
        ], $this->getHeaders());

        $all = $this->client->call(Client::METHOD_GET, '/sites/templates', $headers, [
            'useCases' => ['starter'],
            'frameworks' => ['nextjs'],
        ]);
        $this->assertSame(200, $all['headers']['status-code']);
        $this->assertGreaterThan(0, $all['body']['total']);
        foreach ($all['body']['templates'] as $template) {
            $this->assertContains('starter', $template['useCases']);
            $this->assertContains('nextjs', \array_column($template['frameworks'], 'key'));
        }

        $page = $this->client->call(Client::METHOD_GET, '/sites/templates', $headers, [
            'limit' => 1,
            'offset' => 1,
        ]);
        $this->assertSame(200, $page['headers']['status-code']);
        $this->assertCount(1, $page['body']['templates']);

        $first = $this->client->call(Client::METHOD_GET, '/sites/templates', $headers, ['limit' => 2]);
        $this->assertSame($first['body']['templates'][1]['key'], $page['body']['templates'][0]['key']);
    }

    public function testListTemplatesTotal(): void
    {
        $headers = array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', $headers, ['total' => true]);
        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThanOrEqual(\count($templates['body']['templates']), $templates['body']['total']);
        $this->assertGreaterThan(0, $templates['body']['total']);

        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', $headers, ['total' => false]);
        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertEquals(0, $templates['body']['total']);
        $this->assertNotEmpty($templates['body']['templates']);
    }

    public function testListTemplatesHidesInternalFields()
    {
        $templates = $this->client->call(Client::METHOD_GET, '/sites/templates', array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'queries' => [
                Query::limit(5000)->toString(),
            ],
        ]);

        $this->assertEquals(200, $templates['headers']['status-code']);
        $this->assertGreaterThan(0, $templates['body']['total']);

        $this->assertStringNotContainsString('startCommand', (string) json_encode($templates['body']));
        $this->assertStringNotContainsString('score', (string) json_encode($templates['body']));

        $template = $this->getTemplate('starter-for-nextjs');

        $this->assertEquals(200, $template['headers']['status-code']);

        $this->assertStringNotContainsString('startCommand', (string) json_encode($template['body']));
    }

    public function testGetTemplate()
    {
        /**
         * Test for SUCCESS
         */
        $template = $this->getTemplate('starter-for-react');
        $this->assertEquals(200, $template['headers']['status-code']);
        $this->assertIsArray($template['body']);
        $this->assertEquals('starter-for-react', $template['body']['key']);
        $this->assertEquals('React starter', $template['body']['name']);
        $this->assertEquals(['starter'], $template['body']['useCases']);
        $this->assertEquals('github', $template['body']['vcsProvider']);
        $this->assertEquals('Simple React application integrated with Appwrite SDK.', $template['body']['tagline']);
        $this->assertIsArray($template['body']['frameworks']);
        $this->assertIsArray($template['body']['scopes']);
        $this->assertStringContainsString('/images/sites/templates/starter-for-react-dark.png', (string) $template['body']['screenshotDark']);
        $this->assertStringContainsString('/images/sites/templates/starter-for-react-light.png', (string) $template['body']['screenshotLight']);

        /**
         * Test for FAILURE
         */
        $template = $this->getTemplate('invalid-template-id');
        $this->assertEquals(404, $template['headers']['status-code']);
    }

    public function testTemplateDeploymentCannotBeChangedByAProjectUser(): void
    {
        ['siteId' => $siteId, 'deploymentId' => $deploymentId] = $this->setupTemplateDeployment();

        $this->assertSame(401, $this->cancelDeployment($siteId, $deploymentId)['headers']['status-code']);
        $this->assertSame(401, $this->deleteDeployment($siteId, $deploymentId)['headers']['status-code']);

        $deployment = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId . '/deployments/' . $deploymentId, [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getProject()['apiKey'],
        ]);
        $this->assertSame(200, $deployment['headers']['status-code'], 'A refused user request leaves the deployment in place');

        $this->cleanupSite($siteId);
    }
}
