<?php

declare(strict_types=1);

namespace Tests\E2E\Services\VCSGitea;

use Appwrite\Tests\Async\Exceptions\Critical;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\E2E\Client;
use Tests\E2E\Scopes\ProjectCustom;
use Tests\E2E\Scopes\Scope;
use Tests\E2E\Scopes\SideConsole;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Id;
use Utopia\Database\Query;
use Utopia\Database\Role;
use Utopia\System\System;

final class VCSGiteaConsoleClientTest extends Scope
{
    use VCSGiteaBase;
    use ProjectCustom;
    use SideConsole;

    // Admin user created by gitea-bootstrap (docker-compose.override.yml, `gitea` profile)
    private const GITEA_USERNAME = 'appwrite';
    private const GITEA_PASSWORD = 'password';
    private const GITEA_USERNAME_SECOND = 'appwrite2';

    private array $giteaCookies = [];

    public function testCreateInstallation(): void
    {
        $installation = $this->createInstallationHelper();

        $this->assertNotEmpty($installation['$id']);
        $this->assertEquals('gitea', $installation['provider']);
        $this->assertEquals(self::GITEA_USERNAME, $installation['organization']);
        $this->assertNotEmpty($installation['providerInstallationId']);
    }

    public function testCreateDeploymentFromGitPush(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'function-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repositoryName . '.git';

        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        $this->writeFunctionHelper($workdir, 'gitea-v1');
        $this->gitHelper('git add index.js && git commit -m "Add function"', $workdir);
        $this->gitHelper('git push origin main', $workdir);

        $function = $this->client->call(Client::METHOD_POST, '/functions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Gitea VCS',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 15,
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        // Connecting the repository must register a push webhook in Gitea
        $hooks = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/hooks');
        $this->assertEquals(200, $hooks['headers']['status-code']);
        $matching = \array_filter($hooks['body'], fn ($hook) => \str_contains($hook['config']['url'] ?? '', '/v1/vcs/gitea/events'));
        $this->assertNotEmpty($matching, 'No Appwrite webhook registered in Gitea: ' . \json_encode($hooks['body']));

        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/vcs', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'type' => 'branch',
            'reference' => 'main',
            'activate' => true,
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code'], \json_encode($deployment['body']));

        $this->waitForDeploymentReadyHelper($functionId, $deployment['body']['$id']);
        $this->assertEventually(fn () => $this->assertExecutionOutputHelper($functionId, 'gitea-v1'), 30000, 1000);

        // Connecting the repository can auto-create a deployment alongside the
        // explicit one, so collect every pre-push deployment; only a deployment
        // absent from this list can be the webhook's.
        $knownIds = $this->listDeploymentIdsHelper($functionId);

        $this->writeFunctionHelper($workdir, 'gitea-v2');
        $this->gitHelper('git add index.js && git commit -m "Update function"', $workdir);
        $this->gitHelper('git push origin main', $workdir);

        $webhookDeploymentId = $this->waitForNewDeploymentReadyHelper($functionId, $knownIds);
        $this->assertNotContains($webhookDeploymentId, $knownIds);
        $this->assertEventually(fn () => $this->assertExecutionOutputHelper($functionId, 'gitea-v2'), 30000, 1000);

        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        // A rule pinned to a branch starts on that branch's newest ready build.
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/function', $headers, [
            'domain' => \uniqid() . '-gitea-branch.custom.localhost',
            'functionId' => $functionId,
            'branch' => 'main',
        ]);
        $this->assertEquals(201, $rule['headers']['status-code'], \json_encode($rule['body']));
        $this->assertEquals($webhookDeploymentId, $rule['body']['deploymentId']);
        $ruleId = $rule['body']['$id'];

        // A build that is never activated does not reach activate(), so only the
        // branch rebind in finalize() can move the rule to it.
        $unactivated = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/vcs', $headers, [
            'type' => 'branch',
            'reference' => 'main',
            'activate' => false,
        ]);
        $this->assertEquals(202, $unactivated['headers']['status-code'], \json_encode($unactivated['body']));
        $unactivatedId = $unactivated['body']['$id'];
        $this->waitForDeploymentReadyHelper($functionId, $unactivatedId);

        $this->assertEventually(function () use ($ruleId, $headers, $unactivatedId) {
            $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $headers);
            $this->assertEquals($unactivatedId, $rule['body']['deploymentId'], \json_encode($rule['body']));
        }, 30000, 1000);

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $headers);
        $this->assertEquals($webhookDeploymentId, $function['body']['deploymentId'], 'an unactivated build must not become the function\'s own deployment');

        // Activating a build of the branch repoints the rule too, which the
        // manual route used to skip for anything pinned to a branch.
        $activated = $this->client->call(Client::METHOD_PATCH, '/functions/' . $functionId . '/deployment', $headers, [
            'deploymentId' => $webhookDeploymentId,
        ]);
        $this->assertEquals(200, $activated['headers']['status-code'], \json_encode($activated['body']));

        $this->assertEventually(function () use ($ruleId, $headers, $webhookDeploymentId) {
            $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $headers);
            $this->assertEquals($webhookDeploymentId, $rule['body']['deploymentId'], \json_encode($rule['body']));
        }, 30000, 1000);
    }

    /**
     * A custom domain pinned to a branch serves that branch's newest build, which need
     * not be the active deployment. Retention deletes non-active deployments past the
     * window, and deleting one deletes the rules pointing at it, so it used to take the
     * user's domain down with the build.
     */
    public function testDeploymentRetentionKeepsTheBuildBehindABranchDomain(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'retention-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repositoryName . '.git';
        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        $this->writeFunctionHelper($workdir, 'retention');
        $this->gitHelper('git add index.js && git commit -m "Add function"', $workdir);
        $this->gitHelper('git push origin main', $workdir);
        $this->gitHelper('git push origin main:feature', $workdir);

        $branch = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/branches/main');
        $this->assertSame(200, $branch['headers']['status-code'], \json_encode($branch['body']));
        $this->waitForPushHelper($repositoryName, 'main', $branch['body']['commit']['id']);
        $this->waitForPushHelper($repositoryName, 'feature', $branch['body']['commit']['id']);

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Gitea retention',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 15,
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
            'deploymentRetention' => 1,
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        $deploy = function (string $branch, bool $activate) use ($functionId, $headers): string {
            $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/vcs', $headers, [
                'type' => 'branch',
                'reference' => $branch,
                'activate' => $activate,
            ]);
            $this->assertEquals(202, $deployment['headers']['status-code'], \json_encode($deployment['body']));
            $this->waitForDeploymentReadyHelper($functionId, $deployment['body']['$id']);

            return $deployment['body']['$id'];
        };

        $activeId = $deploy('main', true);
        $rule = $this->client->call(Client::METHOD_POST, '/proxy/rules/function', $headers, [
            'domain' => \uniqid() . '-gitea-retention.custom.localhost',
            'functionId' => $functionId,
            'branch' => 'main',
        ]);
        $this->assertEquals(201, $rule['headers']['status-code'], \json_encode($rule['body']));
        $ruleId = $rule['body']['$id'];

        // A build of the pinned branch that is never activated moves the domain off the active deployment.
        $pinnedId = $deploy('main', false);
        $this->assertEventually(function () use ($ruleId, $headers, $pinnedId) {
            $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $headers);
            $this->assertEquals($pinnedId, $rule['body']['deploymentId'], \json_encode($rule['body']));
        }, 30000, 1000);
        $staleId = $deploy('feature', false);

        foreach ([$pinnedId, $staleId] as $deploymentId) {
            $stdout = '';
            $stderr = '';
            $timeTravel = (new Command('docker'))
                ->argument('exec')
                ->argument('appwrite')
                ->argument('task-time-travel')
                ->argument('--projectId=' . $projectId)
                ->argument('--resourceType=deployment')
                ->argument('--resourceId=' . $deploymentId)
                ->argument('--createdAt=2020-01-01T00:00:00Z');
            $code = Console::execute($timeTravel, '', $stdout, $stderr);
            $this->assertSame(0, $code, "Time-travel command failed with code $code: $stderr ($stdout)");
        }

        $stdout = '';
        $stderr = '';
        $code = Console::execute((new Command('docker'))->argument('exec')->argument('appwrite')->argument('maintenance')->argument('--type=trigger'), '', $stdout, $stderr);
        $this->assertSame(0, $code, "Maintenance command failed with code $code: $stderr ($stdout)");

        // The unprotected old build going away shows retention ran for this function.
        $this->assertEventually(function () use ($functionId, $staleId) {
            $this->assertNotContains($staleId, $this->listDeploymentIdsHelper($functionId));
        }, 60000, 1000);

        $deployments = $this->listDeploymentIdsHelper($functionId);
        $this->assertContains($activeId, $deployments, 'the active deployment is kept');
        $this->assertContains($pinnedId, $deployments, 'the build behind the custom domain is kept');

        $rule = $this->client->call(Client::METHOD_GET, '/proxy/rules/' . $ruleId, $headers);
        $this->assertEquals(200, $rule['headers']['status-code'], 'the custom domain survives retention');
        $this->assertEquals($pinnedId, $rule['body']['deploymentId']);
    }

    public function testCreateDuplicateDeploymentWithRootDirectory(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'function-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repository['body']['name'] . '.git';

        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        foreach (['api', 'web'] as $directory) {
            \mkdir($workdir . '/functions/' . $directory, 0o777, true);
            \file_put_contents($workdir . '/functions/' . $directory . '/index.js', "module.exports = async (context) => context.res.send('{$directory}:' + process.env.APPWRITE_VCS_ROOT_DIRECTORY);\n");
        }
        $this->gitHelper('git add functions && git commit -m "Add functions"', $workdir);
        $this->gitHelper('git push origin main', $workdir);

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Gitea root directory',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'timeout' => 15,
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
            'providerRootDirectory' => 'functions/api',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/vcs', $headers, [
            'type' => 'branch',
            'reference' => 'main',
            'activate' => true,
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code'], \json_encode($deployment['body']));
        $this->waitForDeploymentReadyHelper($functionId, $deployment['body']['$id']);

        $function = $this->client->call(Client::METHOD_PUT, '/functions/' . $functionId, $headers, [
            'name' => 'Gitea root directory',
            'execute' => [Role::any()->toString()],
            'providerRootDirectory' => 'functions/web',
        ]);
        $this->assertEquals(200, $function['headers']['status-code'], \json_encode($function['body']));

        $duplicate = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/duplicate', $headers, [
            'deploymentId' => $deployment['body']['$id'],
        ]);
        $this->assertEquals(202, $duplicate['headers']['status-code'], \json_encode($duplicate['body']));
        $this->waitForDeploymentReadyHelper($functionId, $duplicate['body']['$id']);

        $this->assertEventually(fn () => $this->assertExecutionOutputHelper($functionId, 'web:functions/web'), 30000, 1000);
    }

    /**
     * A tag template builds on a branch clone, which already has the branch
     * checked out; a branch template resolves the head commit and builds on a
     * detached commit clone.
     *
     * @return \Iterator<string, array{string, (string | null)}>
     */
    public static function templateReferences(): \Iterator
    {
        yield 'branch clone' => ['tag', null];
        yield 'commit clone' => ['branch', 'main'];
    }

    #[DataProvider('templateReferences')]
    public function testCreateTemplateDeploymentIntoRepository(string $type, ?string $reference): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'function-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $template = $this->client->call(Client::METHOD_GET, '/functions/templates/starter', $headers);
        $this->assertEquals(200, $template['headers']['status-code'], \json_encode($template['body']));

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Gitea template',
            'execute' => [Role::any()->toString()],
            'runtime' => 'node-22',
            'entrypoint' => 'src/main.js',
            'commands' => 'npm install',
            'timeout' => 15,
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        $deployment = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/deployments/template', $headers, [
            'repository' => $template['body']['providerRepositoryId'],
            'owner' => $template['body']['providerOwner'],
            'rootDirectory' => 'node/starter',
            'type' => $type,
            'reference' => $reference ?? $template['body']['providerVersion'],
            'activate' => true,
        ]);
        $this->assertEquals(202, $deployment['headers']['status-code'], \json_encode($deployment['body']));
        $deploymentId = $deployment['body']['$id'];

        $this->waitForDeploymentReadyHelper($functionId, $deploymentId);

        $branch = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/branches/main');
        $this->assertEquals(200, $branch['headers']['status-code'], \json_encode($branch['body']));
        $this->assertStringStartsWith('Create Gitea template function', $branch['body']['commit']['message']);

        $deployment = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, $headers);
        $this->assertEquals(200, $deployment['headers']['status-code']);
        $this->assertSame($branch['body']['commit']['id'], $deployment['body']['providerCommitHash']);

        $file = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/contents/src/main.js?ref=main');
        $this->assertEquals(200, $file['headers']['status-code'], \json_encode($file['body']));
    }

    public function testDetectionReadsVariablesFromDotenv(): void
    {
        $projectId = $this->getProject()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'dotenv-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repository['body']['name'] . '.git';

        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        \file_put_contents($workdir . '/package.json', "{\"name\": \"dotenv\", \"main\": \"index.js\"}\n");
        $this->writeFunctionHelper($workdir, 'dotenv');
        \file_put_contents($workdir . '/.env', "# Defaults\nPLAIN=value # inline comment\nQUOTED=\"keeps # inside quotes\"\nUNSET=null\nSECRET=pa#ss\nexport EXPORTED=yes\n");
        $this->gitHelper('git add . && git commit -m "Add function with .env"', $workdir);
        $this->gitHelper('git push origin main', $workdir);

        $detection = $this->client->call(Client::METHOD_POST, '/vcs/github/installations/' . $installationId . '/detections', $headers, [
            'providerRepositoryId' => (string) $repository['body']['id'],
            'type' => 'runtime',
        ]);
        $this->assertEquals(200, $detection['headers']['status-code'], \json_encode($detection['body']));

        $this->assertSame('', $detection['body']['framework']);

        $variables = \array_column($detection['body']['variables'], 'value', 'name');
        \ksort($variables);
        $this->assertSame([
            'EXPORTED' => 'yes',
            'PLAIN' => 'value',
            'QUOTED' => 'keeps # inside quotes',
            'SECRET' => 'pa#ss',
            'UNSET' => 'null',
        ], $variables);
    }

    public function testDetectionRejectsDistributionTypeWhileDisabled(): void
    {
        if ($this->getConsoleVariables()['_APP_DISTRIBUTION_ENABLED'] ?? false) {
            $this->markTestSkipped('Distribution is enabled, so mobile detection is offered.');
        }

        $installationId = $this->createInstallationHelper()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());

        /**
         * Test for FAILURE
         */
        $detection = $this->client->call(Client::METHOD_POST, '/vcs/github/installations/' . $installationId . '/detections', $headers, [
            'providerRepositoryId' => '1',
            'type' => 'distribution',
        ]);
        $this->assertSame(400, $detection['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $detection['body']['type']);

        $list = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationId . '/providerRepositories', $headers, [
            'type' => 'distribution',
        ]);
        $this->assertSame(400, $list['headers']['status-code']);
        $this->assertSame('general_argument_invalid', $list['body']['type']);
    }

    public function testDetectionFindsFunctionFramework(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'express-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repository['body']['name'] . '.git';

        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        \file_put_contents($workdir . '/package.json', "{\"name\": \"api\", \"main\": \"server.js\", \"dependencies\": {\"express\": \"^5.0.0\"}}\n");
        \file_put_contents($workdir . '/server.js', "const app = require('express')();\napp.get('/', (req, res) => res.send('ok'));\napp.listen(process.env.PORT);\n");
        $this->gitHelper('git add . && git commit -m "Add Express app"', $workdir);
        $this->gitHelper('git push origin main', $workdir);

        $detection = $this->client->call(Client::METHOD_POST, '/vcs/github/installations/' . $installationId . '/detections', $headers, [
            'providerRepositoryId' => (string) $repository['body']['id'],
            'type' => 'runtime',
        ]);
        $this->assertEquals(200, $detection['headers']['status-code'], \json_encode($detection['body']));
        $this->assertStringStartsWith('node-', $detection['body']['runtime']);
        $this->assertSame('express', $detection['body']['framework']);
    }

    public function testUpdateSiteKeepsRepositoryOnNull(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'site-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $providerRepositoryId = (string) $repository['body']['id'];

        $site = $this->client->call(Client::METHOD_POST, '/sites', $headers, [
            'siteId' => Id::unique(),
            'name' => 'Gitea site',
            'framework' => 'other',
            'buildRuntime' => 'node-22',
            'installationId' => $installationId,
            'providerRepositoryId' => $providerRepositoryId,
            'providerBranch' => 'main',
        ]);
        $this->assertSame(201, $site['headers']['status-code'], \json_encode($site['body']));
        $siteId = $site['body']['$id'];

        // An explicit null keeps the site connected rather than resetting it to the empty default, which disconnects
        $site = $this->client->call(Client::METHOD_PUT, '/sites/' . $siteId, $headers, [
            'name' => 'Gitea site renamed',
            'framework' => 'other',
            'providerRepositoryId' => null,
        ]);
        $this->assertSame(200, $site['headers']['status-code'], \json_encode($site['body']));

        $site = $this->client->call(Client::METHOD_GET, '/sites/' . $siteId, $headers);
        $this->assertSame(200, $site['headers']['status-code']);
        $this->assertSame('Gitea site renamed', $site['body']['name']);
        $this->assertSame($installationId, $site['body']['installationId']);
        $this->assertSame($providerRepositoryId, $site['body']['providerRepositoryId']);
        $this->assertSame('main', $site['body']['providerBranch']);

        $this->client->call(Client::METHOD_DELETE, '/sites/' . $siteId, $headers);
    }

    public function testGitAutomationSwitches(): void
    {
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'automation-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];
        $repositoryPath = '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName;

        $switches = [
            'Automation enabled' => [],
            'Automation without deployments' => ['providerDeployments' => false],
            'Automation without comments' => ['providerComments' => false],
            'Automation without statuses' => ['providerStatuses' => false],
        ];
        $functionIds = [];
        foreach ($switches as $name => $params) {
            $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
                'functionId' => Id::unique(),
                'name' => $name,
                'runtime' => 'node-22',
                'entrypoint' => 'index.js',
                'installationId' => $installationId,
                'providerRepositoryId' => (string) $repository['body']['id'],
                'providerBranch' => 'main',
                ...$params,
            ]);
            $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
            $functionIds[$name] = $function['body']['$id'];
        }

        $workdir = \sys_get_temp_dir() . '/vcs-gitea-' . \uniqid();
        $endpoint = System::getEnv('_APP_VCS_GITEA_ENDPOINT', 'http://gitea:3000');
        $remote = \str_replace('://', '://' . self::GITEA_USERNAME . ':' . self::GITEA_PASSWORD . '@', $endpoint)
            . '/' . self::GITEA_USERNAME . '/' . $repositoryName . '.git';

        $this->gitHelper("git clone {$remote} {$workdir}", \sys_get_temp_dir());
        $this->gitHelper('git checkout -b automation', $workdir);
        $this->writeFunctionHelper($workdir, 'automation');
        $this->gitHelper('git add index.js && git commit -m "Add function"', $workdir);
        $this->gitHelper('git push origin automation', $workdir);

        $pullRequest = $this->giteaApiHelper(Client::METHOD_POST, $repositoryPath . '/pulls', [
            'title' => 'Automation',
            'head' => 'automation',
            'base' => 'main',
        ]);
        $this->assertEquals(201, $pullRequest['headers']['status-code'], \json_encode($pullRequest['body']));
        $commitHash = $pullRequest['body']['head']['sha'];

        $this->waitForNewDeploymentReadyHelper($functionIds['Automation enabled'], []);
        $this->waitForNewDeploymentReadyHelper($functionIds['Automation without comments'], []);
        $this->waitForNewDeploymentReadyHelper($functionIds['Automation without statuses'], []);

        $this->assertEventually(function () use ($repositoryPath, $commitHash) {
            $statuses = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/commits/' . $commitHash . '/statuses');
            $this->assertEquals(200, $statuses['headers']['status-code']);

            $contexts = \implode("\n", \array_column($statuses['body'], 'context'));
            $this->assertStringContainsString('Automation enabled', $contexts);
            $this->assertStringContainsString('Automation without comments', $contexts);
            $this->assertStringNotContainsString('Automation without statuses', $contexts);
        }, 60000, 1000);

        $this->assertEventually(function () use ($repositoryPath, $pullRequest) {
            $comments = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/issues/' . $pullRequest['body']['number'] . '/comments');
            $this->assertEquals(200, $comments['headers']['status-code']);

            $summary = \implode("\n", \array_column($comments['body'], 'body'));
            $this->assertStringContainsString('Automation enabled', $summary);
            $this->assertStringContainsString('Automation without statuses', $summary);
            $this->assertStringNotContainsString('Automation without comments', $summary);
        }, 60000, 1000);

        $this->assertSame([], $this->listDeploymentIdsHelper($functionIds['Automation without deployments']));
    }

    public function testClosePullRequestRemovesAuthorization(): void
    {
        /**
         * Test for SUCCESS
         */
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders());
        $installationId = $this->createInstallationHelper()['$id'];
        $this->createGiteaUserHelper(self::GITEA_USERNAME_SECOND, self::GITEA_PASSWORD);

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'pull-requests-' . Id::unique(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];
        $repositoryPath = '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName;

        $fork = $this->giteaApiHelper(Client::METHOD_POST, $repositoryPath . '/forks', [
            'name' => $repositoryName,
        ], username: self::GITEA_USERNAME_SECOND);
        $this->assertEquals(202, $fork['headers']['status-code'], \json_encode($fork['body']));

        $forkPath = '/api/v1/repos/' . self::GITEA_USERNAME_SECOND . '/' . $repositoryName;
        $this->assertEventually(function () use ($forkPath) {
            $branch = $this->giteaApiHelper(Client::METHOD_GET, $forkPath . '/branches/main', username: self::GITEA_USERNAME_SECOND);
            $this->assertEquals(200, $branch['headers']['status-code'], \json_encode($branch['body']));
            $this->assertNotEmpty($branch['body']['commit']['id']);
        }, 30000, 1000);

        $function = $this->client->call(Client::METHOD_POST, '/functions', $headers, [
            'functionId' => Id::unique(),
            'name' => 'Gitea pull requests',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));

        $pullRequestIds = [];
        $authorizePath = '';
        foreach (['first', 'second'] as $branch) {
            $file = $this->giteaApiHelper(Client::METHOD_POST, $forkPath . '/contents/index.js', [
                'branch' => 'main',
                'new_branch' => $branch,
                'content' => \base64_encode("module.exports = async (context) => context.res.send('{$branch}');\n"),
            ], username: self::GITEA_USERNAME_SECOND);
            $this->assertEquals(201, $file['headers']['status-code'], \json_encode($file['body']));

            $pullRequest = $this->giteaApiHelper(Client::METHOD_POST, $repositoryPath . '/pulls', [
                'title' => $branch,
                'head' => self::GITEA_USERNAME_SECOND . ':' . $branch,
                'base' => 'main',
            ], username: self::GITEA_USERNAME_SECOND);
            $this->assertEquals(201, $pullRequest['headers']['status-code'], \json_encode($pullRequest['body']));
            $pullRequestId = (string) $pullRequest['body']['number'];
            $pullRequestIds[] = $pullRequestId;

            // Follow the authorization link Appwrite posts on the external pull request.
            $this->assertEventually(function () use ($repositoryPath, $pullRequestId, $installationId, &$authorizePath) {
                $comments = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/issues/' . $pullRequestId . '/comments');
                $this->assertEquals(200, $comments['headers']['status-code']);

                foreach ($comments['body'] as $comment) {
                    if (\preg_match('/repositoryId=([^&\s)]+)/', $comment['body'], $matches)) {
                        $authorizePath = '/vcs/github/installations/' . $installationId . '/repositories/' . $matches[1];
                        return;
                    }
                }

                $this->fail('Appwrite has not posted the authorization link yet.');
            }, 30000, 1000);

            $authorize = $this->client->call(Client::METHOD_PATCH, $authorizePath, $headers, [
                'providerPullRequestId' => $pullRequestId,
            ]);
            $this->assertEquals(204, $authorize['headers']['status-code'], $authorize['body']['message'] ?? '');
        }

        // Removing the first of two IDs used to leave a gap and fail database validation.
        $close = $this->giteaApiHelper(Client::METHOD_PATCH, $repositoryPath . '/pulls/' . $pullRequestIds[0], [
            'state' => 'closed',
        ]);
        $this->assertEquals(201, $close['headers']['status-code'], \json_encode($close['body']));

        $reopen = $this->giteaApiHelper(Client::METHOD_PATCH, $repositoryPath . '/pulls/' . $pullRequestIds[0], [
            'state' => 'open',
        ]);
        $this->assertEquals(201, $reopen['headers']['status-code'], \json_encode($reopen['body']));

        $this->assertEventually(function () use ($authorizePath, $headers, $pullRequestIds) {
            $authorize = $this->client->call(Client::METHOD_PATCH, $authorizePath, $headers, [
                'providerPullRequestId' => $pullRequestIds[0],
            ]);
            $this->assertEquals(204, $authorize['headers']['status-code'], $authorize['body']['message'] ?? '');
        }, 30000, 1000);

        /**
         * Test for FAILURE
         */
        // Closing the first pull request must preserve the second one's authorization.
        $authorize = $this->client->call(Client::METHOD_PATCH, $authorizePath, $headers, [
            'providerPullRequestId' => $pullRequestIds[1],
        ]);
        $this->assertEquals(409, $authorize['headers']['status-code']);
        $this->assertEquals('provider_contribution_conflict', $authorize['body']['type']);
    }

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

    /**
     * Gitea processes a push asynchronously, so a hook created before it is processed still receives it.
     */
    private function waitForPushHelper(string $repositoryName, string $branch, string $commit): void
    {
        $this->assertEventually(function () use ($repositoryName, $branch, $commit): void {
            $feeds = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/activities/feeds');
            $this->assertSame(200, $feeds['headers']['status-code'], \json_encode($feeds['body']));

            $pushes = \array_filter($feeds['body'], fn (array $activity): bool => ($activity['op_type'] ?? '') === 'commit_repo'
                && \in_array($activity['ref_name'] ?? '', [$branch, 'refs/heads/' . $branch], true)
                && \str_contains((string) ($activity['content'] ?? ''), $commit));
            $this->assertNotEmpty($pushes, "Gitea has not processed the push of {$commit} to {$branch} yet.");
        }, 30000, 500);
    }

    private function gitHelper(string $command, string $directory): void
    {
        $identity = '-c user.email=gitea@appwrite.io -c user.name=' . self::GITEA_USERNAME;
        $command = \str_replace('git commit', "git {$identity} commit", $command);

        \exec('cd ' . \escapeshellarg($directory) . ' && ' . $command . ' 2>&1', $output, $exitCode);

        $this->assertSame(0, $exitCode, "Git command failed: {$command}\n" . \implode("\n", $output));
    }

    private function writeFunctionHelper(string $workdir, string $output): void
    {
        \file_put_contents($workdir . '/index.js', "module.exports = async (context) => context.res.send('{$output}');\n");
    }

    private function waitForDeploymentReadyHelper(string $functionId, string $deploymentId): void
    {
        $this->assertEventually(function () use ($functionId, $deploymentId) {
            $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments/' . $deploymentId, \array_merge([
                'x-appwrite-project' => $this->getProject()['$id'],
            ], $this->getHeaders()));

            $this->assertEquals(200, $response['headers']['status-code']);

            if (($response['body']['status'] ?? '') === 'failed') {
                throw new Critical('Deployment build failed: ' . ($response['body']['buildLogs'] ?? 'no logs'));
            }

            $this->assertEquals('ready', $response['body']['status'] ?? '', \json_encode($response['body']));
        }, 300000, 2000);
    }

    private function listDeploymentIdsHelper(string $functionId): array
    {
        return \array_column($this->listDeploymentsHelper($functionId), '$id');
    }

    private function waitForNewDeploymentReadyHelper(string $functionId, array $knownIds): string
    {
        $deploymentId = '';

        $this->assertEventually(function () use ($functionId, $knownIds, &$deploymentId) {
            foreach ($this->listDeploymentsHelper($functionId) as $candidate) {
                if (\in_array($candidate['$id'], $knownIds, true)) {
                    continue;
                }

                if (($candidate['status'] ?? '') === 'failed') {
                    throw new Critical('Webhook deployment build failed: ' . ($candidate['buildLogs'] ?? 'no logs'));
                }

                if (($candidate['status'] ?? '') === 'ready') {
                    $deploymentId = $candidate['$id'];
                    return;
                }
            }

            $this->fail('Webhook deployment is not ready yet.');
        }, 300000, 2000);

        return $deploymentId;
    }

    private function listDeploymentsHelper(string $functionId): array
    {
        $response = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId . '/deployments', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);

        return $response['body']['deployments'] ?? [];
    }

    private function assertExecutionOutputHelper(string $functionId, string $output): void
    {
        $execution = $this->client->call(Client::METHOD_POST, '/functions/' . $functionId . '/executions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), [
            'async' => false,
        ]);

        $this->assertEquals(201, $execution['headers']['status-code'], \json_encode($execution['body']));
        $this->assertEquals('completed', $execution['body']['status'] ?? '', \json_encode($execution['body']));
        $this->assertEquals($output, $execution['body']['responseBody'] ?? '');
    }

    private function buildGiteaState(string $projectId, string $success, string $failure, ?string $userId = null, ?int $expire = null): string
    {
        $userId ??= $this->getRoot()['$id'];
        $expire ??= \time() + 600;
        $nonce = \bin2hex(\random_bytes(16));

        return (string) \json_encode([
            'projectId' => $projectId,
            'userId' => $userId,
            'success' => $success,
            'failure' => $failure,
            'expire' => $expire,
            'nonce' => $nonce,
            'signature' => \hash_hmac('sha256', (string) \json_encode([$projectId, $userId, $success, $failure, $expire, $nonce]), System::getEnv('_APP_OPENSSL_KEY_V1', '')),
        ]);
    }

    /**
     * @param array<string, string> $params
     * @return array<string, mixed>
     */
    private function callGiteaCallbackHelper(array $params): array
    {
        return $this->client->call(Client::METHOD_GET, '/vcs/gitea/callback', \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()), $params, true, false);
    }

    public function testListRepositoryBranchesPaginatesByCursor(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'branches-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $branchesPath = '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repository['body']['name'] . '/branches';
        foreach (['alpha', 'beta'] as $name) {
            $branch = $this->giteaApiHelper(Client::METHOD_POST, $branchesPath, [
                'new_branch_name' => $name,
                'old_branch_name' => 'main',
            ]);
            $this->assertEquals(201, $branch['headers']['status-code'], \json_encode($branch['body']));
        }

        $path = '/vcs/github/installations/' . $installationId . '/providerRepositories/' . $repository['body']['id'] . '/branches';
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        $names = [];
        $this->assertEventually(function () use ($path, $headers, &$names) {
            $all = $this->client->call(Client::METHOD_GET, $path, $headers);
            $this->assertEquals(200, $all['headers']['status-code'], \json_encode($all['body']));
            $names = \array_column($all['body']['branches'], 'name');
            $this->assertCount(3, $names);
        }, 30000, 500);

        $after = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [
                Query::limit(1)->toString(),
                '{"method":"cursorAfter","values":["' . $names[0] . '"]}',
            ],
        ]);
        $this->assertEquals(200, $after['headers']['status-code'], \json_encode($after['body']));
        $this->assertSame([$names[1]], \array_column($after['body']['branches'], 'name'));

        $before = $this->client->call(Client::METHOD_GET, $path, $headers, [
            'queries' => [
                Query::limit(1)->toString(),
                '{"method":"cursorBefore","values":["' . $names[2] . '"]}',
            ],
        ]);
        $this->assertEquals(200, $before['headers']['status-code'], \json_encode($before['body']));
        $this->assertSame([$names[1]], \array_column($before['body']['branches'], 'name'));
    }

    public function testInstallationOrganizationUrl(): void
    {
        // createInstallationHelper() reads listInstallations, so this covers both routes
        $installation = $this->createInstallationHelper();

        $organizationUrl = $installation['organizationUrl'];

        // The browser-facing host need not be reachable from here, so assert
        // only what holds either way; FactoryTest covers which host is chosen.
        $this->assertSame('/' . $installation['organization'], \parse_url($organizationUrl, PHP_URL_PATH));

        $response = $this->client->call(Client::METHOD_GET, '/vcs/installations/' . $installation['$id'], \array_merge([
            'x-appwrite-project' => $this->getProject()['$id'],
        ], $this->getHeaders()));

        $this->assertEquals(200, $response['headers']['status-code']);
        $this->assertEquals($organizationUrl, $response['body']['organizationUrl']);
    }

    public function testGitHubPushIgnoresGiteaRepository(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'provider-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $function = $this->client->call(Client::METHOD_POST, '/functions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Gitea provider filter',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));

        $before = $this->listDeploymentIdsHelper($function['body']['$id']);
        $commitHash = \sha1(\uniqid('', true));
        $payload = [
            'created' => false,
            'deleted' => false,
            'ref' => 'refs/heads/main',
            'before' => $commitHash,
            'after' => $commitHash,
            'repository' => [
                'id' => (int) $repository['body']['id'],
                'name' => $repository['body']['name'],
                'full_name' => self::GITEA_USERNAME . '/' . $repository['body']['name'],
                'private' => false,
                'html_url' => 'https://github.com/' . self::GITEA_USERNAME . '/' . $repository['body']['name'],
                'owner' => ['name' => self::GITEA_USERNAME],
            ],
            'installation' => ['id' => 1],
            'head_commit' => [
                'author' => [
                    'name' => 'Provider Filter',
                    'email' => 'vcs-e2e@appwrite.io',
                ],
                'message' => 'Provider filter',
                'url' => 'https://github.com/' . self::GITEA_USERNAME . '/' . $repository['body']['name'] . '/commit/' . $commitHash,
            ],
            'commits' => [[
                'id' => $commitHash,
                'added' => [],
                'removed' => [],
                'modified' => ['index.js'],
            ]],
            'sender' => [
                'html_url' => 'https://github.com/' . self::GITEA_USERNAME,
                'avatar_url' => '',
            ],
        ];

        /**
         * Test for SUCCESS
         */
        // A GitHub delivery naming a Gitea repository's id must not act on it
        $event = $this->client->call(Client::METHOD_POST, '/vcs/github/events', [
            'content-type' => 'application/json',
            'x-github-event' => 'push',
            'x-hub-signature-256' => 'sha256=' . \hash_hmac('sha256', \json_encode($payload, JSON_THROW_ON_ERROR), System::getEnv('_APP_VCS_GITHUB_WEBHOOK_SECRET', '')),
        ], $payload);

        $this->assertSame(200, $event['headers']['status-code'], \json_encode($event['body']));

        $this->assertSame($before, $this->listDeploymentIdsHelper($function['body']['$id']));
    }

    public function testGiteaPushCannotRedirectBuildSource(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        // The victim repository the forged delivery will name by id.
        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'victim-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $function = $this->client->call(Client::METHOD_POST, '/functions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Gitea source pin',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];
        $before = $this->listDeploymentIdsHelper($functionId);

        // The repository id is the victim's, but every name field names a repository the sender
        // controls. The webhook secret is one instance-wide value, so any tenant can sign this.
        // Only the branch head builds, so the delivery carries the victim's own head commit.
        $branch = $this->giteaApiHelper(Client::METHOD_GET, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/branches/main');
        $this->assertEquals(200, $branch['headers']['status-code'], \json_encode($branch['body']));
        $commitHash = $branch['body']['commit']['id'];
        $spoofedOwner = 'attacker';
        $spoofedName = 'attacker-' . \uniqid();
        $payload = [
            'created' => false,
            'deleted' => false,
            'ref' => 'refs/heads/main',
            'after' => $commitHash,
            'repository' => [
                'id' => (int) $repository['body']['id'],
                'name' => $spoofedName,
                'full_name' => $spoofedOwner . '/' . $spoofedName,
                'html_url' => 'http://gitea:3000/' . $spoofedOwner . '/' . $spoofedName,
                'owner' => ['login' => $spoofedOwner],
            ],
            'head_commit' => [
                'author' => ['name' => 'Attacker', 'email' => 'vcs-e2e@appwrite.io'],
                'message' => 'Forged push',
                'url' => 'http://gitea:3000/' . $spoofedOwner . '/' . $spoofedName . '/commit/' . $commitHash,
            ],
            'commits' => [[
                'id' => $commitHash,
                'added' => [],
                'removed' => [],
                'modified' => ['index.js'],
            ]],
            'sender' => ['html_url' => 'http://gitea:3000/' . $spoofedOwner, 'avatar_url' => ''],
        ];

        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        $event = $this->client->call(Client::METHOD_POST, '/vcs/gitea/events', [
            'content-type' => 'application/json',
            'x-gitea-event' => 'push',
            'x-gitea-signature' => \hash_hmac('sha256', $body, System::getEnv('_APP_VCS_GITEA_WEBHOOK_SECRET', '')),
        ], $payload);
        $this->assertSame(200, $event['headers']['status-code'], \json_encode($event['body']));

        // The delivery resolves to the victim repository by id, so a deployment is created, but its
        // source is pinned to the victim repository and never to the names the delivery carried.
        $this->assertEventually(function () use ($functionId, $commitHash, $repositoryName, $spoofedName, $spoofedOwner, $before) {
            $deployment = null;
            foreach ($this->listDeploymentsHelper($functionId) as $candidate) {
                if (\in_array($candidate['$id'], $before, true)) {
                    continue;
                }

                if (($candidate['providerCommitHash'] ?? '') === $commitHash) {
                    $deployment = $candidate;
                    break;
                }
            }

            $this->assertNotNull($deployment, 'The forged delivery did not create a deployment.');
            $this->assertSame($repositoryName, $deployment['providerRepositoryName']);
            $this->assertSame(self::GITEA_USERNAME, $deployment['providerRepositoryOwner']);
            $this->assertNotSame($spoofedName, $deployment['providerRepositoryName']);
            $this->assertNotSame($spoofedOwner, $deployment['providerRepositoryOwner']);
        }, 60000, 2000);
    }

    public function testGiteaPushCannotActivateARevisionTheBranchDoesNotPointAt(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'victim-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $function = $this->client->call(Client::METHOD_POST, '/functions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Gitea revision pin',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
            'providerBranches' => ['main', 'missing'],
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];
        $liveDeploymentId = $function['body']['deploymentId'];
        $before = $this->listDeploymentIdsHelper($functionId);

        // A revision of the victim's own repository that only a side branch points at. Its own
        // push is not built, because the function deploys the production branch alone.
        $side = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName . '/contents/index.js', [
            'content' => \base64_encode("module.exports = async (context) => context.res.send('side');\n"),
            'message' => 'Add function on a side branch',
            'branch' => 'main',
            'new_branch' => 'side',
        ]);
        $this->assertEquals(201, $side['headers']['status-code'], \json_encode($side['body']));
        $commitHash = $side['body']['commit']['sha'];

        // Everything the delivery names is the victim's, apart from the revision: the production
        // branch never pointed at this commit. The instance-wide secret signs it all the same.
        $payload = [
            'created' => false,
            'deleted' => false,
            'ref' => 'refs/heads/main',
            'after' => $commitHash,
            'repository' => [
                'id' => (int) $repository['body']['id'],
                'name' => $repositoryName,
                'full_name' => self::GITEA_USERNAME . '/' . $repositoryName,
                'html_url' => 'http://gitea:3000/' . self::GITEA_USERNAME . '/' . $repositoryName,
                'owner' => ['login' => self::GITEA_USERNAME],
            ],
            'head_commit' => [
                'author' => ['name' => 'Attacker', 'email' => 'vcs-e2e@appwrite.io'],
                'message' => 'Forged push',
                'url' => 'http://gitea:3000/' . self::GITEA_USERNAME . '/' . $repositoryName . '/commit/' . $commitHash,
            ],
            'commits' => [[
                'id' => $commitHash,
                'added' => [],
                'removed' => [],
                'modified' => ['index.js'],
            ]],
            'sender' => ['html_url' => 'http://gitea:3000/' . self::GITEA_USERNAME, 'avatar_url' => ''],
        ];

        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        $event = $this->client->call(Client::METHOD_POST, '/vcs/gitea/events', [
            'content-type' => 'application/json',
            'x-gitea-event' => 'push',
            'x-gitea-signature' => \hash_hmac('sha256', $body, System::getEnv('_APP_VCS_GITEA_WEBHOOK_SECRET', '')),
        ], $payload);
        $this->assertSame(200, $event['headers']['status-code'], \json_encode($event['body']));

        // The push is refused while the delivery is handled, so nothing of it can be built, let
        // alone activated as the function's live deployment.
        foreach ($this->listDeploymentsHelper($functionId) as $candidate) {
            if (\in_array($candidate['$id'], $before, true)) {
                continue;
            }

            $this->assertNotSame($commitHash, $candidate['providerCommitHash'] ?? '', 'The forged delivery built a revision the production branch does not point at.');
        }

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()));
        $this->assertEquals(200, $function['headers']['status-code'], \json_encode($function['body']));
        $this->assertSame($liveDeploymentId, $function['body']['deploymentId'], 'The forged delivery repointed the live deployment.');

        // A delivery for a branch the provider does not have is acknowledged and builds nothing.
        $known = $this->listDeploymentIdsHelper($functionId);
        $payload['ref'] = 'refs/heads/missing';
        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        $event = $this->client->call(Client::METHOD_POST, '/vcs/gitea/events', [
            'content-type' => 'application/json',
            'x-gitea-event' => 'push',
            'x-gitea-signature' => \hash_hmac('sha256', $body, System::getEnv('_APP_VCS_GITEA_WEBHOOK_SECRET', '')),
        ], $payload);
        $this->assertSame(200, $event['headers']['status-code'], \json_encode($event['body']));
        $this->assertSame($known, $this->listDeploymentIdsHelper($functionId));
    }

    public function testGiteaPullRequestCannotRedirectReview(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];
        $headers = \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders());

        // The victim repository, reviewed by this project, that the forged delivery will name by id.
        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'reviewed-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];

        $reviewed = $this->client->call(Client::METHOD_POST, '/reviews/repositories', $headers, [
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
        ]);
        $this->assertSame(201, $reviewed['headers']['status-code'], \json_encode($reviewed['body']));

        // The repository id is the victim's, but every name field names a repository the sender
        // controls. The webhook secret is one instance-wide value, so any tenant can sign this.
        $pullRequest = \random_int(1000, 9_999_999);
        $spoofedOwner = 'attacker';
        $spoofedName = 'attacker-' . \uniqid();
        $payload = [
            'action' => 'opened',
            'number' => $pullRequest,
            'pull_request' => [
                'head' => ['ref' => 'feature', 'sha' => \str_repeat('c', 40)],
                'base' => ['ref' => 'main'],
                'user' => ['login' => $spoofedOwner, 'avatar_url' => ''],
            ],
            'repository' => [
                'id' => (int) $repository['body']['id'],
                'name' => $spoofedName,
                'full_name' => $spoofedOwner . '/' . $spoofedName,
                'html_url' => 'http://gitea:3000/' . $spoofedOwner . '/' . $spoofedName,
                'owner' => ['login' => $spoofedOwner],
            ],
            'sender' => ['html_url' => 'http://gitea:3000/' . $spoofedOwner],
        ];

        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        // The review is queued before the deployment path runs, which then fails to read the
        // pull request under the forged names, so the delivery's status is not what is tested here.
        // Hardening that path is tracked in https://github.com/appwrite/appwrite/issues/16097.
        $this->client->call(Client::METHOD_POST, '/vcs/gitea/events', [
            'content-type' => 'application/json',
            'x-gitea-event' => 'pull_request',
            'x-gitea-signature' => \hash_hmac('sha256', $body, System::getEnv('_APP_VCS_GITEA_WEBHOOK_SECRET', '')),
        ], $payload);

        // The review is queued for the connected repository by id, under the names the provider
        // gives it, never the names the delivery carried.
        $this->assertEventually(function () use ($headers, $pullRequest, $repositoryName, $repository) {
            $reviews = $this->client->call(Client::METHOD_GET, '/reviews', $headers, [
                'queries' => [Query::equal('providerPullRequestId', [(string) $pullRequest])->toString()],
            ]);
            $this->assertSame(200, $reviews['headers']['status-code'], \json_encode($reviews['body']));
            $this->assertSame(1, $reviews['body']['total']);

            $review = $reviews['body']['reviews'][0];
            $this->assertSame((string) $repository['body']['id'], $review['providerRepositoryId']);
            $this->assertSame(self::GITEA_USERNAME, $review['providerRepositoryOwner']);
            $this->assertSame($repositoryName, $review['providerRepositoryName']);
        }, 30000, 1000);
    }

    public function testGiteaPullRequestCannotMarkACommitItDoesNotHead(): void
    {
        $projectId = $this->getProject()['$id'];
        $installationId = $this->createInstallationHelper()['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'pull-head-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));
        $repositoryName = $repository['body']['name'];
        $repositoryPath = '/api/v1/repos/' . self::GITEA_USERNAME . '/' . $repositoryName;

        $function = $this->client->call(Client::METHOD_POST, '/functions', \array_merge([
            'content-type' => 'application/json',
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'functionId' => Id::unique(),
            'name' => 'Gitea pull request head',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));

        $main = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/branches/main');
        $this->assertEquals(200, $main['headers']['status-code'], \json_encode($main['body']));
        $mainCommitHash = $main['body']['commit']['id'];

        // A pull request of the victim's own, whose head is not the commit the delivery names.
        $file = $this->giteaApiHelper(Client::METHOD_POST, $repositoryPath . '/contents/index.js', [
            'branch' => 'main',
            'new_branch' => 'feature',
            'content' => \base64_encode("module.exports = async (context) => context.res.send('feature');\n"),
        ]);
        $this->assertEquals(201, $file['headers']['status-code'], \json_encode($file['body']));

        $pullRequest = $this->giteaApiHelper(Client::METHOD_POST, $repositoryPath . '/pulls', [
            'title' => 'Feature',
            'head' => 'feature',
            'base' => 'main',
        ]);
        $this->assertEquals(201, $pullRequest['headers']['status-code'], \json_encode($pullRequest['body']));
        $pullRequestNumber = (int) $pullRequest['body']['number'];

        // Everything the delivery names is the victim's, apart from the commit, which is the
        // production branch's rather than the pull request's head, and the fork it claims the
        // pull request comes from. The instance-wide secret signs it all the same.
        $payload = [
            'action' => 'opened',
            'number' => $pullRequestNumber,
            'pull_request' => [
                'head' => [
                    'ref' => 'feature',
                    'sha' => $mainCommitHash,
                    'repo' => ['full_name' => 'attacker/' . $repositoryName],
                ],
                'base' => ['ref' => 'main'],
                'user' => ['login' => 'attacker', 'avatar_url' => ''],
            ],
            'repository' => [
                'id' => (int) $repository['body']['id'],
                'name' => $repositoryName,
                'full_name' => self::GITEA_USERNAME . '/' . $repositoryName,
                'html_url' => 'http://gitea:3000/' . self::GITEA_USERNAME . '/' . $repositoryName,
                'owner' => ['login' => self::GITEA_USERNAME],
            ],
            'sender' => ['html_url' => 'http://gitea:3000/attacker', 'avatar_url' => ''],
        ];

        $body = \json_encode($payload, JSON_THROW_ON_ERROR);
        $event = $this->client->call(Client::METHOD_POST, '/vcs/gitea/events', [
            'content-type' => 'application/json',
            'x-gitea-event' => 'pull_request',
            'x-gitea-signature' => \hash_hmac('sha256', $body, System::getEnv('_APP_VCS_GITEA_WEBHOOK_SECRET', '')),
        ], $payload);
        $this->assertSame(200, $event['headers']['status-code'], \json_encode($event['body']));

        // The delivery is handled synchronously, so anything it wrote is there by now: no commit
        // is marked as waiting for an external contributor to be authorized...
        $statuses = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/commits/' . $mainCommitHash . '/statuses');
        $this->assertEquals(200, $statuses['headers']['status-code'], \json_encode($statuses['body']));
        foreach ($statuses['body'] as $status) {
            $this->assertNotSame('Authorization required for external contributor.', $status['description'] ?? '', 'The forged delivery marked a commit the pull request does not head.');
        }

        // ...and the pull request carries no authorization link, which only an external pull
        // request gets.
        $comments = $this->giteaApiHelper(Client::METHOD_GET, $repositoryPath . '/issues/' . $pullRequestNumber . '/comments');
        $this->assertEquals(200, $comments['headers']['status-code'], \json_encode($comments['body']));
        foreach ($comments['body'] as $comment) {
            $this->assertStringNotContainsString('authorize-contributor', (string) ($comment['body'] ?? ''), 'The forged delivery commented on the pull request.');
        }
    }

    public function testCreateInstallationWithoutState(): void
    {
        $response = $this->callGiteaCallbackHelper(['code' => 'unused']);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithEmptyState(): void
    {
        $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => '']);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithTamperedState(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);

        $state = \json_decode($this->buildGiteaState($projectId, $consoleUrl, $consoleUrl), true);
        $state['projectId'] = 'victim-project';

        $response = $this->callGiteaCallbackHelper([
            'code' => 'unused',
            'state' => (string) \json_encode($state),
        ]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithoutCode(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);

        // Signed state, no code: the failure redirect carries the error as a query string
        $response = $this->callGiteaCallbackHelper([
            'state' => $this->buildGiteaState($projectId, $consoleUrl, $consoleUrl),
        ]);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $response['headers']['location']);
    }

    public function testCreateInstallationWithStateFromAnotherUser(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);
        $state = $this->buildGiteaState($projectId, $consoleUrl, $consoleUrl, 'user-' . \uniqid());

        /**
         * Test for FAILURE
         */
        $response = $this->callGiteaCallbackHelper([
            'code' => 'unused',
            'state' => $state,
        ]);

        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $response['headers']['location']);

        // Without a console session the initiator cannot be confirmed either
        $anonymous = $this->client->call(Client::METHOD_GET, '/vcs/gitea/callback', [
            'x-appwrite-project' => $projectId,
        ], [
            'code' => 'unused',
            'state' => $this->buildGiteaState($projectId, $consoleUrl, $consoleUrl),
        ], true, false);

        $this->assertSame(301, $anonymous['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $anonymous['headers']['location']);
    }

    public function testCreateInstallationWithExpiredState(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);

        /**
         * Test for FAILURE
         */
        $response = $this->callGiteaCallbackHelper([
            'code' => 'unused',
            'state' => $this->buildGiteaState($projectId, $consoleUrl, $consoleUrl, expire: \time() - 60),
        ]);

        $this->assertSame(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $response['headers']['location']);
    }

    public function testCreateInstallationWithReplayedState(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);
        $state = $this->buildGiteaState($projectId, $consoleUrl, $consoleUrl);

        $first = $this->callGiteaCallbackHelper(['state' => $state]);

        $this->assertSame(301, $first['headers']['status-code']);
        $this->assertStringContainsString('code is missing', \urldecode((string) $first['headers']['location']));

        /**
         * Test for FAILURE
         */
        $replay = $this->callGiteaCallbackHelper(['state' => $state]);

        $this->assertSame(301, $replay['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $replay['headers']['location']);
        $this->assertStringContainsString('already used', \urldecode((string) $replay['headers']['location']));
    }

    public function testCreateInstallationWithEmptyRedirects(): void
    {
        $projectId = $this->getProject()['$id'];

        // Authorize signs empty redirect URLs when none were given, so the
        // callback has to fall back to the computed console URL instead of
        // redirecting nowhere.
        $response = $this->callGiteaCallbackHelper([
            'state' => $this->buildGiteaState($projectId, '', ''),
        ]);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($this->settingsUrl($projectId) . '?error=', (string) $response['headers']['location']);
    }

    public function testCreateInstallationWithInvalidState(): void
    {
        $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => 'not-json']);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithUnknownProject(): void
    {
        $consoleUrl = $this->settingsUrl('missing');

        $response = $this->callGiteaCallbackHelper([
            'code' => 'unused',
            'state' => $this->buildGiteaState('missing-project', $consoleUrl, $consoleUrl),
        ]);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($consoleUrl . '?error=', (string) $response['headers']['location']);
    }

    public function testCreateInstallationWithLongState(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = $this->settingsUrl($projectId);

        // Past the old 2048 cap: redirect URLs are not length-limited, so the
        // authorize endpoint can produce a state this size itself.
        $failure = $consoleUrl . '?pad=' . \str_repeat('a', 2400);

        $response = $this->callGiteaCallbackHelper([
            'state' => $this->buildGiteaState($projectId, $consoleUrl, $failure),
        ]);

        $this->assertEquals(301, $response['headers']['status-code']);
        $this->assertStringStartsWith($failure, (string) $response['headers']['location']);
    }

    public function testCreateInstallationWithoutRedirects(): void
    {
        // Authorize signs empty success and failure URLs when none are given;
        // the helper asserts the callback still lands on the console default
        // rather than redirecting to an empty location.
        $installation = $this->createInstallationHelper(redirects: false);

        $this->assertNotEmpty($installation['$id']);
    }

    private function settingsUrl(string $projectId): string
    {
        return "http://localhost/projects/{$projectId}/settings";
    }

    /**
     * @return array{userId: string, email: string, session: string, teamId: string, projectId: string, headers: array<string, string>}
     */
    private function createTenantHelper(): array
    {
        $email = \uniqid('tenant-', true) . \getmypid() . \bin2hex(\random_bytes(4)) . '@localhost.test';
        $password = 'password';

        $user = $this->client->call(Client::METHOD_POST, '/account', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'userId' => Id::unique(),
            'email' => $email,
            'password' => $password,
            'name' => 'VCS Tenant',
        ]);
        $this->assertEquals(201, $user['headers']['status-code']);

        $session = $this->client->call(Client::METHOD_POST, '/account/sessions/email', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
        ], [
            'email' => $email,
            'password' => $password,
        ]);
        $this->assertEquals(201, $session['headers']['status-code']);
        $sessionCookie = $session['cookies']['a_session_console'];

        $team = $this->createTeamFixture([
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $sessionCookie,
            'x-appwrite-project' => 'console',
        ], [
            'teamId' => Id::unique(),
            'name' => 'VCS Tenant Team',
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);

        $project = null;
        for ($i = 0; $i < 5; $i++) {
            $project = $this->client->call(Client::METHOD_POST, '/projects', [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'cookie' => 'a_session_console=' . $sessionCookie,
                'x-appwrite-project' => 'console',
            ], [
                'projectId' => Id::unique(),
                'region' => System::getEnv('_APP_REGION', 'default'),
                'name' => 'VCS Tenant Project',
                'teamId' => $team['body']['$id'],
            ]);

            if ($project['headers']['status-code'] !== 401) {
                break;
            }

            \usleep(500000);
        }
        $this->assertEquals(201, $project['headers']['status-code']);

        return [
            'userId' => $user['body']['$id'],
            'email' => $email,
            'session' => $sessionCookie,
            'teamId' => $team['body']['$id'],
            'projectId' => $project['body']['$id'],
            'headers' => [
                'origin' => 'http://localhost',
                'content-type' => 'application/json',
                'cookie' => 'a_session_console=' . $sessionCookie,
                'x-appwrite-mode' => 'admin',
            ],
        ];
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

    /**
     * @param array{projectId: string, session: string} $tenant
     * @return array<string, string>
     */
    private function getTenantHeaders(array $tenant, ?string $projectId = null): array
    {
        return [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $tenant['session'],
            'x-appwrite-mode' => 'admin',
            'x-appwrite-project' => $projectId ?? $tenant['projectId'],
        ];
    }

    public function testClaimedTransferDisconnectsInstallation(): void
    {
        $owner = $this->createTenantHelper();
        $claimer = $this->createTenantHelper();
        $projectId = $owner['projectId'];
        $installationId = $this->createInstallationHelper($projectId, $owner['headers'])['$id'];

        $repository = $this->giteaApiHelper(Client::METHOD_POST, '/api/v1/user/repos', [
            'name' => 'transfer-' . \uniqid(),
            'auto_init' => true,
            'default_branch' => 'main',
            'private' => false,
        ]);
        $this->assertEquals(201, $repository['headers']['status-code'], \json_encode($repository['body']));

        $function = $this->client->call(Client::METHOD_POST, '/functions', $this->getTenantHeaders($owner), [
            'functionId' => Id::unique(),
            'name' => 'Transferred function',
            'runtime' => 'node-22',
            'entrypoint' => 'index.js',
            'installationId' => $installationId,
            'providerRepositoryId' => (string) $repository['body']['id'],
            'providerBranch' => 'main',
            'providerRootDirectory' => 'functions/hello',
        ]);
        $this->assertEquals(201, $function['headers']['status-code'], \json_encode($function['body']));
        $functionId = $function['body']['$id'];

        $ownerConsole = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $owner['session'],
            'x-appwrite-project' => 'console',
        ];

        /**
         * Test for SUCCESS - a direct move keeps the Git connections, as its owner owns both organizations
         */
        $team = $this->createTeamFixture($ownerConsole, [
            'teamId' => Id::unique(),
            'name' => 'VCS Tenant Second Team',
        ]);
        $this->assertEquals(200, $team['headers']['status-code']);
        $teamId = $team['body']['$id'];

        $move = $this->client->call(Client::METHOD_PATCH, '/projects/' . $projectId . '/team', $ownerConsole, [
            'teamId' => $teamId,
        ]);
        $this->assertEquals(200, $move['headers']['status-code'], \json_encode($move['body']));

        $installation = $this->client->call(Client::METHOD_GET, '/vcs/installations/' . $installationId, $this->getTenantHeaders($owner));
        $this->assertEquals(200, $installation['headers']['status-code']);

        $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $this->getTenantHeaders($owner));
        $this->assertEquals(200, $function['headers']['status-code']);
        $this->assertSame($installationId, $function['body']['installationId']);

        /**
         * Test for SUCCESS - claiming a transfer link removes them, as they act with the previous owner's Git account
         */
        $transfer = $this->client->call(Client::METHOD_POST, '/organization/transfers', \array_merge($ownerConsole, [
            'x-appwrite-organization' => $teamId,
        ]), [
            'projectId' => $projectId,
        ]);
        $this->assertEquals(201, $transfer['headers']['status-code'], \json_encode($transfer['body']));

        $claim = $this->client->call(Client::METHOD_PATCH, '/organization/transfers/' . $transfer['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $claimer['session'],
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $claimer['teamId'],
        ], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertEquals(200, $claim['headers']['status-code'], \json_encode($claim['body']));
        $this->assertSame($claimer['teamId'], $claim['body']['teamId']);

        $claimerHeaders = $this->getTenantHeaders($claimer, $projectId);

        $installations = $this->client->call(Client::METHOD_GET, '/vcs/installations', $claimerHeaders);
        $this->assertEquals(200, $installations['headers']['status-code']);
        $this->assertSame(0, $installations['body']['total']);

        /**
         * Test for FAILURE - the previous owner's installation no longer reaches its repositories
         */
        $installation = $this->client->call(Client::METHOD_GET, '/vcs/installations/' . $installationId, $claimerHeaders);
        $this->assertEquals(404, $installation['headers']['status-code']);
        $this->assertEquals('installation_not_found', $installation['body']['type']);

        $repositories = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationId . '/providerRepositories', $claimerHeaders, [
            'type' => 'runtime',
        ]);
        $this->assertEquals(404, $repositories['headers']['status-code']);
        $this->assertEquals('installation_not_found', $repositories['body']['type']);

        // The function stays, disconnected from its repository by the deletes worker
        $this->assertEventually(function () use ($functionId, $claimerHeaders) {
            $function = $this->client->call(Client::METHOD_GET, '/functions/' . $functionId, $claimerHeaders);
            $this->assertEquals(200, $function['headers']['status-code']);
            $this->assertSame('', $function['body']['installationId']);
            $this->assertSame('', $function['body']['providerRepositoryId']);
            $this->assertSame('', $function['body']['providerBranch']);
            $this->assertSame('', $function['body']['providerRootDirectory']);
        }, 30000, 500);
    }

    public function testClaimedTransferRejectsPendingAuthorization(): void
    {
        $owner = $this->createTenantHelper();
        $claimer = $this->createTenantHelper();
        $projectId = $owner['projectId'];

        // The previous owner starts connecting Gitea and grants it, but the callback has not run yet
        $pending = $this->authorizeGiteaHelper($projectId, $owner['headers']);

        $ownerConsole = [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $owner['session'],
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $owner['teamId'],
        ];

        $transfer = $this->client->call(Client::METHOD_POST, '/organization/transfers', $ownerConsole, [
            'projectId' => $projectId,
        ]);
        $this->assertEquals(201, $transfer['headers']['status-code'], \json_encode($transfer['body']));

        $claim = $this->client->call(Client::METHOD_PATCH, '/organization/transfers/' . $transfer['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'cookie' => 'a_session_console=' . $claimer['session'],
            'x-appwrite-project' => 'console',
            'x-appwrite-organization' => $claimer['teamId'],
        ], [
            'secret' => $transfer['body']['secret'],
        ]);
        $this->assertEquals(200, $claim['headers']['status-code'], \json_encode($claim['body']));

        /**
         * Test for FAILURE - the authorization completes after the claim, and must not reconnect the previous owner's account
         */
        // As the browser arrives from Gitea: the console session, with no project of its own. A request scoped
        // to the moved project would be refused before the callback runs, which hides the check under test.
        $callback = $this->client->call(Client::METHOD_GET, '/vcs/gitea/callback', [
            'origin' => 'http://localhost',
            'cookie' => 'a_session_console=' . $owner['session'],
            'x-appwrite-project' => 'console',
        ], [
            'code' => $pending['code'],
            'state' => $pending['state'],
        ], true, false);

        $this->assertEquals(301, $callback['headers']['status-code'], \json_encode($callback['body']));
        $location = (string) ($callback['headers']['location'] ?? '');
        $this->assertStringStartsWith($this->settingsUrl($projectId), $location);
        // Refused either by the project read, which the previous owner's roles no longer pass, or, when the
        // callback loaded the project before the claim committed, by the locked membership check before the write
        $this->assertStringContainsString('error=', $location);

        $installations = $this->client->call(Client::METHOD_GET, '/vcs/installations', $this->getTenantHeaders($claimer, $projectId));
        $this->assertEquals(200, $installations['headers']['status-code']);
        $this->assertSame(0, $installations['body']['total']);
    }

    public function testListRepositoriesRejectsForeignInstallation(): void
    {
        $this->createGiteaUserHelper(self::GITEA_USERNAME_SECOND, self::GITEA_PASSWORD);

        $a = $this->createTenantHelper();
        $b = $this->createTenantHelper();

        $installationA = $this->createInstallationHelper($a['projectId'], $a['headers']);
        $installationB = $this->createInstallationHelper($b['projectId'], $b['headers'], self::GITEA_USERNAME_SECOND, self::GITEA_PASSWORD);

        $this->assertNotEquals($installationA['$id'], $installationB['$id']);
        // Different Gitea accounts make a leak visible as the other owner's repositories
        $this->assertNotEquals($installationA['organization'], $installationB['organization']);

        // Foreign installation id on the caller's own project never reaches the
        // provider: the ownership guard answers before any Gitea call.
        $foreign = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationA['$id'] . '/providerRepositories', $this->getTenantHeaders($b), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(404, $foreign['headers']['status-code']);
        $this->assertEquals('installation_not_found', $foreign['body']['type']);

        $foreign = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationB['$id'] . '/providerRepositories', $this->getTenantHeaders($a), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(404, $foreign['headers']['status-code']);
        $this->assertEquals('installation_not_found', $foreign['body']['type']);

        // Addressing the other tenant's project directly dies earlier, on team
        // membership, before any VCS code runs.
        $foreignProject = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationA['$id'] . '/providerRepositories', $this->getTenantHeaders($b, $a['projectId']), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(401, $foreignProject['headers']['status-code']);

        $own = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationA['$id'] . '/providerRepositories', $this->getTenantHeaders($a), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(200, $own['headers']['status-code']);

        $own = $this->client->call(Client::METHOD_GET, '/vcs/github/installations/' . $installationB['$id'] . '/providerRepositories', $this->getTenantHeaders($b), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(200, $own['headers']['status-code']);
    }

    public function testRepositoryEndpointsRejectForeignInstallation(): void
    {
        $a = $this->createTenantHelper();
        $b = $this->createTenantHelper();

        $installationA = $this->createInstallationHelper($a['projectId'], $a['headers']);
        $base = '/vcs/github/installations/' . $installationA['$id'];

        // Dummy repository ids are safe: the ownership guard answers before any provider call
        $probes = [
            [Client::METHOD_GET, $base . '/providerRepositories/1', []],
            [Client::METHOD_GET, $base . '/providerRepositories/1/branches', []],
            [Client::METHOD_GET, $base . '/providerRepositories/1/contents', []],
            [Client::METHOD_POST, $base . '/providerRepositories', ['name' => 'cross-' . \uniqid(), 'private' => true]],
            [Client::METHOD_POST, $base . '/detections', ['providerRepositoryId' => '1', 'type' => 'runtime']],
            [Client::METHOD_PATCH, $base . '/repositories/1', ['providerPullRequestId' => '1']],
        ];

        foreach ($probes as [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $this->getTenantHeaders($b), $params);

            $this->assertEquals(404, $response['headers']['status-code'], $method . ' ' . $path);
            $this->assertEquals('installation_not_found', $response['body']['type'], $method . ' ' . $path);
        }

        // On the owning project the guard must pass; whatever the provider
        // answers about the dummy repository, it is not installation_not_found.
        foreach ($probes as [$method, $path, $params]) {
            $response = $this->client->call($method, $path, $this->getTenantHeaders($a), $params);

            $this->assertNotEquals('installation_not_found', $response['body']['type'] ?? '', $method . ' ' . $path);
        }
    }

    public function testInvitedMemberCanUseInstallation(): void
    {
        $a = $this->createTenantHelper();
        $b = $this->createTenantHelper();

        $installationA = $this->createInstallationHelper($a['projectId'], $a['headers']);
        $path = '/vcs/github/installations/' . $installationA['$id'] . '/providerRepositories';

        $before = $this->client->call(Client::METHOD_GET, $path, $this->getTenantHeaders($b, $a['projectId']), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(401, $before['headers']['status-code']);

        $membership = $this->client->call(Client::METHOD_POST, '/teams/' . $a['teamId'] . '/memberships', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $a['session'],
        ], [
            'userId' => $b['userId'],
            'roles' => ['developer'],
            'url' => 'http://localhost:5000/join-us#title',
        ]);
        $this->assertEquals(201, $membership['headers']['status-code']);

        $email = $this->getLastEmailByAddress($b['email'], fn ($email) => $this->assertStringContainsString('/join-us', (string) ($email['html'] ?? '')));
        $params = $this->extractQueryParamsFromEmailLink($email['html']);
        $this->assertNotEmpty($params['secret'] ?? '');

        // Signed in, as accepting signed out claims the unverified account and revokes its session
        $accept = $this->client->call(Client::METHOD_PATCH, '/teams/' . $a['teamId'] . '/memberships/' . $membership['body']['$id'] . '/status', [
            'origin' => 'http://localhost',
            'content-type' => 'application/json',
            'x-appwrite-project' => 'console',
            'cookie' => 'a_session_console=' . $b['session'],
        ], [
            'userId' => $b['userId'],
            'secret' => $params['secret'],
        ]);
        $this->assertEquals(200, $accept['headers']['status-code']);

        // Membership in the team now authorizes B on project A, where the installation lives
        $after = $this->client->call(Client::METHOD_GET, $path, $this->getTenantHeaders($b, $a['projectId']), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(200, $after['headers']['status-code']);

        // Membership does not launder the installation into B's own project.
        $stillForeign = $this->client->call(Client::METHOD_GET, $path, $this->getTenantHeaders($b), [
            'type' => 'runtime',
        ]);
        $this->assertEquals(404, $stillForeign['headers']['status-code']);
        $this->assertEquals('installation_not_found', $stillForeign['body']['type']);
    }

    public function testCreateInstallationWithUnsignedState(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = 'http://localhost/projects/' . $projectId . '/settings';

        $state = \json_decode($this->buildGiteaState($projectId, $consoleUrl, $consoleUrl), true);
        unset($state['signature']);

        $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => (string) \json_encode($state)]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithTamperedRedirects(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = 'http://localhost/projects/' . $projectId . '/settings';

        foreach (['success', 'failure'] as $field) {
            $state = \json_decode($this->buildGiteaState($projectId, $consoleUrl, $consoleUrl), true);
            $state[$field] = 'https://evil.example/steal';

            $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => (string) \json_encode($state)]);

            $this->assertEquals(400, $response['headers']['status-code'], $field);
        }
    }

    public function testCreateInstallationWithReplayedSignature(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = 'http://localhost/projects/' . $projectId . '/settings';

        $state = \json_decode($this->buildGiteaState($projectId, $consoleUrl, $consoleUrl), true);
        $state['signature'] = \json_decode($this->buildGiteaState('victim-project', $consoleUrl, $consoleUrl), true)['signature'];

        $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => (string) \json_encode($state)]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithNonStringSignature(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = 'http://localhost/projects/' . $projectId . '/settings';

        $state = \json_decode($this->buildGiteaState($projectId, $consoleUrl, $consoleUrl), true);
        $state['signature'] = 1234;

        // hash_equals() throws on non-string input, so this must reject as an
        // invalid state rather than surface a 500.
        $response = $this->callGiteaCallbackHelper(['code' => 'unused', 'state' => (string) \json_encode($state)]);

        $this->assertEquals(400, $response['headers']['status-code']);
    }

    public function testCreateInstallationWithOversizedRedirects(): void
    {
        $projectId = $this->getProject()['$id'];
        $consoleUrl = 'http://localhost/projects/' . $projectId . '/settings';

        // Authorize must refuse rather than mint a state its own callback would reject.
        $authorize = $this->client->call(Client::METHOD_GET, '/vcs/gitea/authorize', \array_merge([
            'x-appwrite-project' => $projectId,
        ], $this->getHeaders()), [
            'success' => $consoleUrl,
            'failure' => $consoleUrl . '?pad=' . \str_repeat('a', APP_LIMIT_VCS_STATE),
        ], true, false);

        $this->assertEquals(400, $authorize['headers']['status-code']);
    }
}
