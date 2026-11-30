<?php

declare(strict_types=1);

namespace Tests\E2E\Services\Distribution;

use Appwrite\ID;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideServer;

final class TargetsCustomServerTest extends Scope
{
    use DistributionBase;
    use TargetsBase;
    use ProjectCustom;
    use SideServer;

    public function testGetTargetOfAnotherProject(): void
    {
        ['path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $target = $this->client->call(Client::METHOD_GET, $path . '/' . $targetId, $headers);
        $this->assertSame(404, $target['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $target['body']['type']);
    }

    public function testUpdateTargetOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $update = $this->client->call(Client::METHOD_PATCH, $path . '/' . $targetId, $headers, ['automatic' => true]);
        $this->assertSame(404, $update['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $update['body']['type']);

        $fetched = $this->getTarget($appId, $targetId);
        $this->assertSame(200, $fetched['headers']['status-code']);
        $this->assertFalse($fetched['body']['automatic']);
    }

    public function testDeleteTargetOfAnotherProject(): void
    {
        ['appId' => $appId, 'path' => $path, 'targetId' => $targetId, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $deleted = $this->client->call(Client::METHOD_DELETE, $path . '/' . $targetId, $headers);
        $this->assertSame(404, $deleted['headers']['status-code']);
        $this->assertSame('distribution_target_not_found', $deleted['body']['type']);

        $fetched = $this->getTarget($appId, $targetId);
        $this->assertSame(200, $fetched['headers']['status-code']);
        $this->assertFalse($fetched['body']['automatic']);
    }

    public function testListTargetsExcludesAnotherProject(): void
    {
        ['path' => $path, 'headers' => $headers] = $this->arrange();

        /**
         * Test for FAILURE
         */
        $list = $this->client->call(Client::METHOD_GET, $path, $headers);
        $this->assertSame(200, $list['headers']['status-code']);
        $this->assertSame(0, $list['body']['total']);
        $this->assertSame([], $list['body']['targets']);
    }

    public function testAutomaticProductionNeedsTheSubmissionsScope(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $path = '/distribution/apps/' . $appId . '/targets';
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['distribution.read', 'distribution.write']),
        ];

        /**
         * Test for FAILURE
         */
        $created = $this->client->call(Client::METHOD_POST, $path, $headers, [
            'targetId' => ID::unique(),
            'platform' => 'android',
            'identifier' => 'io.appwrite.t' . \uniqid(),
            'track' => 'production',
            'automatic' => true,
        ]);
        $this->assertSame(401, $created['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $created['body']['type']);
        $this->assertSame(0, $this->listTargets($appId)['body']['total']);

        /**
         * Test for SUCCESS
         */
        $testing = $this->client->call(Client::METHOD_POST, $path, $headers, [
            'targetId' => ID::unique(),
            'platform' => 'android',
            'identifier' => 'io.appwrite.t' . \uniqid(),
            'track' => 'internal',
            'automatic' => true,
        ]);
        $this->assertSame(201, $testing['headers']['status-code']);
        $targetId = $testing['body']['$id'];

        $manual = $this->client->call(Client::METHOD_PATCH, $path . '/' . $targetId, $headers, ['automatic' => false, 'track' => 'production']);
        $this->assertSame(200, $manual['headers']['status-code']);
        $this->assertFalse($manual['body']['automatic']);

        /**
         * Test for FAILURE
         */
        $approved = $this->client->call(Client::METHOD_PATCH, $path . '/' . $targetId, $headers, ['automatic' => true, 'track' => 'production']);
        $this->assertSame(401, $approved['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $approved['body']['type']);
        $this->assertFalse($this->getTarget($appId, $targetId)['body']['automatic']);

        /**
         * Test for SUCCESS
         */
        $headers['x-appwrite-key'] = $this->getNewKey(['distribution.read', 'distribution.write', 'distribution.submissions.write']);
        $approved = $this->client->call(Client::METHOD_PATCH, $path . '/' . $targetId, $headers, ['automatic' => true, 'track' => 'production']);
        $this->assertSame(200, $approved['headers']['status-code']);
        $this->assertTrue($approved['body']['automatic']);
        $this->assertSame('production', $approved['body']['track']);
    }

    public function testApprovedTargetChangesNeedTheSubmissionsScope(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $target = $this->createTarget($appId, ['track' => 'production', 'automatic' => true]);
        $this->assertSame(201, $target['headers']['status-code']);
        $targetId = $target['body']['$id'];
        $path = '/distribution/apps/' . $appId;
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['distribution.read', 'distribution.write']),
        ];
        $variable = [
            'variableId' => ID::unique(),
            'key' => 'RELEASE_FLAVOR',
            'value' => 'production',
        ];

        /**
         * Test for FAILURE
         */
        $command = $this->client->call(Client::METHOD_PATCH, $path . '/targets/' . $targetId, $headers, ['buildCommand' => './gradlew bundleRelease']);
        $this->assertSame(401, $command['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $command['body']['type']);
        $this->assertSame($target['body']['buildCommand'], $this->getTarget($appId, $targetId)['body']['buildCommand']);

        $source = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['providerRootDirectory' => 'mobile']);
        $this->assertSame(401, $source['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $source['body']['type']);

        $created = $this->client->call(Client::METHOD_POST, $path . '/variables', $headers, $variable);
        $this->assertSame(401, $created['headers']['status-code']);
        $this->assertSame('general_unauthorized_scope', $created['body']['type']);
        $this->assertSame(0, $this->client->call(Client::METHOD_GET, $path . '/variables', $this->headers())['body']['total']);

        /**
         * Test for SUCCESS
         */
        $renamed = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['name' => 'Renamed']);
        $this->assertSame(200, $renamed['headers']['status-code']);

        $paused = $this->client->call(Client::METHOD_PATCH, $path . '/targets/' . $targetId, $headers, ['automatic' => false]);
        $this->assertSame(200, $paused['headers']['status-code']);
        $this->assertFalse($paused['body']['automatic']);

        $command = $this->client->call(Client::METHOD_PATCH, $path . '/targets/' . $targetId, $headers, ['buildCommand' => './gradlew bundleRelease']);
        $this->assertSame(200, $command['headers']['status-code']);
        $this->assertSame('./gradlew bundleRelease', $command['body']['buildCommand']);

        $source = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['providerRootDirectory' => 'mobile']);
        $this->assertSame(200, $source['headers']['status-code']);

        $created = $this->client->call(Client::METHOD_POST, $path . '/variables', $headers, $variable);
        $this->assertSame(201, $created['headers']['status-code']);
    }

    public function testApprovedAppTriggersNeedTheSubmissionsScope(): void
    {
        $app = $this->createApp(['framework' => 'android']);
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $target = $this->createTarget($appId, ['track' => 'production', 'automatic' => true]);
        $this->assertSame(201, $target['headers']['status-code']);
        $path = '/distribution/apps/' . $appId;
        $headers = [
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
            'x-appwrite-key' => $this->getNewKey(['distribution.read', 'distribution.write']),
        ];

        /**
         * Test for SUCCESS
         */
        $paused = $this->client->call(Client::METHOD_PATCH, $path, $headers, ['enabled' => false, 'providerDeployments' => false]);
        $this->assertSame(200, $paused['headers']['status-code'], \json_encode($paused['body']));
        $this->assertFalse($paused['body']['enabled']);
        $this->assertFalse($paused['body']['providerDeployments']);

        /**
         * Test for FAILURE
         */
        foreach ([['providerDeployments' => true], ['enabled' => true], ['providerPaths' => ['lib/**']]] as $params) {
            $refused = $this->client->call(Client::METHOD_PATCH, $path, $headers, $params);
            $this->assertSame(401, $refused['headers']['status-code'], \json_encode($params));
            $this->assertSame('general_unauthorized_scope', $refused['body']['type']);
        }

        $current = $this->client->call(Client::METHOD_GET, $path, $this->headers())['body'];
        $this->assertFalse($current['enabled']);
        $this->assertFalse($current['providerDeployments']);
        $this->assertSame([], $current['providerPaths']);

        /**
         * Test for SUCCESS
         */
        $headers['x-appwrite-key'] = $this->getNewKey(['distribution.read', 'distribution.write', 'distribution.submissions.write']);
        $resumed = $this->client->call(Client::METHOD_PATCH, $path, $headers, [
            'enabled' => true,
            'providerDeployments' => true,
            'providerPaths' => ['lib/**'],
        ]);
        $this->assertSame(200, $resumed['headers']['status-code'], \json_encode($resumed['body']));
        $this->assertTrue($resumed['body']['enabled']);
        $this->assertTrue($resumed['body']['providerDeployments']);
        $this->assertSame(['lib/**'], $resumed['body']['providerPaths']);
    }

    /**
     * Creates a target in this project and an app with the same ID in another project.
     *
     * @return array{appId: string, path: string, targetId: string, headers: array<string, string>}
     */
    private function arrange(): array
    {
        $app = $this->createApp();
        $this->assertSame(201, $app['headers']['status-code']);
        $appId = $app['body']['$id'];
        $created = $this->createTarget($appId);
        $this->assertSame(201, $created['headers']['status-code']);

        $headers = $this->otherProjectHeaders();
        $this->mirrorApp($appId, $headers);

        return [
            'appId' => $appId,
            'path' => '/distribution/apps/' . $appId . '/targets',
            'targetId' => $created['body']['$id'],
            'headers' => $headers,
        ];
    }
}
