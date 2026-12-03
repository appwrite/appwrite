<?php

declare(strict_types=1);

namespace Tests\Unit\Event\Message;

use Appwrite\Event\Message\Build;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Document;

final class BuildTest extends TestCase
{
    private function message(?int $timeout): Build
    {
        return new Build(
            project: new Document(['$id' => 'project-id', '$sequence' => '42']),
            resource: new Document(['$id' => 'site-id', '$collection' => 'sites']),
            deployment: new Document(['$id' => 'deployment-id']),
            type: BUILD_TYPE_DEPLOYMENT,
            template: new Document(),
            platform: ['apiHostname' => 'localhost'],
            timeout: $timeout,
        );
    }

    public function testTimeoutReachesTheWorkerPayload(): void
    {
        $payload = $this->message(137)->toArray();

        $this->assertSame(137, $payload['timeout']);
        $this->assertSame(137, Build::fromArray($payload)->timeout);
    }

    public function testNoTimeoutLeavesTheWorkerDefault(): void
    {
        $payload = $this->message(null)->toArray();

        // The Builds worker falls back to _APP_COMPUTE_BUILD_TIMEOUT on null
        $this->assertNull($payload['timeout']);
        $this->assertNull(Build::fromArray($payload)->timeout);
        $this->assertNull(Build::fromArray(['type' => BUILD_TYPE_DEPLOYMENT])->timeout);
    }

    public function testEnrichedFieldsRoundTripWithoutLeakingSecrets(): void
    {
        $message = new Build(
            project: new Document([
                '$id' => 'project-id',
                '$sequence' => '42',
                'name' => 'Demo Project',
                'database' => 'appwrite',
                'region' => 'fra',
                'parentId' => 'parent-proj',
                'environmentId' => 'env-preview',
                '$permissions' => ['read("team:team-1")', 'write("team:team-1")'],
            ]),
            resource: new Document([
                '$id' => 'site-id',
                '$collection' => 'sites',
                'name' => 'Demo Site',
                'vars' => [['key' => 'SECRET', 'value' => 'do-not-leak']],
                'varsProject' => [['key' => 'PROJ_SECRET', 'value' => 'do-not-leak']],
            ]),
            deployment: new Document(['$id' => 'deployment-id']),
            type: BUILD_TYPE_DEPLOYMENT,
            template: new Document(),
            platform: ['apiHostname' => 'localhost'],
            timeout: 300,
            installation: new Document([
                '$id' => 'inst-1',
                'provider' => 'github',
                'providerInstallationId' => '999',
                'personal' => false,
                'personalAccessToken' => 'gho_secret',
                'personalRefreshToken' => 'ghr_secret',
            ]),
            previewDomain: 'abc.sites.appwrite.network',
        );

        $payload = $message->toArray();

        $this->assertSame('Demo Project', $payload['project']['name']);
        $this->assertSame('parent-proj', $payload['project']['parentId']);
        $this->assertSame('env-preview', $payload['project']['environmentId']);
        $this->assertSame(['team:team-1'], $payload['project']['readPermissions']);
        $this->assertArrayNotHasKey('vars', $payload['resource']);
        $this->assertArrayNotHasKey('varsProject', $payload['resource']);
        $this->assertSame([
            '$id' => 'inst-1',
            'provider' => 'github',
            'providerInstallationId' => '999',
            'personal' => false,
        ], $payload['installation']);
        $this->assertSame('abc.sites.appwrite.network', $payload['previewDomain']);

        $restored = Build::fromArray($payload);
        $this->assertSame('inst-1', $restored->installation?->getId());
        $this->assertSame('abc.sites.appwrite.network', $restored->previewDomain);
    }
}
