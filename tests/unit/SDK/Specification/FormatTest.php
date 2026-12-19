<?php

namespace Tests\Unit\SDK\Specification;

use Appwrite\Auth\Validator\Hash\Argon2;
use Appwrite\Auth\Validator\Hash\Bcrypt;
use Appwrite\Auth\Validator\Hash\PHPass;
use Appwrite\Platform\Tasks\Specs;
use Appwrite\SDK\AuthType;
use Appwrite\SDK\ContentType;
use Appwrite\SDK\Method;
use Appwrite\SDK\MethodType;
use Appwrite\SDK\Parameter;
use Appwrite\SDK\Response as SDKResponse;
use Appwrite\SDK\Specification\Format;
use Appwrite\SDK\Specification\Format\OpenAPI3;
use Appwrite\SDK\Specification\Validator\PasswordFormat;
use Appwrite\Utopia\Database\Validator\CustomId;
use Appwrite\Utopia\Database\Validator\Queries\VcsRepositories;
use Appwrite\Utopia\Response;
use Appwrite\Utopia\Response\Model\AlgoArgon2;
use Appwrite\Utopia\Response\Model\AlgoBcrypt;
use Appwrite\Utopia\Response\Model\AlgoMd5;
use Appwrite\Utopia\Response\Model\AlgoPhpass;
use Appwrite\Utopia\Response\Model\AlgoScrypt;
use Appwrite\Utopia\Response\Model\AlgoScryptModified;
use Appwrite\Utopia\Response\Model\AlgoSha;
use Appwrite\Utopia\Response\Model as ResponseModel;
use Appwrite\Utopia\Response\Model\AttributeLine;
use Appwrite\Utopia\Response\Model\ColumnBigInt;
use Appwrite\Utopia\Response\Model\ColumnEmail;
use Appwrite\Utopia\Response\Model\ColumnString;
use Appwrite\Utopia\Response\Model\Error as ErrorModel;
use Appwrite\Utopia\Response\Model\ErrorDev;
use Appwrite\Utopia\Response\Model\FrameworkAdapter;
use Appwrite\Utopia\Response\Model\HealthAntivirus;
use Appwrite\Utopia\Response\Model\HealthStatus;
use Appwrite\Utopia\Response\Model\Installation;
use Appwrite\Utopia\Response\Model\Message;
use Appwrite\Utopia\Response\Model\Metric;
use Appwrite\Utopia\Response\Model\Migration;
use Appwrite\Utopia\Response\Model\None as NoneModel;
use Appwrite\Utopia\Response\Model\PlatformAndroid;
use Appwrite\Utopia\Response\Model\PlatformApple;
use Appwrite\Utopia\Response\Model\PlatformLinux;
use Appwrite\Utopia\Response\Model\PlatformList;
use Appwrite\Utopia\Response\Model\PlatformWeb;
use Appwrite\Utopia\Response\Model\PlatformWindows;
use Appwrite\Utopia\Response\Model\Preferences;
use Appwrite\Utopia\Response\Model\Presence;
use Appwrite\Utopia\Response\Model\Provider;
use Appwrite\Utopia\Response\Model\Team;
use Appwrite\Utopia\Response\Model\TemplateFramework;
use Appwrite\Utopia\Response\Model\TemplateSite;
use Appwrite\Utopia\Response\Model\TemplateVariable;
use Appwrite\Utopia\Response\Model\Topic;
use Appwrite\Utopia\Response\Model\UsageDataPoint;
use Appwrite\Utopia\Response\Model\UsageProject;
use Appwrite\Utopia\Response\Model\User;
use Appwrite\Utopia\Response\Model\Webhook;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Utopia\Database\Validator\Key;
use Utopia\Database\Validator\Queries\Base;
use Utopia\Database\Validator\Query\Limit;
use Utopia\Database\Validator\Query\Offset;
use Utopia\Database\Validator\Spatial;
use Utopia\DI\Container;
use Utopia\Http\Route;
use Utopia\OpenAPI\Model\CompositeSchema;
use Utopia\OpenAPI\Model\Composition;
use Utopia\OpenAPI\Model\Discriminator;
use Utopia\OpenAPI\Parser;
use Utopia\Platform\Enum;
use Utopia\Query\Schema\ColumnType;
use Utopia\Validator\AnyOf;
use Utopia\Validator\ArrayList;
use Utopia\Validator\Assoc;
use Utopia\Validator\Boolean as BooleanValidator;
use Utopia\Validator\Domain;
use Utopia\Validator\FloatValidator;
use Utopia\Validator\HexColor;
use Utopia\Validator\Integer as IntegerValidator;
use Utopia\Validator\JSON;
use Utopia\Validator\Multiple;
use Utopia\Validator\Nullable;
use Utopia\Validator\Range;
use Utopia\Validator\Text;
use Utopia\Validator\Validator;
use Utopia\Validator\WhiteList;

class TestFormat extends Format
{
    public function getName(): string
    {
        return 'test';
    }

    public function parse(): array
    {
        return [];
    }

    public function requestParameterConfig(bool $optional, bool $nullable, mixed $default, string $methodName = '', string $paramName = ''): array
    {
        return $this->getRequestParameterConfig($optional, $nullable, $default, $methodName, $paramName);
    }

    public function arrayItemsSchema(mixed $example): array
    {
        return $this->getArrayItemsSchema($example);
    }
}

class MixedValidator extends \Utopia\Validator\Validator
{
    public function getDescription(): string
    {
        return 'Mixed value';
    }

    public function isArray(): bool
    {
        return false;
    }

    public function isValid($value): bool
    {
        return true;
    }

    public function getType(): string
    {
        return self::TYPE_MIXED;
    }
}

final class FormatTest extends TestCase
{
    private TestFormat $format;

    protected function setUp(): void
    {
        parent::setUp();

        $this->format = new TestFormat(new Container(), [], [], [], [], ['console' => 0], 'console');
    }

    public function testCompoundResponsePreservesOverlappingModelConditions(): void
    {
        Method::$processed = [];
        Method::$errors = [];
        $route = (new Route('GET', '/v1/tests/column'))
            ->desc('Get column')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getColumn',
                description: 'Get column.',
                auth: [AuthType::ADMIN],
                responses: [new SDKResponse(code: 200, model: [Response::MODEL_COLUMN_STRING, Response::MODEL_COLUMN_EMAIL])],
            ));
        $spec = (new OpenAPI3(new Container(), [], [$route], [new ColumnString(), new ColumnEmail()], [], ['console' => 0], 'console'))->parse();
        $document = Parser::parse(json_encode($spec, JSON_THROW_ON_ERROR));
        $union = $document->paths['/tests/column']->operations['get']->responses['200']->content['application/json']->schema;

        $this->assertInstanceOf(CompositeSchema::class, $union);
        $this->assertSame(Composition::ANY_OF, $union->composition);
        $this->assertNotInstanceOf(Discriminator::class, $union->discriminator);
        $this->assertSame([
            ['reference' => '#/components/schemas/columnString', 'conditions' => [
                ['propertyName' => 'type', 'value' => 'string'],
            ]],
            ['reference' => '#/components/schemas/columnEmail', 'conditions' => [
                ['propertyName' => 'type', 'value' => 'string'],
                ['propertyName' => 'format', 'value' => 'email'],
            ]],
        ], $union->conditionalReferences());
    }

    public function testBigIntColumnKeepsItsTypeDiscriminator(): void
    {
        Method::$processed = [];
        Method::$errors = [];
        $route = (new Route('GET', '/v1/tests/column'))
            ->desc('Get column')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getColumn',
                description: 'Get column.',
                auth: [AuthType::ADMIN],
                responses: [new SDKResponse(code: 200, model: [Response::MODEL_COLUMN_BIGINT, Response::MODEL_COLUMN_STRING, Response::MODEL_COLUMN_EMAIL])],
            ));
        $spec = (new OpenAPI3(new Container(), [], [$route], [new ColumnBigInt(), new ColumnString(), new ColumnEmail()], [], ['console' => 0], 'console'))->parse();
        $document = Parser::parse(json_encode($spec, JSON_THROW_ON_ERROR));
        $union = $document->paths['/tests/column']->operations['get']->responses['200']->content['application/json']->schema;

        $this->assertInstanceOf(CompositeSchema::class, $union);
        $this->assertSame([
            ['reference' => '#/components/schemas/columnBigint', 'conditions' => [
                ['propertyName' => 'type', 'value' => 'bigint'],
            ]],
            ['reference' => '#/components/schemas/columnString', 'conditions' => [
                ['propertyName' => 'type', 'value' => 'string'],
            ]],
            ['reference' => '#/components/schemas/columnEmail', 'conditions' => [
                ['propertyName' => 'type', 'value' => 'string'],
                ['propertyName' => 'format', 'value' => 'email'],
            ]],
        ], $union->conditionalReferences(), 'Typed SDKs decode attribute and column unions by these type discriminators, so a bigint branch must keep its own.');
    }

    public function testProjectRequestParameterOverrides(): void
    {
        $createWebPlatform = $this->format->requestParameterConfig(true, false, '', 'project.createWebPlatform', 'hostname');
        $updateWebPlatform = $this->format->requestParameterConfig(true, false, '', 'project.updateWebPlatform', 'hostname');
        $listPlatforms = $this->format->requestParameterConfig(true, false, [], 'project.listPlatforms', 'queries');

        $this->assertTrue($createWebPlatform['required']);
        $this->assertFalse($createWebPlatform['emitDefault']);
        $this->assertTrue($updateWebPlatform['required']);
        $this->assertFalse($updateWebPlatform['emitDefault']);
        $this->assertTrue($listPlatforms['emitDefault']);
    }

    public function testProjectPlatformResponseTypeUsesSharedEnumMetadata(): void
    {
        $models = [
            new PlatformAndroid(),
            new PlatformWeb(),
            new PlatformApple(),
            new PlatformWindows(),
            new PlatformLinux(),
        ];

        foreach ($models as $model) {
            $this->assertSame('PlatformType', $model->getRules()['type']['enumSDKName']);
        }

        $this->assertArrayNotHasKey('enumSDKName', (new PlatformList())->getRules()['platforms']);
    }

    public function testHiddenRulesAreNotRequired(): void
    {
        $this->assertNotContains('key', (new PlatformWeb())->getRequired());
    }

    public function testExistingResponseEnumMetadataRemainsUnchanged(): void
    {
        $this->assertSame('HealthCheckStatus', (new HealthStatus())->getRules()['status']['enumSDKName']);
    }

    public function testUnionWithAFreeStringBranchEmitsAnyOf(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests'))
            ->desc('List tests')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'listTests',
                description: 'List tests.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('metrics', [], new AnyOf([
                new ArrayList(new WhiteList(['alpha', 'beta'], true), 10),
                new ArrayList(new Text(255), 10),
            ]), 'Metric names.', false, enum: new Enum(name: 'TestMetric'));

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $this->assertSame([
            'type' => 'string',
            'anyOf' => [
                [
                    'title' => 'TestMetric',
                    'type' => 'string',
                    'oneOf' => [
                        ['type' => 'string', 'enum' => ['alpha'], 'title' => 'alpha'],
                        ['type' => 'string', 'enum' => ['beta'], 'title' => 'beta'],
                    ],
                ],
                ['type' => 'string'],
            ],
        ], $spec['paths']['/tests']['get']['parameters'][0]['schema']['items']);
    }

    public function testClosedEnumEmitsAnnotatedBranchesInRequestBody(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('kind', 'basic', new WhiteList(['basic', 'advanced']), 'Test kind.', enum: new Enum(
                name: 'TestKind',
                map: ['basic' => 'Basic', 'advanced' => 'Advanced'],
            ));

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $kind = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties']['kind'];

        $this->assertSame('TestKind', $kind['title']);
        $this->assertSame([
            ['type' => 'string', 'enum' => ['basic'], 'title' => 'Basic'],
            ['type' => 'string', 'enum' => ['advanced'], 'title' => 'Advanced'],
        ], $kind['oneOf']);
        $this->assertSame('string', $kind['type']);
        $this->assertArrayNotHasKey('x-enum-name', $kind);
        $this->assertArrayNotHasKey('x-enum-keys', $kind);
    }

    #[DataProvider('defaultLocations')]
    public function testAnnotatedEnumDefaultsMatchAllowedValues(string $method): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route($method, '/v1/tests'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('timezone', '', new WhiteList(['utc', 'europe/london']), 'Timezone.', optional: true, enum: new Enum(name: 'TestTimezone'))
            ->param('validZone', 'utc', new WhiteList(['utc', 'europe/london']), 'Valid timezone.', optional: true, enum: new Enum(name: 'TestValidTimezone'))
            ->param('zones', ['invalid'], new ArrayList(new WhiteList(['utc', 'europe/london'])), 'Timezones.', optional: true, enum: new Enum(name: 'TestZones'))
            ->param('validZones', ['utc'], new ArrayList(new WhiteList(['utc', 'europe/london'])), 'Valid timezones.', optional: true, enum: new Enum(name: 'TestValidZones'))
            ->param('emptyZones', [], new ArrayList(new WhiteList(['utc'])), 'Empty timezones.', optional: true, enum: new Enum(name: 'TestEmptyZones'))
            ->param('openZone', 'custom', new AnyOf([new WhiteList(['utc']), new Text(64)]), 'Open timezone.', optional: true, enum: new Enum(name: 'TestOpenZone'))
            ->param('openZones', ['custom'], new AnyOf([new ArrayList(new WhiteList(['utc'])), new ArrayList(new Text(64))]), 'Open timezones.', optional: true, enum: new Enum(name: 'TestOpenZones'));

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $operation = $spec['paths']['/tests'][strtolower($method)];
        if ($method === 'GET') {
            $schemas = array_column($operation['parameters'], 'schema', 'name');
        } else {
            $schemas = $operation['requestBody']['content']['application/json']['schema']['properties'];
        }

        $this->assertArrayHasKey('oneOf', $schemas['timezone']);
        $this->assertArrayNotHasKey('default', $schemas['timezone']);
        $this->assertSame(['utc', 'europe/london'], array_column(array_column($schemas['timezone']['oneOf'], 'enum'), 0));
        $this->assertSame('utc', $schemas['validZone']['default']);
        $this->assertArrayNotHasKey('default', $schemas['zones']);
        $this->assertSame(['utc'], $schemas['validZones']['default']);
        $this->assertSame([], $schemas['emptyZones']['default']);
        $this->assertArrayHasKey('anyOf', $schemas['openZone']);
        $this->assertSame('custom', $schemas['openZone']['default']);
        $this->assertArrayHasKey('anyOf', $schemas['openZones']['items']);
        $this->assertSame(['custom'], $schemas['openZones']['default']);
    }

    public function testEnumNameMustNotOverlapServiceName(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('kind', 'basic', new WhiteList(['basic', 'advanced']), 'Test kind.', enum: new Enum());

        $format = new OpenAPI3(
            new Container(),
            [['name' => 'Kind', 'description' => 'Test kinds.']],
            [$route],
            [],
            [],
            ['console' => 0],
            'console',
        );

        $this->expectException(\RuntimeException::class);
        $this->expectExceptionMessage("Spec service name 'Kind' must not overlap enum 'kind'.");

        $format->parse();
    }

    public function testResponseModelEnumEmitsAnnotatedBranches(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/health'))
            ->desc('Get health')
            ->label('sdk', new Method(
                namespace: 'health',
                group: null,
                name: 'get',
                description: 'Get health.',
                auth: [AuthType::ADMIN],
                responses: [new SDKResponse(code: Response::STATUS_CODE_OK, model: Response::MODEL_HEALTH_STATUS)],
            ));

        $spec = (new OpenAPI3(new Container(), [], [$route], [new HealthStatus()], [], ['console' => 0], 'console'))->parse();
        $status = $spec['components']['schemas']['healthStatus']['properties']['status'];

        $this->assertSame('HealthCheckStatus', $status['title']);
        $this->assertNotEmpty($status['oneOf']);
        foreach ($status['oneOf'] as $branch) {
            $this->assertSame('string', $branch['type']);
            $this->assertCount(1, $branch['enum']);
            $this->assertSame($branch['enum'][0], $branch['title']);
        }
        $this->assertArrayNotHasKey('x-enum-name', $status);
    }

    public function testOpenApiCustomIdBodyFieldUsesGeneratedExample(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('userId', '', new CustomId(), 'User ID.');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $userId = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties']['userId'];

        $this->assertSame('<USER_ID>', $userId['example']);
        $this->assertArrayNotHasKey('x-example', $userId);
    }

    public function testOpenApiExamplesUseNativeSchemaTypes(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('metadata', [], new Assoc(), 'Metadata.', example: '{"enabled":true}')
            ->param('labels', [], new ArrayList(new Text(16)), 'Labels.', example: '["one","two"]')
            ->param('singleLabel', [], new ArrayList(new Text(16)), 'Single label.', example: 'one')
            ->param('count', 0, new Range(0, 100), 'Count.', example: '42')
            ->param('ratio', 0, new Range(0, 10, Range::TYPE_FLOAT), 'Ratio.', example: '2.5')
            ->param('enabled', false, new BooleanValidator(true), 'Enabled.', example: 'true')
            ->param('text', '', new Text(64), 'Text.', example: '["one","two"]');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        $this->assertEquals((object) ['enabled' => true], $properties['metadata']['example']);
        $this->assertSame(['one', 'two'], $properties['labels']['example']);
        $this->assertSame(['one'], $properties['singleLabel']['example']);
        $this->assertSame(42, $properties['count']['example']);
        $this->assertEqualsWithDelta(2.5, $properties['ratio']['example'], PHP_FLOAT_EPSILON);
        $this->assertTrue($properties['enabled']['example']);
        $this->assertSame('["one","two"]', $properties['text']['example']);
    }

    public static function defaultLocations(): \Iterator
    {
        yield ['GET'];
        yield ['POST'];
    }

    #[DataProvider('defaultLocations')]
    public function testEmptyObjectDefaultsSerializeAsObjects(string $method): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route($method, '/v1/tests'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('headers', [], new Assoc(), 'Headers.', optional: true)
            ->param('data', [], new JSON(), 'Data.', optional: true)
            ->param('metadata', ['enabled' => true], new Assoc(), 'Metadata.', optional: true)
            ->param('labels', [], new ArrayList(new Text(16)), 'Labels.', optional: true)
            ->param('count', 0, new Range(0, 100), 'Count.', optional: true)
            ->param('enabled', false, new BooleanValidator(true), 'Enabled.', optional: true);

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        // Check serialized JSON, where PHP's empty array and empty object differ.
        $operation = json_decode(json_encode($spec, JSON_THROW_ON_ERROR), flags: JSON_THROW_ON_ERROR)->paths->{'/tests'}->{strtolower($method)};
        if ($method === 'GET') {
            $schemas = [];
            foreach ($operation->parameters as $parameter) {
                $schemas[$parameter->name] = $parameter->schema;
            }
        } else {
            $schemas = (array) $operation->requestBody->content->{'application/json'}->schema->properties;
        }

        foreach (['headers', 'data'] as $name) {
            $this->assertSame('object', $schemas[$name]->type);
            $this->assertSame('{}', json_encode($schemas[$name]->default));
        }
        $this->assertEquals((object) ['enabled' => true], $schemas['metadata']->default);
        $this->assertSame('array', $schemas['labels']->type);
        $this->assertSame([], $schemas['labels']->default);
        $this->assertSame(0, $schemas['count']->default);
        $this->assertFalse($schemas['enabled']->default);
    }

    public function testCustomArrayValidatorsEmitArraySchemas(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $conditions = new class () extends Validator {
            public function getDescription(): string
            {
                return 'Array of conditions.';
            }

            public function isArray(): bool
            {
                return true;
            }

            public function isValid($value): bool
            {
                return \is_array($value);
            }

            public function getType(): string
            {
                return self::TYPE_ARRAY;
            }
        };

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('conditions', [], $conditions, 'Conditions.', optional: true);

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $schema = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties']['conditions'];

        $this->assertSame('array', $schema['type']);
        $this->assertSame('{}', \json_encode($schema['items']));
        $this->assertSame([], $schema['default']);
    }

    public function testMultipleEmitsItsDeclaredType(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('resource', [], new Multiple([], Validator::TYPE_ARRAY), 'Resources.', optional: true)
            ->param('url', '', new Multiple([new Text(256)], Validator::TYPE_STRING), 'URL.', example: 'https://example.com');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        $this->assertSame('array', $properties['resource']['type']);
        $this->assertSame(['type' => 'string'], $properties['resource']['items']);
        $this->assertSame('string', $properties['url']['type']);
        $this->assertArrayNotHasKey('items', $properties['url']);
        $this->assertSame('https://example.com', $properties['url']['example']);
    }

    public function testArrayListItemTypesAreValidOpenApiTypes(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('percents', [], new ArrayList(new FloatValidator()), 'Percents.', optional: true)
            ->param('counts', [], new ArrayList(new IntegerValidator()), 'Counts.', optional: true)
            ->param('labels', [], new ArrayList(new Text(16)), 'Labels.', optional: true)
            ->param('values', [], new ArrayList(new MixedValidator()), 'Values.', optional: true);

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        $this->assertSame(['type' => 'number', 'format' => 'double'], $properties['percents']['items']);
        $this->assertSame(['type' => 'integer'], $properties['counts']['items']);
        $this->assertSame(['type' => 'string'], $properties['labels']['items']);
        $this->assertInstanceOf(\stdClass::class, $properties['values']['items']);
        $this->assertSame('{}', json_encode($properties['values']['items']));
    }

    public function testMethodParameterOverridesFilterAndReplaceRouteParams(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTestWithOverrides',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
                parameters: [
                    new Parameter('engine', hide: true),
                    new Parameter('name', description: 'Overridden description.'),
                ],
            ))
            ->param('name', '', new Text(128), 'Original description.')
            ->param('engine', 'mysql', new Text(16), 'Engine.', true);

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        $this->assertArrayNotHasKey('engine', $properties);
        $this->assertSame('Overridden description.', $properties['name']['description']);
        $this->assertSame(['name'], $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['required']);
    }

    public function testMethodParameterNullDefaultOverridesRouteDefault(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $method = new Method(
            namespace: 'test',
            group: null,
            name: 'createTestWithNullDefault',
            description: 'Create test.',
            auth: [AuthType::ADMIN],
            responses: [],
            parameters: [
                new Parameter('engine', default: null),
                new Parameter('name', description: 'Overridden description.', optional: false),
            ],
        );

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->param('name', 'default-name', new Text(128), 'Original description.', true)
            ->param('engine', 'mysql', new Text(16), 'Engine.', true);

        $format = new class (new Container(), [], [], [], [], ['console' => 0], 'console') extends OpenAPI3 {
            /**
             * @return array<string, array<string, mixed>>
             */
            public function methodParameters(Route $route, Method $method): array
            {
                return $this->getMethodParameters($route, $method);
            }
        };

        $parameters = $format->methodParameters($route, $method);

        $this->assertNull($parameters['engine']['default']);
        $this->assertTrue($parameters['engine']['optional']);
        $this->assertSame('default-name', $parameters['name']['default']);
        $this->assertSame('Overridden description.', $parameters['name']['description']);
        $this->assertFalse($parameters['name']['optional']);
    }

    public function testDeleteRouteOptionalParamsAreQueryParams(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('DELETE', '/v1/tests/:testId'))
            ->desc('Delete test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'deleteTest',
                description: 'Delete test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('testId', '', new Text(256), 'Test ID.')
            ->param('transactionId', null, new Nullable(new Text(256)), 'Transaction ID.', true);

        $openApi = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $this->assertArrayNotHasKey('requestBody', $openApi['paths']['/tests/{testId}']['delete']);
        $this->assertCount(2, $openApi['paths']['/tests/{testId}']['delete']['parameters']);
        $this->assertSame('path', $openApi['paths']['/tests/{testId}']['delete']['parameters'][0]['in']);
        $this->assertSame('transactionId', $openApi['paths']['/tests/{testId}']['delete']['parameters'][1]['name']);
        $this->assertSame('query', $openApi['paths']['/tests/{testId}']['delete']['parameters'][1]['in']);

    }

    public function testMultiMethodRouteEmitsEveryOperation(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new class (['GET', 'POST'], '/v1/tests/:testId') extends Route {
            public function getMethods(): array
            {
                return [2 => 'GET', 4 => 'POST'];
            }
        })
            ->desc('Get or update test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getOrUpdateTest',
                description: 'Get or update test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('testId', '', new Text(256), 'Test ID.')
            ->param('name', null, new Nullable(new Text(256)), 'Test name.', true);

        $openApi = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $get = $openApi['paths']['/tests/{testId}']['get'];
        $post = $openApi['paths']['/tests/{testId}']['post'];

        $this->assertSame('testGetOrUpdateTest', $get['operationId']);
        $this->assertSame('testGetOrUpdateTestPost', $post['operationId']);
        $this->assertSame('path', $get['parameters'][0]['in']);
        $this->assertSame('query', $get['parameters'][1]['in']);
        $this->assertArrayNotHasKey('requestBody', $get);
        $this->assertSame('path', $post['parameters'][0]['in']);
        $this->assertCount(1, $post['parameters']);
        $this->assertArrayHasKey('name', $post['requestBody']['content']['application/json']['schema']['properties']);
    }

    public function testModelReferencesDoNotEmitItemsOnObjectProperties(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/team'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTeamTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_TEAM,
                    ),
                ],
            ));

        $models = [
            new Team(),
            new Preferences(),
            new ErrorModel(),
        ];

        $openApi = (new OpenAPI3(new Container(), [], [$route], $models, [], ['console' => 0], 'console'))->parse();

        $openApiPrefs = $openApi['components']['schemas']['team']['properties']['prefs'];

        $this->assertArrayNotHasKey('items', $openApiPrefs);
        $this->assertArrayNotHasKey('error', $openApi['components']['schemas']);
        $this->assertSame('object', $openApiPrefs['type']);
        $this->assertSame([['$ref' => '#/components/schemas/preferences']], $openApiPrefs['allOf']);

    }

    public function testModelPropertiesEmitTheirDefaults(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/team'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTeamTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_TEAM,
                    ),
                ],
            ));

        $models = [
            new Team(),
            new Preferences(),
            new ErrorModel(),
        ];

        $openApi = (new OpenAPI3(new Container(), [], [$route], $models, [], ['console' => 0], 'console'))->parse();
        $properties = $openApi['components']['schemas']['team']['properties'];

        $this->assertSame('', $properties['name']['default']);
        $this->assertSame(0, $properties['total']['default']);
        $this->assertArrayNotHasKey('default', $properties['prefs']);
    }

    public function testModelDefaultsMustMatchTheirSchema(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $routes = [
            (new Route('GET', '/v1/tests/message'))
                ->desc('Get message')
                ->label('sdk', new Method(
                    namespace: 'test',
                    group: null,
                    name: 'getMessageTest',
                    description: 'Get message.',
                    auth: [AuthType::ADMIN],
                    responses: [new SDKResponse(code: 200, model: Response::MODEL_MESSAGE)],
                )),
            (new Route('GET', '/v1/tests/topic'))
                ->desc('Get topic')
                ->label('sdk', new Method(
                    namespace: 'test',
                    group: null,
                    name: 'getTopicTest',
                    description: 'Get topic.',
                    auth: [AuthType::ADMIN],
                    responses: [new SDKResponse(code: 200, model: Response::MODEL_TOPIC)],
                )),
            (new Route('GET', '/v1/tests/installation'))
                ->desc('Get installation')
                ->label('sdk', new Method(
                    namespace: 'test',
                    group: null,
                    name: 'getInstallationTest',
                    description: 'Get installation.',
                    auth: [AuthType::ADMIN],
                    responses: [new SDKResponse(code: 200, model: Response::MODEL_INSTALLATION)],
                )),
            (new Route('GET', '/v1/tests/antivirus'))
                ->desc('Get antivirus')
                ->label('sdk', new Method(
                    namespace: 'test',
                    group: null,
                    name: 'getAntivirusTest',
                    description: 'Get antivirus.',
                    auth: [AuthType::ADMIN],
                    responses: [new SDKResponse(code: 200, model: Response::MODEL_HEALTH_ANTIVIRUS)],
                )),
        ];

        $models = [
            new Message(),
            new Topic(),
            new Installation(),
            new HealthAntivirus(),
            new ErrorModel(),
        ];

        $openApi = (new OpenAPI3(new Container(), [], $routes, $models, [], ['console' => 0], 'console'))->parse();
        $message = $openApi['components']['schemas']['message']['properties'];
        $antivirus = $openApi['components']['schemas']['healthAntivirus']['properties'];

        $this->assertSame(0, $message['deliveredTotal']['default']);
        $this->assertEquals(new \stdClass(), $message['data']['default']);
        $this->assertArrayNotHasKey('default', $message['topics'], 'An array property must not take a scalar default.');
        $this->assertSame(['users'], $openApi['components']['schemas']['topic']['properties']['subscribe']['default']);
        $this->assertArrayNotHasKey('default', $openApi['components']['schemas']['installation']['properties']['organization'], 'A default of the wrong type would be written into typed SDK models as is.');
        $this->assertArrayNotHasKey('default', $message['scheduledAt'], 'A time-dependent default would change the spec on every build.');
        $this->assertSame('', $antivirus['version']['default']);
        $this->assertArrayNotHasKey('default', $antivirus['status'], 'An enum property must not take a default outside the enum.');
    }

    /**
     * A route only matches when every path segment is present, so a path
     * parameter is always supplied no matter what the PHP param declares.
     * Marking one optional produced a Go SDK that does not compile
     * (`undefined: SessionId`) and a Python SDK that requested
     * `/account/sessions/None`.
     */
    public function testObjectModelReferencesWithoutExamplesOmitExample(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $parent = new class () extends ResponseModel {
            public function __construct()
            {
                $this->addRule('child', [
                    'type' => 'childWithoutExample',
                    'description' => 'Nested child.',
                    'default' => null,
                ]);
            }

            public function getName(): string
            {
                return 'Parent without example';
            }

            public function getType(): string
            {
                return 'parentWithoutExample';
            }
        };

        $child = new class () extends ResponseModel {
            public function getName(): string
            {
                return 'Child without example';
            }

            public function getType(): string
            {
                return 'childWithoutExample';
            }
        };

        $route = (new Route('GET', '/v1/tests/parent'))
            ->desc('Get parent')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getParent',
                description: 'Get parent.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: 'parentWithoutExample',
                    ),
                ],
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [$parent, $child], [], ['console' => 0], 'console'))->parse();
        $property = $openApi['components']['schemas']['parentWithoutExample']['properties']['child'];

        $this->assertSame('object', $property['type']);
        $this->assertArrayNotHasKey('example', $property);
    }

    public function testExplicitEmptyArrayExampleIsPreserved(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/error'))
            ->desc('Get error')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getError',
                description: 'Get error.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 500,
                        model: Response::MODEL_ERROR_DEV,
                    ),
                ],
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new ErrorDev()], [], ['console' => 0], 'console'))->parse();
        $trace = $openApi['components']['schemas']['errorDev']['properties']['trace'];

        $this->assertSame('array', $trace['type']);
        $this->assertSame([], $trace['example']);
    }

    public function testOptionalPathParameterIsEmittedAsRequired(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/:sessionId'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getPathTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(code: 200, model: Response::MODEL_NONE),
                ],
            ))
            ->param('sessionId', 'current', new Text(256), 'Session ID.', true)
            ->param('filter', '', new Text(256), 'Optional query filter.', true);

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new NoneModel()], [], ['console' => 0], 'console'))->parse();

        $parameters = [];
        foreach ($openApi['paths']['/tests/{sessionId}']['get']['parameters'] as $parameter) {
            $parameters[$parameter['name']] = $parameter;
        }

        $this->assertSame('path', $parameters['sessionId']['in']);
        $this->assertTrue($parameters['sessionId']['required']);

        // An optional query parameter is untouched — only the path is forced.
        $this->assertSame('query', $parameters['filter']['in']);
        $this->assertFalse($parameters['filter']['required']);
    }

    /**
     * The project usage handler writes the text embedding metrics as four
     * per-period lists plus four scalar totals. A typed SDK generated from a
     * schema that calls all eight a single metric object rejects every valid
     * response, so pin the emitted schema rather than the rule table.
     */
    public function testUsageProjectEmbeddingsTextSchema(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/usage'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getUsageTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_USAGE_PROJECT,
                    ),
                ],
            ));

        $models = [
            new UsageProject(),
            new Metric(),
            new ErrorModel(),
        ];

        $openApi = (new OpenAPI3(new Container(), [], [$route], $models, [], ['console' => 0], 'console'))->parse();

        $properties = $openApi['components']['schemas']['usageProject']['properties'];

        foreach (['embeddingsText', 'embeddingsTextTokens', 'embeddingsTextDuration', 'embeddingsTextErrors'] as $key) {
            $this->assertSame('array', $properties[$key]['type'], $key);
            $this->assertSame(['$ref' => '#/components/schemas/metric'], $properties[$key]['items'], $key);
            $this->assertArrayNotHasKey('allOf', $properties[$key], $key);
        }

        foreach (['embeddingsTextTotal', 'embeddingsTextTokensTotal', 'embeddingsTextDurationTotal', 'embeddingsTextErrorsTotal'] as $key) {
            $this->assertSame('integer', $properties[$key]['type'], $key);
            $this->assertArrayNotHasKey('allOf', $properties[$key], $key);
            $this->assertArrayNotHasKey('items', $properties[$key], $key);
        }
    }

    public function testJsonArrayModelExamplesUseArraySchemas(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/migration'))
            ->desc('Get migration')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getMigration',
                description: 'Get migration.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_MIGRATION,
                    ),
                ],
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new Migration()], [], ['console' => 0], 'console'))->parse();
        $resourceData = $openApi['components']['schemas']['migration']['properties']['resourceData'];

        $this->assertSame('array', $resourceData['type']);
        $this->assertSame(['type' => 'object'], $resourceData['items']);
        $this->assertSame([
            [
                'resource' => 'Database',
                'id' => 'public',
                'status' => 'SUCCESS',
                'message' => '',
            ],
        ], $resourceData['example']);
    }

    public function testArrayItemsSchemaInfersTypesFromJsonStringExamples(): void
    {
        $this->assertSame(
            [
                'type' => 'array',
                'items' => [
                    'type' => 'number',
                    'format' => 'double',
                ],
            ],
            $this->format->arrayItemsSchema('[[1,2],[3,4]]')
        );

        $this->assertSame(
            [
                'type' => 'object',
                'additionalProperties' => true,
            ],
            $this->format->arrayItemsSchema('[{"resource":"Database","id":"public"}]')
        );

        $this->assertSame(
            ['type' => 'string'],
            $this->format->arrayItemsSchema('["topt", "email"]')
        );

        $this->assertSame(
            ['type' => 'object'],
            $this->format->arrayItemsSchema('[SHARED_SECRET]')
        );
    }

    public function testMultiTypePropertiesWrapOneOfInAllOf(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/user'))
            ->desc('Get test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getUserTest',
                description: 'Get test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_USER,
                    ),
                ],
            ));

        $models = [
            new User(),
            new AlgoArgon2(),
            new AlgoScrypt(),
            new AlgoScryptModified(),
            new AlgoBcrypt(),
            new AlgoPhpass(),
            new AlgoSha(),
            new AlgoMd5(),
        ];

        $openApi = (new OpenAPI3(new Container(), [], [$route], $models, [], ['console' => 0], 'console'))->parse();

        $openApiHashOptions = $openApi['components']['schemas']['user']['properties']['hashOptions'];

        $this->assertSame('object', $openApiHashOptions['type']);
        $this->assertArrayNotHasKey('items', $openApiHashOptions);
        $this->assertArrayNotHasKey('oneOf', $openApiHashOptions);
        $this->assertCount(1, $openApiHashOptions['allOf']);
        $this->assertCount(7, $openApiHashOptions['allOf'][0]['oneOf']);
        $this->assertSame(['$ref' => '#/components/schemas/algoArgon2'], $openApiHashOptions['allOf'][0]['oneOf'][0]);

    }

    public function testArraySchemasEmitItems(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $requestRoute = (new Route('POST', '/v1/tests/spatial'))
            ->desc('Create spatial test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createSpatialTest',
                description: 'Create spatial test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('default', null, new Nullable(new Spatial(ColumnType::Linestring->value)), 'Default value.', true);

        $modelRoute = (new Route('GET', '/v1/tests/spatial-model'))
            ->desc('Get spatial test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getSpatialTest',
                description: 'Get spatial test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_ATTRIBUTE_LINE,
                    ),
                ],
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$requestRoute, $modelRoute], [new AttributeLine()], [], ['console' => 0], 'console'))->parse();

        $openApiRequestDefault = $openApi['paths']['/tests/spatial']['post']['requestBody']['content']['application/json']['schema']['properties']['default'];
        $openApiModelDefault = $openApi['components']['schemas']['attributeLine']['properties']['default'];

        foreach ([$openApiRequestDefault, $openApiModelDefault] as $default) {
            $this->assertSame('array', $default['type']);
            $this->assertSame('array', $default['items']['type']);
            $this->assertSame('number', $default['items']['items']['type']);
            $this->assertSame('double', $default['items']['items']['format']);
        }

        $this->assertSame([[1, 2], [3, 4], [5, 6]], $openApiRequestDefault['example']);
    }

    public function testPasswordFormatMarksOnlyExplicitPasswordFields(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_WEBHOOK,
                    ),
                ],
            ))
            ->param('password', '', new PasswordFormat(new Text(256)), 'Password.')
            ->param('nullablePassword', null, new Nullable(new PasswordFormat(new Text(256, 0))), 'Nullable password.', true)
            ->param('name', '', new Text(256), 'Name.');

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new Webhook()], [], ['console' => 0], 'console'))->parse();

        $openApiProperties = $openApi['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        $this->assertSame('password', $openApiProperties['password']['format']);
        $this->assertSame('password', $openApiProperties['password']['example']);
        $this->assertArrayNotHasKey('x-example', $openApiProperties['password']);
        $this->assertSame('password', $openApiProperties['nullablePassword']['format']);
        $this->assertTrue($openApiProperties['nullablePassword']['nullable']);
        $this->assertArrayNotHasKey('format', $openApiProperties['name']);

        $authPassword = $openApi['components']['schemas']['webhook']['properties']['authPassword'];
        $this->assertSame('password', $authPassword['format']);
        $this->assertSame('webhook-password', $authPassword['example']);
        $this->assertArrayNotHasKey('x-example', $authPassword);

        // Secrets the API returns are marked too, so clients can keep them out of their output.
        $secret = $openApi['components']['schemas']['webhook']['properties']['secret'];
        $this->assertSame('password', $secret['format']);
        $this->assertArrayNotHasKey('format', $openApi['components']['schemas']['webhook']['properties']['name']);
    }

    public function testHashParamsHaveValidHashExamples(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $validators = ['argon2' => new Argon2(), 'bcrypt' => new Bcrypt(), 'phpass' => new PHPass()];
        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_WEBHOOK,
                    ),
                ],
            ));
        foreach ($validators as $name => $validator) {
            $route->param($name, '', $validator, 'Hash.');
        }

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new Webhook()], [], ['console' => 0], 'console'))->parse();
        $properties = $openApi['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        foreach ($validators as $name => $validator) {
            $this->assertSame('password', $properties[$name]['format'], $name);
            $this->assertTrue($validator->isValid($properties[$name]['example']), $name);
        }
    }

    public function testNoContentMethodsOmitProducesMetadata(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('DELETE', '/v1/tests/:testId'))
            ->desc('Delete test')
            ->label('scope', 'tests.write')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'deleteTest',
                description: 'Delete test.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 204,
                        model: Response::MODEL_NONE,
                    ),
                ],
            ))
            ->param('testId', '', new Text(256), 'Test ID.');

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new NoneModel()], [], ['console' => 0], 'console'))->parse();

        $openApiMethod = $openApi['paths']['/tests/{testId}']['delete'];

        $this->assertArrayNotHasKey('content', $openApiMethod['responses']['204']);
        $this->assertArrayNotHasKey('produces', $openApiMethod['x-appwrite']);
    }

    public static function binaryResponseTypes(): \Iterator
    {
        yield 'PNG image' => [ContentType::IMAGE_PNG, 'image/png'];
        yield 'PDF document' => [ContentType::PDF, 'application/pdf'];
    }

    #[DataProvider('binaryResponseTypes')]
    public function testBinaryResponsesEmitResponseContent(ContentType $contentType, string $mediaType): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/file'))
            ->desc('Get test file')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTestFile',
                description: 'Get test file.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_NONE,
                    ),
                ],
                contentType: $contentType,
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new NoneModel()], [], ['console' => 0], 'console'))->parse();

        $openApiMethod = $openApi['paths']['/tests/file']['get'];

        $this->assertSame(
            [$mediaType => ['schema' => ['type' => 'string', 'format' => 'binary']]],
            $openApiMethod['responses']['200']['content']
        );
        $this->assertArrayNotHasKey('produces', $openApiMethod['x-appwrite']);
    }

    public function testEventStreamResponseEmitsItsModel(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/stream'))
            ->desc('Get test stream')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTestStream',
                description: 'Get test stream.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_HEALTH_STATUS,
                    ),
                ],
                contentType: ContentType::EVENT_STREAM,
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [new HealthStatus()], [], ['console' => 0], 'console'))->parse();

        $this->assertSame(
            ['text/event-stream' => ['schema' => ['$ref' => '#/components/schemas/healthStatus']]],
            $openApi['paths']['/tests/stream']['get']['responses']['200']['content']
        );
    }

    public function testAdditionalParametersAreIncludedInRequestBody(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests/graphql'))
            ->desc('GraphQL test endpoint')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'queryTest',
                description: 'GraphQL test endpoint.',
                auth: [AuthType::ADMIN],
                responses: [],
                additionalParameters: [
                    'query' => [
                        'default' => [],
                        'validator' => new JSON(),
                        'description' => 'The query or queries to execute.',
                        'optional' => false,
                    ],
                ],
            ));

        $openApi = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $openApiQuery = $openApi['paths']['/tests/graphql']['post']['requestBody']['content']['application/json']['schema']['properties']['query'];

        $this->assertSame('object', $openApiQuery['type']);
    }

    public function testJsonAndNullableModelRulesEmitExpectedSchemas(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/tests/provider'))
            ->desc('Get test provider')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'getTestProvider',
                description: 'Get test provider.',
                auth: [AuthType::ADMIN],
                responses: [
                    new SDKResponse(
                        code: 200,
                        model: Response::MODEL_PROVIDER,
                    ),
                ],
            ));

        $models = [
            new Provider(),
            new Presence(),
            new FrameworkAdapter(),
            new TemplateFramework(),
            new TemplateSite(),
            new TemplateVariable(),
            new UsageDataPoint(),
            new ErrorModel(),
        ];
        $routes = [$route];

        foreach ([
            Response::MODEL_PRESENCE,
            Response::MODEL_FRAMEWORK_ADAPTER,
            Response::MODEL_TEMPLATE_FRAMEWORK,
            Response::MODEL_TEMPLATE_SITE,
            Response::MODEL_USAGE_DATA_POINT,
        ] as $model) {
            $routes[] = (new Route('GET', '/v1/tests/' . $model))
                ->desc('Get test response model')
                ->label('sdk', new Method(
                    namespace: 'test',
                    group: null,
                    name: 'get' . \ucfirst($model),
                    description: 'Get test response model.',
                    auth: [AuthType::ADMIN],
                    responses: [
                        new SDKResponse(
                            code: 200,
                            model: $model,
                        ),
                    ],
                ));
        }

        $openApi = (new OpenAPI3(new Container(), [], $routes, $models, [], ['console' => 0], 'console'))->parse();

        $openApiOptions = $openApi['components']['schemas']['provider']['properties']['options'];

        $this->assertTrue($openApiOptions['additionalProperties']);
        $this->assertArrayNotHasKey('nullable', $openApiOptions);

        $openApiMetadata = $openApi['components']['schemas'][Response::MODEL_PRESENCE]['properties']['metadata'];

        $this->assertTrue($openApiMetadata['additionalProperties']);
        $this->assertTrue($openApiMetadata['nullable']);

        foreach ([
            Response::MODEL_FRAMEWORK_ADAPTER => 'fallbackFile',
            Response::MODEL_TEMPLATE_FRAMEWORK => 'fallbackFile',
            Response::MODEL_TEMPLATE_SITE => 'demoUrl',
            Response::MODEL_USAGE_DATA_POINT => 'time',
        ] as $model => $property) {
            $schema = $openApi['components']['schemas'][$model];

            $this->assertTrue($schema['properties'][$property]['nullable']);
            $this->assertNotContains($property, $schema['required']);
        }
    }

    public function testQueriesSubclassesEmitArrayOfStrings(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        // VcsRepositories extends Queries directly rather than Queries\Base, and a
        // deeper subclass proves arbitrary inheritance depth is normalised too.
        $deepSubclass = new class () extends VcsRepositories {};

        $route = (new Route('GET', '/v1/tests/queries'))
            ->desc('List tests')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'listTests',
                description: 'List tests.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('queries', [], new Base([new Limit(), new Offset()]), 'Queries.', true)
            ->param('repositoryQueries', [], new VcsRepositories(), 'Repository queries.', true)
            ->param('deepQueries', [], $deepSubclass, 'Deeply nested queries.', true);

        $openApi = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();

        $parameters = $openApi['paths']['/tests/queries']['get']['parameters'];
        $schemas = \array_column($parameters, 'schema', 'name');

        $this->assertCount(3, $schemas);

        foreach (['queries', 'repositoryQueries', 'deepQueries'] as $name) {
            $this->assertSame('array', $schemas[$name]['type'], "{$name} must serialise as an array");
            $this->assertSame(['type' => 'string'], $schemas[$name]['items'], "{$name} must hold query strings");
        }
    }

    public function testZeroIsKeptAsADeclaredExample(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('min', 0, new Range(0, 100), 'Minimum.', example: '0')
            ->param('label', '', new Text(64), 'Label.', example: '0');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        // "0" is falsy, so a truthiness check silently discards it and falls back
        // to the validator default -- Range::getMin() here, and a <LABEL>
        // placeholder for the string.
        $this->assertSame(0, $properties['min']['example']);
        $this->assertSame('0', $properties['label']['example']);
    }

    public function testValidatorsWithoutAnExampleFallBackToOne(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/tests'))
            ->desc('Create test')
            ->label('sdk', new Method(
                namespace: 'test',
                group: null,
                name: 'createTest',
                description: 'Create test.',
                auth: [AuthType::ADMIN],
                responses: [],
            ))
            ->param('key', '', new Key(), 'Column key.')
            ->param('newKey', '', new Nullable(new Key()), 'New column key.', true)
            ->param('domain', '', new Domain(), 'Domain name.')
            ->param('background', '', new HexColor(), 'Background colour.');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $properties = $spec['paths']['/tests']['post']['requestBody']['content']['application/json']['schema']['properties'];

        // Without a case of their own these validators fell through to the
        // default arm, which leaves no example at all and renders as an empty
        // literal in every generated SDK example.
        $this->assertSame('<KEY>', $properties['key']['example']);
        $this->assertSame('<NEW_KEY>', $properties['newKey']['example']);
        $this->assertSame('example.com', $properties['domain']['example']);
        $this->assertSame('FFFFFF', $properties['background']['example']);
    }

    public function testExplicitMethodParametersAreTheSdkMethodList(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = $this->createDocumentsRoute(
            createDocument: [
                new Parameter('databaseId', optional: false),
                new Parameter('collectionId', optional: false),
                new Parameter('documentId', optional: false),
                new Parameter('data', optional: false),
                new Parameter('permissions', optional: true),
                new Parameter('transactionId', optional: true),
            ],
            createDocuments: [
                new Parameter('databaseId', optional: false),
                new Parameter('collectionId', optional: false),
                new Parameter('documents', optional: false),
                new Parameter('transactionId', optional: true),
            ],
        );

        $methods = $this->sdkMethods((new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse());

        $this->assertContains('transactionId', $methods['createDocument']);
        $this->assertContains('transactionId', $methods['createDocuments']);
    }

    public function testOmittedMethodParametersAreDroppedFromTheSdkMethodList(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = $this->createDocumentsRoute(
            createDocument: [
                new Parameter('databaseId', optional: false),
                new Parameter('collectionId', optional: false),
                new Parameter('documentId', optional: false),
                new Parameter('data', optional: false),
                new Parameter('permissions', optional: true),
            ],
            createDocuments: [
                new Parameter('databaseId', optional: false),
                new Parameter('collectionId', optional: false),
                new Parameter('documents', optional: false),
            ],
        );

        $methods = $this->sdkMethods((new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse());

        $this->assertNotContains('transactionId', $methods['createDocument']);
        $this->assertNotContains('transactionId', $methods['createDocuments']);
    }

    public function testCanonicalDocumentKeysExampleAuthByPlatform(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/account'))
            ->desc('Get account')
            ->label('scope', 'account')
            ->label('sdk', new Method(
                namespace: 'account',
                group: null,
                name: 'get',
                description: 'Get account.',
                auth: [AuthType::SESSION, AuthType::KEY, AuthType::ADMIN],
                responses: [],
            ));

        $keys = $this->platformKeys();
        $authCounts = ['client' => 1, 'server' => 2, 'console' => 1];

        $canonical = (new OpenAPI3(new Container(), [], [$route], [], $keys, $authCounts, null))->parse();
        $server = (new OpenAPI3(new Container(), [], [$route], [], $keys, $authCounts, 'server'))->parse();

        $operation = $canonical['paths']['/account']['get'];
        $this->assertSame(['client', 'server', 'console'], $operation['x-appwrite']['platforms']);
        $this->assertSame([
            'client' => ['Project' => []],
            'server' => ['Project' => [], 'Session' => []],
            'console' => ['Project' => []],
        ], $operation['x-appwrite']['auth']);
        $this->assertSame([['Project' => [], 'Session' => [], 'Key' => []]], $operation['security']);

        $this->assertSame(['Project' => [], 'Session' => []], $server['paths']['/account']['get']['x-appwrite']['auth']);
        $this->assertSame([['Project' => [], 'Session' => [], 'Key' => []]], $server['paths']['/account']['get']['security']);

        $this->assertSame(['Project', 'Session', 'Key'], \array_keys($canonical['components']['securitySchemes']));
        $this->assertSame(['client', 'server', 'console'], $canonical['components']['securitySchemes']['Project']['x-appwrite']['platforms']);
        $this->assertSame(['server'], $canonical['components']['securitySchemes']['Key']['x-appwrite']['platforms']);
        $this->assertSame(['Project', 'Key', 'Session'], \array_keys($server['components']['securitySchemes']));
        $this->assertSame(['server'], $server['components']['securitySchemes']['Key']['x-appwrite']['platforms']);
    }

    public function testPathBoundProjectBecomesOperationConfig(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/oauth2/:project_id/approve'))
            ->desc('Approve OAuth2')
            ->label('scope', 'oauth2.write')
            ->label('sdk', new Method(
                namespace: 'oauth2',
                group: null,
                name: 'approve',
                description: 'Approve.',
                auth: [AuthType::SESSION],
                responses: [],
                locationAuth: ['ProjectPath'],
            ))
            ->param('project_id', '', new Text(256), 'Project ID.');

        $getKeys = new \ReflectionMethod(Specs::class, 'getKeys');
        $keys = $getKeys->invoke((new \ReflectionClass(Specs::class))->newInstanceWithoutConstructor());

        $spec = (new OpenAPI3(new Container(), [], [$route], [], $keys, ['client' => 1, 'server' => 2, 'console' => 1], 'client'))->parse();
        $operation = $spec['paths']['/oauth2/{project_id}/approve']['post'];

        $this->assertSame(['project_id' => 'project'], $operation['x-appwrite']['config']);
        $this->assertSame([['Session' => []]], $operation['security']);
        $this->assertSame(['Project' => []], $operation['x-appwrite']['auth']);
        $this->assertArrayNotHasKey('ProjectPath', $spec['components']['securitySchemes']);
    }

    public function testLocationAuthUsesSecurityAlternatives(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('GET', '/v1/avatars/browser'))
            ->desc('Get browser')
            ->label('scope', 'public')
            ->label('sdk', new Method(
                namespace: 'avatars',
                group: null,
                name: 'getBrowser',
                description: 'Get browser.',
                auth: [AuthType::SESSION, AuthType::KEY, AuthType::ADMIN],
                responses: [],
                type: MethodType::LOCATION,
                locationAuth: ['Project', 'ImpersonateUserId'],
            ));

        $keys = $this->platformKeys();
        foreach ($keys as &$schemes) {
            $schemes['ImpersonateUserId'] = [
                'type' => 'apiKey',
                'name' => 'X-Appwrite-Impersonate-User-Id',
                'in' => 'header',
            ];
        }
        unset($schemes);
        $authCounts = ['client' => 1, 'server' => 2, 'console' => 1];

        foreach ([null, 'client', 'server', 'console'] as $platform) {
            $spec = (new OpenAPI3(new Container(), [], [$route], [], $keys, $authCounts, $platform))->parse();
            $operation = $spec['paths']['/avatars/browser']['get'];
            $required = ['Project' => []];
            if ($platform !== 'console') {
                $required['Session'] = [];
            }
            if ($platform === null || $platform === 'server') {
                $required['Key'] = [];
            }
            $this->assertSame([$required, [...$required, 'ImpersonateUserId' => []]], $operation['security']);
            $auth = $platform === null ? $operation['x-appwrite']['auth']['server'] : $operation['x-appwrite']['auth'];
            $this->assertArrayHasKey('ImpersonateUserId', $auth);
            $this->assertArrayNotHasKey('optional', $spec['components']['securitySchemes']['ImpersonateUserId']['x-appwrite']);
        }
    }

    public function testCanonicalDocumentListsEveryAliasVariant(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('PATCH', '/v1/presences/:presenceId'))
            ->desc('Update presence')
            ->label('scope', 'presence')
            ->label('sdk', [
                new Method(
                    namespace: 'presences',
                    group: null,
                    name: 'update',
                    description: 'Update presence.',
                    auth: [AuthType::SESSION],
                    responses: [],
                    parameters: [new Parameter('presenceId', optional: false)],
                ),
                new Method(
                    namespace: 'presences',
                    group: null,
                    name: 'update',
                    description: 'Update presence for a user.',
                    auth: [AuthType::KEY],
                    responses: [],
                    parameters: [new Parameter('presenceId', optional: false), new Parameter('userId', optional: false)],
                    summary: 'Update presence for a user',
                ),
            ])
            ->param('presenceId', '', new Text(256), 'Presence ID.')
            ->param('userId', '', new Text(256), 'User ID.', true);

        $keys = $this->platformKeys();
        $authCounts = ['client' => 1, 'server' => 2, 'console' => 1];

        $canonical = (new OpenAPI3(new Container(), [], [$route], [], $keys, $authCounts, null))->parse()['paths']['/presences/{presenceId}']['patch'];
        $client = (new OpenAPI3(new Container(), [], [$route], [], $keys, $authCounts, 'client'))->parse()['paths']['/presences/{presenceId}']['patch'];

        $this->assertSame(['client', 'server'], $canonical['x-appwrite']['platforms']);
        $this->assertCount(2, $canonical['x-appwrite']['methods']);
        $this->assertSame(['client'], $canonical['x-appwrite']['methods'][0]['platforms']);
        $this->assertSame(['client' => ['Project' => []]], $canonical['x-appwrite']['methods'][0]['auth']);
        $this->assertSame(['presenceId'], $canonical['x-appwrite']['methods'][0]['required']);
        $this->assertSame(['server'], $canonical['x-appwrite']['methods'][1]['platforms']);
        $this->assertSame(['server' => ['Project' => [], 'Key' => []]], $canonical['x-appwrite']['methods'][1]['auth']);
        $this->assertSame(['presenceId', 'userId'], $canonical['x-appwrite']['methods'][1]['required']);
        $this->assertSame('', $canonical['x-appwrite']['methods'][0]['summary']);
        $this->assertSame('Update presence for a user', $canonical['x-appwrite']['methods'][1]['summary']);

        $this->assertCount(1, $client['x-appwrite']['methods']);
        $this->assertSame(['Project' => []], $client['x-appwrite']['methods'][0]['auth']);
    }

    /**
     * @return array<string, array<string, array<string, mixed>>>
     */
    private function platformKeys(): array
    {
        $project = ['type' => 'apiKey', 'name' => 'X-Appwrite-Project', 'in' => 'header'];
        $session = ['type' => 'apiKey', 'name' => 'X-Appwrite-Session', 'in' => 'header'];
        $key = ['type' => 'apiKey', 'name' => 'X-Appwrite-Key', 'in' => 'header'];

        return [
            'client' => ['Project' => $project, 'Session' => $session],
            'server' => ['Project' => $project, 'Key' => $key, 'Session' => $session],
            'console' => ['Project' => $project],
        ];
    }

    /**
     * @param list<Parameter> $createDocument
     * @param list<Parameter> $createDocuments
     */
    private function createDocumentsRoute(array $createDocument, array $createDocuments): Route
    {
        return (new Route('POST', '/v1/documentsdb/:databaseId/collections/:collectionId/documents'))
            ->desc('Create document')
            ->label('sdk', [
                new Method(
                    namespace: 'documentsDB',
                    group: 'documents',
                    name: 'createDocument',
                    description: 'Create document.',
                    auth: [AuthType::ADMIN],
                    responses: [],
                    parameters: $createDocument,
                ),
                new Method(
                    namespace: 'documentsDB',
                    group: 'documents',
                    name: 'createDocuments',
                    description: 'Create documents.',
                    auth: [AuthType::ADMIN],
                    responses: [],
                    parameters: $createDocuments,
                ),
            ])
            ->param('databaseId', '', new Text(256), 'Database ID.')
            ->param('collectionId', '', new Text(256), 'Collection ID.')
            ->param('documentId', '', new Text(256), 'Document ID.', true)
            ->param('data', [], new JSON(), 'Document data.', true)
            ->param('permissions', null, new Nullable(new Text(256)), 'Permissions.', true)
            ->param('documents', [], new JSON(), 'Documents.', true)
            ->param('transactionId', null, new Nullable(new Text(256)), 'Transaction ID.', true);
    }

    /**
     * @return array<string, list<string>>
     */
    private function sdkMethods(array $openApi): array
    {
        $path = '/documentsdb/{databaseId}/collections/{collectionId}/documents';
        $this->assertArrayHasKey($path, $openApi['paths']);

        $methods = [];
        foreach ($openApi['paths'][$path]['post']['x-appwrite']['methods'] as $method) {
            $methods[$method['name']] = $method['parameters'];
        }

        $this->assertArrayHasKey('createDocument', $methods);
        $this->assertArrayHasKey('createDocuments', $methods);

        return $methods;
    }

    public function testOpenApiDeclaresChunkedUploadComponentParameters(): void
    {
        $spec = (new OpenAPI3(new Container(), [], [], [], [], ['console' => 0], 'console'))->parse();

        $this->assertArrayHasKey('parameters', $spec['components']);
        $parameters = $spec['components']['parameters'];

        $this->assertArrayHasKey('ContentRange', $parameters);
        $this->assertSame([
            'name' => 'Content-Range',
            'in' => 'header',
            'required' => false,
            'description' => 'Byte range of this chunk, as `bytes {start}-{end}/{total}`. Sent on every request when a file is uploaded in chunks.',
            'schema' => [
                'type' => 'string',
                'pattern' => '^bytes \d+-\d+/\d+$',
                'example' => 'bytes 0-5242879/12582912',
            ],
        ], $parameters['ContentRange']);

        $this->assertArrayHasKey('UploadId', $parameters);
        $this->assertSame([
            'name' => 'X-Appwrite-ID',
            'in' => 'header',
            'required' => false,
            'description' => 'ID returned by the first chunk. Sent on every later chunk of the same upload.',
            'schema' => [
                'type' => 'string',
                'example' => '<UPLOAD_ID>',
            ],
        ], $parameters['UploadId']);
    }

    public function testChunkedUploadRouteDeclaresContentRangeAndUploadIdHeaderReferences(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('POST', '/v1/storage/buckets/:bucketId/files'))
            ->desc('Create file')
            ->label('sdk', new Method(
                namespace: 'storage',
                group: 'files',
                name: 'createFile',
                description: 'Create file.',
                auth: [AuthType::ADMIN],
                responses: [],
                type: MethodType::UPLOAD,
                requestType: ContentType::MULTIPART,
                chunked: true,
            ))
            ->param('bucketId', '', new Text(256), 'Storage bucket unique ID.')
            ->param('fileId', '', new Text(256), 'File ID.')
            ->param('file', [], new Text(256), 'Binary file.');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $operation = $spec['paths']['/storage/buckets/{bucketId}/files']['post'];

        $this->assertArrayHasKey('parameters', $operation);
        $this->assertCount(3, $operation['parameters']);

        $this->assertSame('bucketId', $operation['parameters'][0]['name']);
        $this->assertSame('path', $operation['parameters'][0]['in']);

        $this->assertSame(['$ref' => '#/components/parameters/ContentRange'], $operation['parameters'][1]);
        $this->assertSame(['$ref' => '#/components/parameters/UploadId'], $operation['parameters'][2]);
    }

    public function testNonChunkedUploadRouteOmitsChunkedUploadHeaders(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $route = (new Route('PUT', '/v1/avatars/photo'))
            ->desc('Update photo')
            ->label('sdk', new Method(
                namespace: 'avatars',
                group: null,
                name: 'updatePhoto',
                description: 'Update photo.',
                auth: [AuthType::ADMIN],
                responses: [],
                type: MethodType::UPLOAD,
                requestType: ContentType::MULTIPART,
            ))
            ->param('file', [], new Text(256), 'Binary image file.');

        $spec = (new OpenAPI3(new Container(), [], [$route], [], [], ['console' => 0], 'console'))->parse();
        $operation = $spec['paths']['/avatars/photo']['put'];

        $this->assertArrayNotHasKey('parameters', $operation);
    }

    public function testMethodChunkedDefaultsToFalse(): void
    {
        Method::$processed = [];
        Method::$errors = [];

        $method = new Method(
            namespace: 'storage',
            group: 'files',
            name: 'createFileDefault',
            description: 'Create file default.',
            auth: [AuthType::ADMIN],
            responses: [],
        );
        $this->assertFalse($method->isChunked());

        $chunkedMethod = new Method(
            namespace: 'storage',
            group: 'files',
            name: 'createFileChunked',
            description: 'Create file chunked.',
            auth: [AuthType::ADMIN],
            responses: [],
            chunked: true,
        );
        $this->assertTrue($chunkedMethod->isChunked());
    }
}
