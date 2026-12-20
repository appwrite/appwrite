<?php

declare(strict_types=1);

namespace Tests\E2E\Specs;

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
use Appwrite\Platform\Modules\Teams\Services\Http as TeamsService;
use Appwrite\Platform\Modules\VCS\Services\Http as VCSService;
use Appwrite\Platform\Modules\Videos\Services\Http as VideosService;
use Appwrite\Platform\Modules\Webhooks\Services\Http as WebhooksService;
use Appwrite\Platform\Tasks\Specs;
use Appwrite\Runtimes\Runtimes;
use Appwrite\SDK\Method;
use Appwrite\SDK\Specification\SpecPlatform;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;
use Tests\Unit\SDK\ParametersTest;
use Utopia\Cache\Adapter\None;
use Utopia\Cache\Cache;
use Utopia\Config\Config;
use Utopia\Console\Command;
use Utopia\Console\Console;
use Utopia\Database\Adapter\MySQL;
use Utopia\Database\Database;
use Utopia\Database\Validator\Permissions;
use Utopia\Http\Http;
use Utopia\Http\Router;
use Utopia\Platform\Service;
use Utopia\Validator\Boolean;
use Utopia\Validator\Nullable;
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
        Config::setParam('runtimes', (new Runtimes('v5'))->getAll(supported: false));
        // Users has no PHP code left: both sides document it from the Rust declarations.
        $specPlatform = new SpecPlatform($this->exportRustDeclarations(), reference: true);
        require $root . '/app/controllers/general.php';
        (new Specs())->action($version, $mode, 'no', null, null);
        $reference = $this->collect($directory, 'php');
        $prefix = $mode === 'mocks' ? 'mocks' : $version;
        $this->assertCount(4, $reference);
        foreach (['', '-client', '-server', '-console'] as $suffix) {
            $this->assertArrayHasKey("open-api3-$prefix$suffix.json", $reference);
        }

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
        }
    }

    /** @param array<string, mixed> $paths */
    private function assertNullableParameterSchemas(array $paths): void
    {
        // A second Nullable wrapper hides the inner validator from the OpenAPI renderer.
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

    #[RunInSeparateProcess]
    public function testDatabaseContractsDoNotLoadPhpActions(): void
    {
        $names = \array_column($this->loadRustDeclarations()['databases'], 'name');
        foreach (['Databases' => '', 'TablesDB' => 'Tables', 'DocumentsDB' => 'DocumentsDB', 'VectorsDB' => 'VectorsDB'] as $api => $database) {
            $contracts = [
                'Get' => "get{$database}Database",
                'XList' => "list{$database}Databases",
                'Create' => "create{$database}Database",
                'Update' => "update{$database}Database",
                'Delete' => "delete{$database}Database",
            ];
            if ($api === 'Databases' || $api === 'TablesDB') {
                $bulk = $api === 'Databases' ? 'Collections\\Documents\\Bulk' : 'Tables\\Rows\\Bulk';
                $plural = $api === 'Databases' ? 'Documents' : 'Rows';
                foreach (['Update', 'Upsert', 'Delete'] as $verb) {
                    $contracts["$bulk\\$verb"] = \lcfirst($verb) . $plural;
                }
                $folder = $api === 'Databases' ? 'Collections\\Attributes' : 'Tables\\Columns';
                $suffix = $api === 'Databases' ? 'Attribute' : 'Column';
                foreach (['Email', 'IP', 'URL', 'Datetime', 'Enum', 'Float', 'Integer', 'BigInt', 'String', 'Varchar', 'Text', 'Mediumtext', 'Longtext', 'Point', 'Line', 'Polygon', 'Relationship'] as $class) {
                    $type = match ($class) {
                        'IP' => 'Ip',
                        'URL' => 'Url',
                        default => $class,
                    };
                    $contracts["$folder\\$class\\Create"] = "create$type$suffix";
                    $contracts["$folder\\$class\\Update"] = "update$type$suffix";
                }
            }
            if ($api === 'Databases') {
                $contracts['Collections\\Documents\\Get'] = 'getDocument';
                $contracts['Collections\\Documents\\Delete'] = 'deleteDocument';
                $contracts['Collections\\Documents\\Upsert'] = 'upsertDocument';
                $contracts['Collections\\Documents\\Update'] = 'updateDocument';
                $contracts['Collections\\Documents\\XList'] = 'listDocuments';
                $contracts['Collections\\Documents\\Queries\\Create'] = 'createDocumentsQuery';
                $contracts['Collections\\Documents\\Attribute\\Decrement'] = 'decrementDocumentAttribute';
                $contracts['Collections\\Documents\\Attribute\\Increment'] = 'incrementDocumentAttribute';
                $contracts['Collections\\Indexes\\XList'] = 'listIndexes';
                $contracts['Collections\\Attributes\\Get'] = 'getAttribute';
                $contracts['Collections\\Attributes\\XList'] = 'listAttributes';
                $contracts['Collections\\Attributes\\Delete'] = 'deleteAttribute';
                $contracts['Collections\\Attributes\\Boolean\\Create'] = 'createBooleanAttribute';
                $contracts['Collections\\Attributes\\Boolean\\Update'] = 'updateBooleanAttribute';
            }
            if ($api === 'TablesDB') {
                $contracts['Tables\\Rows\\Get'] = 'getRow';
                $contracts['Tables\\Rows\\Delete'] = 'deleteRow';
                $contracts['Tables\\Rows\\Upsert'] = 'upsertRow';
                $contracts['Tables\\Rows\\Update'] = 'updateRow';
                $contracts['Tables\\Rows\\XList'] = 'listRows';
                $contracts['Tables\\Rows\\Queries\\Create'] = 'createRowsQuery';
                $contracts['Tables\\Rows\\Column\\Decrement'] = 'decrementRowColumn';
                $contracts['Tables\\Rows\\Column\\Increment'] = 'incrementRowColumn';
                $contracts['Tables\\Columns\\Delete'] = 'deleteColumn';
                $contracts['Tables\\Columns\\Boolean\\Create'] = 'createBooleanColumn';
                $contracts['Tables\\Columns\\Boolean\\Update'] = 'updateBooleanColumn';
                $contracts['Tables\\Get'] = 'getTable';
                $contracts['Tables\\XList'] = 'listTables';
                $contracts['Tables\\Columns\\Get'] = 'getColumn';
                $contracts['Tables\\Columns\\XList'] = 'listColumns';
                $contracts['Tables\\Delete'] = 'deleteTable';
                $contracts['Tables\\Update'] = 'updateTable';
                $contracts['Tables\\Create'] = 'createTable';
                $contracts['Tables\\Indexes\\Get'] = 'getColumnIndex';
                $contracts['Tables\\Indexes\\XList'] = 'listColumnIndexes';
                $contracts['Tables\\Indexes\\Create'] = 'createColumnIndex';
                $contracts['Tables\\Indexes\\Delete'] = 'deleteColumnIndex';
            } else {
                $contracts['Collections\\Delete'] = "delete{$database}Collection";
                $contracts['Collections\\Update'] = "update{$database}Collection";
                $contracts['Collections\\Get'] = "get{$database}Collection";
                $contracts['Collections\\XList'] = "list{$database}Collections";
                $contracts['Collections\\Create'] = "create{$database}Collection";
                $contracts['Collections\\Indexes\\Get'] = "get{$database}Index";
                $contracts['Collections\\Indexes\\Create'] = "create{$database}Index";
                $contracts['Collections\\Indexes\\Delete'] = "delete{$database}Index";
            }
            if (\in_array($api, ['DocumentsDB', 'VectorsDB'], true)) {
                $contracts['Transactions\\Operations\\Create'] = "create{$database}Operations";
                $contracts['Collections\\Indexes\\XList'] = "list{$database}Indexes";
                $contracts['Collections\\Documents\\Get'] = "get{$database}Document";
                $contracts['Collections\\Documents\\XList'] = "list{$database}Documents";
                $contracts['Collections\\Documents\\Queries\\Create'] = "create{$database}DocumentsQuery";
                $contracts['Collections\\Documents\\Create'] = "create{$database}Document";
                $contracts['Collections\\Documents\\Delete'] = "delete{$database}Document";
                $contracts['Collections\\Documents\\Update'] = "update{$database}Document";
                $contracts['Collections\\Documents\\Upsert'] = "upsert{$database}Document";
                $contracts['Collections\\Documents\\Bulk\\Delete'] = "delete{$database}Documents";
                $contracts['Collections\\Documents\\Bulk\\Update'] = "update{$database}Documents";
                $contracts['Collections\\Documents\\Bulk\\Upsert'] = "upsert{$database}Documents";
            }
            if ($api === 'DocumentsDB') {
                $contracts['Collections\\Documents\\Attribute\\Increment'] = 'incrementDocumentsDBDocumentAttribute';
                $contracts['Collections\\Documents\\Attribute\\Decrement'] = 'decrementDocumentsDBDocumentAttribute';
            }
            foreach ($contracts as $class => $name) {
                $this->assertContains($name, $names);
                $this->assertFalse(\class_exists("Appwrite\\Platform\\Modules\\Databases\\Http\\$api\\$class", false), $name);
            }

            if ($api === 'Databases' || $api === 'TablesDB') {
                $name = $api === 'Databases' ? 'createDatabasesTransactionOperations' : 'createOperations';
                $this->assertContains($name, $names);
                $this->assertFalse(\class_exists("Appwrite\\Platform\\Modules\\Databases\\Http\\$api\\Transactions\\Operations\\Create", false), $name);
            }
            $prefix = $api === 'TablesDB' ? '' : $api;
            foreach ([
                'Create' => "create{$prefix}Transaction",
                'Delete' => "delete{$prefix}Transaction",
                'Get' => "get{$prefix}Transaction",
                'XList' => "list{$prefix}Transactions",
                'Update' => "update{$prefix}Transaction",
            ] as $class => $name) {
                $this->assertContains($name, $names);
                $this->assertFalse(\class_exists("Appwrite\\Platform\\Modules\\Databases\\Http\\$api\\Transactions\\$class", false), $name);
            }
        }

        $this->assertContains('createTextEmbeddings', $names);
        $this->assertFalse(\class_exists(\Appwrite\Platform\Modules\Databases\Http\Embeddings\Text\Create::class, false));
        $actions = \array_intersect_key((new DatabasesService())->getActions(), \array_flip($names));
        $this->assertCount(\count($names), $actions);
        $this->assertSdkMetadata($actions);
    }

    #[RunInSeparateProcess]
    public function testComputeContractsDoNotLoadPhpActions(): void
    {
        $routes = $this->loadRustDeclarations();
        foreach (['Functions' => ['Function', 'Execution'], 'Sites' => ['Site', 'Log']] as $module => $resources) {
            $names = \array_column($routes[\strtolower($module)], 'name');
            $expected = [
                ($module === 'Functions' ? 'listFunctionFrameworks' : 'listFrameworks') => 'Frameworks\\XList',
                'getTemplate' => 'Templates\\Get',
                'listTemplates' => 'Templates\\XList',
                'listSpecifications' => 'Specifications\\XList',
                "get{$resources[0]}" => "{$module}\\Get",
                "list{$module}" => "{$module}\\XList",
                "update{$resources[0]}Deployment" => "{$module}\\Deployment\\Update",
                'createDeployment' => 'Deployments\\Create',
                'createTemplateDeployment' => 'Deployments\\Template\\Create',
                'createVcsDeployment' => 'Deployments\\Vcs\\Create',
                'getDeploymentDownload' => 'Deployments\\Download\\Get',
                'createDuplicateDeployment' => 'Deployments\\Duplicate\\Create',
                'updateDeploymentStatus' => 'Deployments\\Status\\Update',
                'listDeployments' => 'Deployments\\XList',
                'getDeployment' => 'Deployments\\Get',
                'createVariable' => 'Variables\\Create',
                'listVariables' => 'Variables\\XList',
                'getVariable' => 'Variables\\Get',
                'updateVariable' => 'Variables\\Update',
            ];
            if ($module === 'Functions') {
                $expected['listRuntimes'] = 'Runtimes\\XList';
            }
            foreach ([...$resources, 'Deployment', 'Variable'] as $resource) {
                $expected["delete{$resource}"] = "{$resource}s\\Delete";
            }
            foreach ($expected as $name => $class) {
                $this->assertContains($name, $names);
                $this->assertFalse(\class_exists("Appwrite\\Platform\\Modules\\{$module}\\Http\\{$class}", false), $name);
            }
            $service = $module === 'Functions' ? new FunctionsService() : new SitesService();
            $actions = \array_intersect_key($service->getActions(), $expected);
            $this->assertCount(\count($expected), $actions);
            $this->assertSdkMetadata($actions);
        }
    }

    public static function completeServices(): \Generator
    {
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
        $this->loadRustDeclarations();
        $rustOnly = static fn (array $methods) => \array_filter($methods, ParametersTest::rustOnly(...), ARRAY_FILTER_USE_KEY);

        $declared = \array_filter(\array_map($rustOnly, ParametersTest::methods()));
        $locked = \array_filter(\array_map($rustOnly, ParametersTest::locked()));

        $this->assertNotEmpty($declared);
        $this->assertSame($locked, $declared, 'Rust declarations do not match app/config/sdks/parameters.lock.json');
    }

    /** @param class-string<Service> $service */
    #[DataProvider('completeServices')]
    #[RunInSeparateProcess]
    public function testServiceContractsBeforeRendering(string $module, string $service): void
    {
        $routes = $this->loadRustDeclarations();
        $prefix = "Appwrite\\Platform\\Modules\\$module\\Http\\";
        $loaded = \array_filter(\get_declared_classes(), static fn (string $class) => \stripos($class, $prefix) === 0);
        $this->assertSame([], $loaded);

        // Only resolve the reference actions after checking that the exporter did not load them.
        $actions = (new $service())->getActions();
        $names = \array_column($routes[\strtolower($module)], 'name');
        if (\in_array($module, ['Alerts', 'VCS', 'Webhooks', 'Organization', 'Project', 'Projects', 'GraphQL', 'Reviews', 'Videos'], true)) {
            // Callback and other internal actions have no SDK method.
            $actions = \array_filter($actions, static fn ($action) => !empty($action->getLabels()['sdk']));
        }
        if ($module !== 'Teams') {
            $this->assertSame(\array_keys($actions), $names);
        } else {
            // Teams retains its HTTP dispatch order.
            $this->assertEqualsCanonicalizing(\array_keys($actions), $names);
        }

        $this->assertSdkMetadata($actions);
    }

    /** @param array<string, \Utopia\Platform\Action> $actions */
    private function assertSdkMetadata(array $actions): void
    {
        $registered = Http::getRoutes();
        foreach ($actions as $name => $action) {
            [$path] = Router::preparePath($action->getHttpPath());
            $route = $registered[$action->getHttpMethods()[0]][$path];

            // OpenAPI removes response content for 204 and omits Boolean coercion rules.
            $this->assertSame(
                $this->methodMetadata($action->getLabels()['sdk']),
                $this->methodMetadata($route->getLabel('sdk', [])),
                $name,
            );
            foreach ($action->getParams() as $key => $param) {
                $expected = $param['validator'];
                if ($name === 'createTextEmbeddings' && $key === 'model') {
                    $actual = $route->getParams()[$key]['validator'];
                    foreach (['nomic-embed-text', 'all-minilm', 'unknown'] as $model) {
                        $this->assertSame($expected->isValid($model), $actual->isValid($model), "$name.$key.$model");
                    }
                }
                if ($name === 'createTextEmbeddings' && $key === 'texts') {
                    $actual = $route->getParams()[$key]['validator'];
                    $this->assertIsCallable($actual);
                    foreach ([1, 2] as $limit) {
                        $plan = ['databasesMaxEmbeddingTexts' => $limit];
                        $reference = $expected($plan);
                        $validator = $actual($plan);
                        foreach ([['first'], ['first', 'second'], ['   ']] as $texts) {
                            $this->assertSame($reference->isValid($texts), $validator->isValid($texts), "$name.$key.$limit");
                        }
                    }
                }
                // Both APIs publish arrays, but their operation identifiers differ.
                if ($key === 'operations' && \in_array($name, ['createDatabasesTransactionOperations', 'createOperations'], true)) {
                    $actual = $route->getParams()[$key]['validator'];
                    $delete = ['action' => 'delete', 'databaseId' => 'db'];
                    $document = [$delete + ['collectionId' => 'books', 'documentId' => 'book']];
                    $row = [$delete + ['tableId' => 'books', 'rowId' => 'book']];
                    $this->assertSame($name === 'createOperations', $actual->isValid($row), $name);
                    $this->assertSame($name === 'createDatabasesTransactionOperations', $actual->isValid($document), $name);
                    $this->assertSame($expected->isValid([$delete]), $actual->isValid([$delete]), $name);
                }
                // Rendered schemas cannot prove that the plan controls the batch size.
                if ($key === 'documents' && \in_array($name, ['upsertDocumentsDBDocuments', 'upsertVectorsDBDocuments', 'createDocumentsDBDocument', 'createVectorsDBDocument'], true)) {
                    $actual = $route->getParams()[$key]['validator'];
                    $this->assertIsCallable($actual);
                    $documents = [['name' => 'first'], ['name' => 'second']];
                    foreach ([1, 2] as $limit) {
                        $plan = ['databasesBatchSize' => $limit];
                        $reference = $expected($plan);
                        $validator = $actual($plan);
                        $this->assertSame($limit === 2, $reference->isValid($documents), $name);
                        $this->assertSame($reference->isValid($documents), $validator->isValid($documents), $name);
                        $this->assertFalse($validator->isValid(['invalid']), $name);
                    }
                }
                $actual = $route->getParams()[$key]['validator'] ?? null;
                // The two services share enum names but support different reference types and ordering.
                if ($key === 'type' && \in_array($name, ['createTemplateDeployment', 'createVcsDeployment', 'getDeploymentDownload'], true)) {
                    $this->assertInstanceOf(WhiteList::class, $expected);
                    $this->assertInstanceOf(WhiteList::class, $actual);
                    $this->assertSame($expected->getList(), $actual->getList(), "$name.$key");
                }
                if ($key === 'expiresAt' && \in_array($name, ['upsertPresence', 'updatePresence'], true)) {
                    $this->assertIsCallable($actual);
                    $reference = $expected();
                    $validator = $actual();
                    foreach (['-1 day', '+1 day', '+31 days'] as $offset) {
                        $date = (new \DateTimeImmutable($offset))->format(DATE_ATOM);
                        $this->assertSame($reference->isValid($date), $validator->isValid($date), "$name.$key.$offset");
                    }
                }
                if ($key === 'default' && \in_array($name, ['createDatetimeAttribute', 'updateDatetimeAttribute', 'createDatetimeColumn', 'updateDatetimeColumn'], true)) {
                    // Resolve the same adapter limits that the specs task injects at render time.
                    $db = new Database(new MySQL(new \stdClass()), new Cache(new None()));
                    $this->assertIsCallable($actual);
                    $expected = $expected($db);
                    $actual = $actual($db);
                    foreach ([null, '0999-12-31T23:59:59Z', '2020-10-15T06:38:00.000+00:00', 'invalid'] as $value) {
                        $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key");
                    }
                }
                if ($expected instanceof Nullable) {
                    $this->assertInstanceOf(Nullable::class, $actual, "$name.$key");
                    // A nullable default can still be mandatory when updating an attribute or column.
                    $this->assertSame($param['optional'], $route->getParams()[$key]['optional'], "$name.$key.optional");
                    $expected = $expected->getValidator();
                    $actual = $actual->getValidator();
                }
                if (\in_array($key, ['size', 'default'], true) && \preg_match('/^(create|update)(String|Varchar|Text|Mediumtext|Longtext)(Attribute|Column)$/', $name)) {
                    $values = $key === 'size' ? [0, 1, 16381, 16382, APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH, APP_DATABASE_ATTRIBUTE_STRING_MAX_LENGTH + 1] : ['', 'Hello World'];
                    foreach ($values as $value) {
                        $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key");
                    }
                }
                if (\in_array($key, ['min', 'max', 'default'], true) && \preg_match('/^(create|update)(Float|Integer|BigInt)(Attribute|Column)$/', $name)) {
                    $this->assertSame($expected::class, $actual::class, "$name.$key");
                    foreach ([0, 1.5, '1.5', '42', 2147483648, PHP_INT_MAX] as $value) {
                        $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key");
                    }
                }
                if ($expected instanceof Permissions) {
                    $this->assertInstanceOf(Permissions::class, $actual);
                    foreach (['create', 'read', 'update', 'delete', 'write'] as $permission) {
                        $value = [$permission . '("any")'];
                        $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key.$permission");
                    }
                    foreach ([APP_LIMIT_ARRAY_PARAMS_SIZE, APP_LIMIT_ARRAY_PARAMS_SIZE + 1] as $count) {
                        $value = \array_fill(0, $count, 'read("any")');
                        $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key.$count");
                    }
                }
                if (!$expected instanceof Boolean) {
                    continue;
                }
                $this->assertInstanceOf(Boolean::class, $actual);
                foreach ([true, false, 'true', 'false', 0, 1] as $value) {
                    $this->assertSame($expected->isValid($value), $actual->isValid($value), "$name.$key");
                }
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

    /** @return array<string, list<array<string, mixed>>> */
    private function loadRustDeclarations(): array
    {
        $routes = $this->exportRustDeclarations();
        (new SpecPlatform($routes))->init(Service::TYPE_HTTP);

        return $routes;
    }

    /** @return list<string> */
    private function outputs(string $directory): array
    {
        return \array_values(\array_diff(\scandir($directory), ['.', '..', 'php', 'rust']));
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
