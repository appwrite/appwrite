<?php

declare(strict_types=1);

namespace Tests\Unit\Filter;

use Appwrite\Filter\BranchDomain as BranchDomainFilter;
use PHPUnit\Framework\TestCase;

final class BranchDomainTest extends TestCase
{
    public function testBranchDomain(): void
    {
        $filter = new BranchDomainFilter();

        // Branch name with slash
        $domain = $filter->apply([
            'branch' => 'feature/test',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringNotContainsString('/', (string) $domain);
        $this->assertStringStartsWith('branch-feature-test-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        // Different resources should produce different domains
        $domain2 = $filter->apply([
            'branch' => 'feature/test',
            'resourceId' => 'site789',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertNotEquals($domain, $domain2);

        // Different projects should produce different domains
        $domain2 = $filter->apply([
            'branch' => 'feature/test',
            'resourceId' => 'site123',
            'projectId' => 'proj789',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertNotEquals($domain, $domain2);

        // Some real-world branch names
        $domain = $filter->apply([
            'branch' => 'feature/SER-1234',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-feature-ser-1234-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        $domain = $filter->apply([
            'branch' => 'bugfix/fix-login',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-bugfix-fix-login-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        $domain = $filter->apply([
            'branch' => 'hotfix/v1.2.3',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-hotfix-v1-2-3-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        $domain = $filter->apply([
            'branch' => 'release/2024.01',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-release-2024-01-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        $domain = $filter->apply([
            'branch' => 'user/john/experiment',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-user-john-experi-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);

        $domain = $filter->apply([
            'branch' => 'dependabot/npm_and_yarn/lodash-4.17.21',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network'
        ]);
        $this->assertStringStartsWith('branch-dependabot-npm-a-', $domain);
        $this->assertStringEndsWith('.appwrite.network', $domain);
    }

    public function testResourceHashSeparatesProjectAndResource(): void
    {
        $filter = new BranchDomainFilter();

        $first = $filter->apply(['branch' => 'main', 'resourceId' => 'site1', 'projectId' => '23', 'sitesDomain' => 'appwrite.network']);
        $second = $filter->apply(['branch' => 'main', 'resourceId' => 'site12', 'projectId' => '3', 'sitesDomain' => 'appwrite.network']);

        $this->assertNotSame($first, $second);
        $this->assertSame('branch-main-' . \substr(\hash('sha256', '23:site1:main'), 0, BranchDomainFilter::RESOURCE_HASH_LENGTH) . '.appwrite.network', $first);
    }

    public function testOldDomainsAreUnchanged(): void
    {
        $domains = (new BranchDomainFilter())->oldDomains([
            'branch' => 'feature/login',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network',
        ]);

        $this->assertSame([
            'branch-feature-login-4b08480.appwrite.network',
            'branch-feature-login-9cff6d18ba9545bf.appwrite.network',
        ], $domains);
    }

    public function testInvalidHostnameIsRefused(): void
    {
        // A sites domain carrying a path is enough to break the result, as the
        // unsanitized branch "/" once did for every dependabot preview rule.
        $this->expectException(\InvalidArgumentException::class);

        (new BranchDomainFilter())->apply([
            'branch' => 'main',
            'resourceId' => 'site123',
            'projectId' => 'proj456',
            'sitesDomain' => 'appwrite.network/path'
        ]);
    }
}
