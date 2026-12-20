<?php

declare(strict_types=1);

namespace Tests\E2E\Specs;

use Appwrite\GraphQL\RustRoutes;
use Appwrite\Platform\Modules\Advisor\Services\Http as AdvisorService;
use Appwrite\Platform\Modules\Alerts\Services\Http as AlertsService;
use Appwrite\Platform\Modules\Avatars\Services\Http as AvatarsService;
use Appwrite\Platform\Modules\Databases\Services\Http as DatabasesService;
use Appwrite\Platform\Modules\Functions\Services\Http as FunctionsService;
use Appwrite\Platform\Modules\GraphQL\Services\Http as GraphQLService;
use Appwrite\Platform\Modules\Messaging\Services\Http as MessagingService;
use Appwrite\Platform\Modules\Migrations\Services\Http as MigrationsService;
use Appwrite\Platform\Modules\Organization\Services\Http as OrganizationService;
use Appwrite\Platform\Modules\Presences\Services\Http as PresencesService;
use Appwrite\Platform\Modules\Project\Services\Http as ProjectService;
use Appwrite\Platform\Modules\Projects\Services\Http as ProjectsService;
use Appwrite\Platform\Modules\Reviews\Services\Http as ReviewsService;
use Appwrite\Platform\Modules\Sites\Services\Http as SitesService;
use Appwrite\Platform\Modules\Storage\Services\Http as StorageService;
use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\Platform\Modules\VCS\Services\Http as VCSService;
use Appwrite\Platform\Modules\Videos\Services\Http as VideosService;
use Appwrite\Platform\Modules\Webhooks\Services\Http as WebhooksService;
use Appwrite\SDK\Declaration;
use Appwrite\SDK\Method;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Tests\Unit\SDK\ParametersTest;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\PermissionType;
use Utopia\Database\Validator\Permissions;
use Utopia\Platform\Service;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\WhiteList;

final class SpecParityTest extends TestCase
{
    public static function modes(): \Generator
    {
        yield 'normal' => ['normal', 'disabled'];
        yield 'preview' => ['normal', 'enabled'];
        yield 'mocks' => ['mocks', 'disabled'];
    }

    #[DataProvider('modes')]
    #[RunInSeparateProcess]
    public function testSpecBytes(string $mode, string $preview): void
    {
        $root = \dirname(__DIR__, 3);
        $directory = $root . '/app/config/specs';
        $this->assertSame([], $this->outputs($directory), 'Requires a disposable container with an empty specs directory');
        $version = $preview === 'enabled' ? 'preview' : 'latest';
        \putenv("_APP_SDK_PREVIEW=$preview");
        $variant = $mode === 'mocks' ? 'mocks' : $version;
        $renderMode = $preview === 'enabled' ? 'preview' : $mode;
        $reference = [];
        foreach (['', '-client', '-server', '-console'] as $suffix) {
            $render = (new Command('/usr/local/bin/appwrite-rust'))->argument('specs')->argument("--mode=$renderMode");
            if ($suffix !== '') {
                $render->argument('--platform=' . \substr($suffix, 1));
            }
            $stdout = '';
            $stderr = '';
            $this->assertSame(0, Console::execute($render, '', $stdout, $stderr), 'Direct Rust rendering failed');
            $this->assertTrue(\json_validate($stdout));
            $reference["open-api3-$variant$suffix.json"] = \hash('sha256', $stdout);
        }
        \ksort($reference);

        // Exercise the shipped CE entry point without PHP HTTP registration.
        $command = (new Command(PHP_BINARY))
            ->argument($root . '/app/cli.php')
            ->argument('specs')
            ->argument("--version=$version")
            ->argument("--mode=$mode")
            ->argument('--git=no');
        $stdout = '';
        $stderr = '';
        $this->assertSame(0, Console::execute($command, '', $stdout, $stderr), 'Specs CLI failed');
        $this->assertSame($reference, $this->collect($directory, 'rust'));

        if ($mode === 'normal') {
            $spec = \json_decode(\file_get_contents("$directory/rust/open-api3-$version.json"), true, flags: JSON_THROW_ON_ERROR);
            $this->assertSame('pingGet', $spec['paths']['/ping']['get']['operationId']);
            $this->assertNullableParameterSchemas($spec['paths']);
            $this->assertStorageContracts($spec);
        }
    }

    /** @param array<string, mixed> $spec */
    private function assertStorageContracts(array $spec): void
    {
        $paths = $spec['paths'];
        $files = '/storage/buckets/{bucketId}/files';
        $upload = $paths[$files]['post']['requestBody']['content']['multipart/form-data']['schema'];
        $this->assertSame('binary', $upload['properties']['file']['format']);
        $this->assertSame('string', $spec['components']['schemas']['file']['properties']['$permissions']['items']['type']);
        $this->assertArrayNotHasKey('content', $paths[$files . '/{fileId}']['delete']['responses'][204]);
        foreach (['preview' => 'image/*', 'view' => '*/*', 'download' => '*/*'] as $action => $media) {
            $operation = $paths[$files . '/{fileId}/' . $action]['get'];
            $this->assertSame('binary', $operation['responses'][200]['content'][$media]['schema']['format']);
            $this->assertArrayHasKey('Environment', $operation['security'][1]);
            $this->assertArrayHasKey('ImpersonateUserId', $operation['security'][1]);
        }
    }

    /** @param array<string, mixed> $paths */
    private function assertNullableParameterSchemas(array $paths): void
    {
        // Nullable inputs must retain their underlying formats and examples.
        foreach ([
            ['/account/sessions/email', 'duration', 'integer', 'int32', 60],
            ['/users', 'email', 'string', 'email', 'email@example.com'],
            ['/users', 'phone', 'string', 'phone', '+12065550100'],
            ['/users', 'password', 'string', 'password', 'password'],
        ] as [$path, $name, $type, $format, $example]) {
            $param = $paths[$path]['post']['requestBody']['content']['application/json']['schema']['properties'][$name];
            $this->assertTrue($param['nullable'], "$path $name");
            $this->assertSame($type, $param['type'], "$path $name");
            $this->assertSame($format, $param['format'], "$path $name");
            $this->assertSame($example, $param['example'], "$path $name");
        }
    }

    public static function completeServices(): \Generator
    {
        yield 'Functions' => ['Functions', FunctionsService::class];
        yield 'Sites' => ['Sites', SitesService::class];
        yield 'Databases' => ['Databases', DatabasesService::class];
        yield 'Storage' => ['Storage', StorageService::class];
        yield 'Teams' => ['Teams', TeamsService::class];
        yield 'VCS' => ['VCS', VCSService::class];
        yield 'Videos' => ['Videos', VideosService::class];
        yield 'Webhooks' => ['Webhooks', WebhooksService::class];
        yield 'Migrations' => ['Migrations', MigrationsService::class];
        yield 'Organization' => ['Organization', OrganizationService::class];
        yield 'Advisor' => ['Advisor', AdvisorService::class];
        yield 'Alerts' => ['Alerts', AlertsService::class];
        yield 'Avatars' => ['Avatars', AvatarsService::class];
        yield 'Presences' => ['Presences', PresencesService::class];
        yield 'Project' => ['Project', ProjectService::class];
        yield 'Projects' => ['Projects', ProjectsService::class];
        yield 'GraphQL' => ['GraphQL', GraphQLService::class];
        yield 'Reviews' => ['Reviews', ReviewsService::class];
        yield 'Messaging' => ['Messaging', MessagingService::class];
    }

    /**
     * A module with no PHP routes left keeps its released SDK param order: tests/unit/SDK/ParametersTest.php
     * checks the PHP routes against app/config/sdks/parameters.lock.json, this the Rust declarations.
     */
    #[RunInSeparateProcess]
    public function testRustOnlyModulesKeepTheLockedParameterOrder(): void
    {
        $rustOnly = static fn (array $methods) => \array_filter($methods, ParametersTest::rustOnly(...), ARRAY_FILTER_USE_KEY);

        $declared = \array_filter(\array_map($rustOnly, ParametersTest::methods([RustRoutes::users()])));
        $locked = \array_filter(\array_map($rustOnly, ParametersTest::locked()));

        $this->assertNotEmpty($declared);
        $this->assertSame($locked, $declared, 'Rust declarations do not match app/config/sdks/parameters.lock.json');
    }

    /** @param class-string<Service> $service */
    #[DataProvider('completeServices')]
    #[RunInSeparateProcess]
    public function testServiceContractsBeforeRendering(string $module, string $service): void
    {
        $routes = $this->exportRustDeclarations();
        $prefix = "Appwrite\\Platform\\Modules\\$module\\Http\\";
        $loaded = \array_filter(\get_declared_classes(), static fn (string $class) => \stripos($class, $prefix) === 0);
        $this->assertSame([], $loaded);

        // Only resolve the reference actions after checking that the exporter did not load them.
        // Load the module constants used by the PHP reference actions.
        new \Appwrite\Platform\Appwrite();
        $actions = (new $service())->getActions();
        $names = \array_column($routes[\strtolower($module)], 'name');
        if (\in_array($module, ['Storage', 'Databases', 'Alerts', 'VCS', 'Webhooks', 'Organization', 'Project', 'Projects', 'GraphQL', 'Reviews', 'Videos', 'Functions'], true)) {
            // Callback and other internal actions have no SDK method.
            $actions = \array_filter($actions, static fn ($action) => !empty($action->getLabels()['sdk']));
        }
        if (!\in_array($module, ['Storage', 'Teams', 'Databases'], true)) {
            $this->assertSame(\array_keys($actions), $names);
        } else {
            // Storage, Teams and Databases retain their HTTP dispatch order.
            $this->assertEqualsCanonicalizing(\array_keys($actions), $names);
        }

        $definitions = \array_column($routes[\strtolower($module)], null, 'name');
        foreach ($actions as $name => $action) {
            $definition = $definitions[$name];
            // GraphQL declares its request body on the SDK method itself.
            $params = $action->getParams();
            $sdk = $action->getLabels()['sdk'];
            foreach (\is_array($sdk) ? $sdk : [$sdk] as $method) {
                $params += $method->getAdditionalParameters();
            }
            $this->assertSame(\array_keys($params), \array_column($definition['params'], 'name'), $name);
            $fields = \array_column($definition['params'], null, 'name');
            foreach ($action->getParams() as $key => $param) {
                $this->assertParameterContract("$module.$name.$key", $param, $fields[$key]);
            }
            $this->assertSame($action->getHttpPath(), $definition['path'], $name);
            $this->assertSame($action->getHttpMethods()[0], $definition['method'], $name);
            $this->assertSame(
                $this->methodMetadata($action->getLabels()['sdk']),
                $this->methodMetadata(Declaration::sdk($definition)),
                $name,
            );
        }
    }

    /**
     * Compare live PHP validators with exported metadata without rebuilding the PHP spec platform.
     *
     * @param array<string, mixed> $param
     * @param array<string, mixed> $field
     */
    private function assertParameterContract(string $name, array $param, array $field): void
    {
        $this->assertSame($param['optional'] ?? false, $field['optional'] ?? false, "$name.optional");
        $validator = $param['validator'];
        if ($validator instanceof \Closure) {
            // Build and runtime sizes may differ even when their default catalogs match.
            if ($field['validator'] === 'ComputeSpecification') {
                foreach (['buildSpecifications', 'runtimeSpecifications'] as $allowed) {
                    $plan = ['buildSpecifications' => [], 'runtimeSpecifications' => []];
                    $plan[$allowed] = ['s-1vcpu-512mb'];
                    $this->assertSame($allowed === $field['planKey'], $validator($plan)->isValid('s-1vcpu-512mb'), "$name.$allowed");
                }
            }
            return;
        }

        $this->assertSame($validator instanceof Nullable, $field['nullable'] ?? false, "$name.nullable");
        if ($validator instanceof Nullable) {
            $validator = $validator->getValidator();
        }
        if ($validator::class === Text::class) {
            $this->assertContains($field['validator'], ['Text', 'PasswordFormat'], $name);
            // Bound fixture allocations even for unbounded and multi-megabyte inputs.
            $max = $field['max'];
            if ($max > 0 && $max <= 65536) {
                $this->assertTrue($validator->isValid(\str_repeat('1', $max)), "$name.max");
                $this->assertFalse($validator->isValid(\str_repeat('1', $max + 1)), "$name.max");
            }
        } elseif ($validator instanceof Range && !\in_array($field['validator'], ['FunctionTimeout', 'SiteTimeout'], true)) {
            $this->assertSame($validator->getFormat() === Range::TYPE_FLOAT ? 'FloatRange' : 'Range', $field['validator'], $name);
            $this->assertSame($validator->getMin(), $field['min'], "$name.min");
            $this->assertSame($validator->getMax(), $field['max'], "$name.max");
        } elseif ($validator instanceof WhiteList && isset($field['values'])) {
            $this->assertSame($validator->getList(), $field['values'], "$name.values");
        } elseif ($validator instanceof Boolean) {
            $this->assertSame('Boolean', $field['validator'], $name);
            $declared = new Boolean($field['loose'] ?? true);
            foreach ([true, false, 'true', 'false', 0, 1] as $value) {
                $this->assertSame($validator->isValid($value), $declared->isValid($value), $name);
            }
        } elseif ($validator instanceof Permissions) {
            $this->assertSame('Permissions', $field['validator'], $name);
            $declared = new Permissions($field['max'], array_map(PermissionType::from(...), $field['allowed']));
            foreach (['create', 'read', 'update', 'delete', 'write'] as $permission) {
                $value = [$permission . '("any")'];
                $this->assertSame($validator->isValid($value), $declared->isValid($value), "$name.$permission");
            }
            foreach ([$field['max'], $field['max'] + 1] as $count) {
                $value = \array_fill(0, $count, 'read("any")');
                $this->assertSame($validator->isValid($value), $declared->isValid($value), "$name.$count");
            }
        }
    }

    /** @param Method|list<Method> $sdk */
    private function methodMetadata(Method|array $sdk): array
    {
        $methods = [];
        foreach (\is_array($sdk) ? $sdk : [$sdk] as $method) {
            $metadata = [
                'contentType' => $method->getContentType(),
                'locationAuth' => $method->getLocationAuth(),
                'requestType' => $method->getRequestType(),
                'packaging' => $method->isPackaging(),
            ];
            // A shared route can expose different required inputs and auth for each SDK method.
            if ($method->getParameters() !== []) {
                $metadata['summary'] = $method->getSummary();
                $metadata['auth'] = $method->getAuth();
                foreach ($method->getParameters() as $parameter) {
                    $metadata['parameters'][] = [$parameter->getName(), $parameter->getOptional()];
                }
            }
            $methods[$method->getMethodName()] = $metadata;
        }

        return $methods;
    }

    /** @return array<string, list<array<string, mixed>>> */
    private function exportRustDeclarations(): array
    {
        $command = (new Command('/usr/local/bin/appwrite-rust'))->argument('spec-routes');
        $stdout = '';
        $stderr = '';
        $this->assertSame(0, Console::execute($command, '', $stdout, $stderr), 'Rust route export failed');

        return \json_decode($stdout, true, flags: JSON_THROW_ON_ERROR);
    }

    /** @return list<string> */
    private function outputs(string $directory): array
    {
        return \array_values(\array_diff(\scandir($directory), ['.', '..', 'rust']));
    }

    /** @return array<string, string> */
    private function collect(string $directory, string $source): array
    {
        if (!\is_dir("$directory/$source")) {
            $this->assertTrue(\mkdir("$directory/$source"));
        }

        $files = [];
        foreach ($this->outputs($directory) as $name) {
            $file = "$directory/$name";
            $destination = "$directory/$source/$name";
            $this->assertFileDoesNotExist($destination);
            $this->assertGreaterThan(0, \filesize($file));
            $files[$name] = \hash_file('sha256', $file);
            $this->assertTrue(\rename($file, $destination));
        }

        return $files;
    }
}
