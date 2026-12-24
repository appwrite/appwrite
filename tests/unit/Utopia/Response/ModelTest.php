<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Response;

use Appwrite\Utopia\Response\Model;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class ModelTest extends TestCase
{
    private string $directory;

    protected function setUp(): void
    {
        $this->directory = \sys_get_temp_dir() . '/models-' . \bin2hex(\random_bytes(8));
        \mkdir($this->directory);
    }

    protected function tearDown(): void
    {
        \array_map(\unlink(...), \glob($this->directory . '/*.json') ?: []);
        \rmdir($this->directory);
    }

    public function testChildSchemaInheritsAndOverridesParentRules(): void
    {
        $this->load('bases.json', <<<'JSON'
            {
                "$defs": {
                    "testBase": {
                        "title": "Base",
                        "type": "object",
                        "properties": {
                            "$id": {"type": "string", "description": "Base ID."},
                            "enabled": {"type": "boolean", "description": "Base flag.", "default": false},
                            "kind": {"const": "base"},
                            "region": {"enum": ["fra", "nyc"]}
                        },
                        "required": ["$id", "enabled"]
                    }
                }
            }
            JSON);
        $this->load('children.json', <<<'JSON'
            {
                "$defs": {
                    "testChild": {
                        "title": "Child",
                        "type": "object",
                        "allOf": [{"$ref": "bases.json#/$defs/testBase"}],
                        "properties": {
                            "enabled": {"type": ["boolean", "null"], "description": "Child flag.", "default": true},
                            "secret": {"type": "string", "description": "Child secret."},
                            "kind": {"const": "child"}
                        },
                        "required": ["secret"]
                    }
                }
            }
            JSON);

        $model = new Model('testChild');
        $rules = $model->getRules();

        $this->assertSame('testChild', $model->getType());
        $this->assertSame('Child', $model->getName());
        $this->assertSame(['$id', 'enabled', 'secret'], \array_keys($rules));
        $this->assertSame('Base ID.', $rules['$id']['description']);
        $this->assertSame('Child flag.', $rules['enabled']['description']);
        $this->assertTrue($rules['enabled']['default']);
        $this->assertSame(['$id', 'secret'], $model->getRequired());
        $this->assertSame(['kind' => 'child', 'region' => ['fra', 'nyc']], $model->conditions);
        $this->assertArrayNotHasKey('testBase', Model::allSchemas());
    }

    #[DataProvider('provideTypes')]
    public function testPropertyBecomesRule(string $property, array $expected): void
    {
        $this->load('types.json', '{"$defs": {"testTypes": {"title": "Types", "type": "object", "properties": {"value": ' . $property . '}}}}');

        $rule = (new Model('testTypes'))->getRules()['value'];

        foreach ($expected as $option => $value) {
            $this->assertSame($value, $rule[$option], $option);
        }
    }

    public static function provideTypes(): \Iterator
    {
        yield 'number' => ['{"type": "number"}', ['type' => Model::TYPE_FLOAT, 'array' => false]];
        yield 'object' => ['{"type": "object"}', ['type' => Model::TYPE_JSON]];
        yield 'nullable' => ['{"type": ["integer", "null"], "format": "int64"}', ['type' => Model::TYPE_INTEGER, 'format' => 'int64']];
        yield 'datetime' => ['{"type": "string", "format": "date-time"}', ['type' => Model::TYPE_DATETIME]];
        yield 'id' => ['{"type": "string", "format": "id"}', ['type' => Model::TYPE_ID]];
        yield 'untyped list' => ['{"type": "array"}', ['type' => Model::TYPE_ARRAY, 'array' => false]];
        yield 'typed list' => ['{"type": "array", "items": {"type": "string"}}', ['type' => Model::TYPE_STRING, 'array' => true]];
        yield 'enum' => [
            '{"type": ["string", "null"], "enum": ["a", "b", null], "title": "Letter"}',
            ['type' => Model::TYPE_ENUM, 'enum' => ['a', 'b'], 'enumSDKName' => 'Letter'],
        ];
        yield 'model' => ['{"$ref": "platform.json#/$defs/target"}', ['type' => 'target']];
        yield 'null first' => ['{"type": ["null", "object"]}', ['type' => Model::TYPE_JSON]];
        yield 'nullable model' => ['{"anyOf": [{"$ref": "#/$defs/target"}, {"type": "null"}]}', ['type' => 'target']];
        yield 'nullable union' => ['{"oneOf": [{"$ref": "#/$defs/a"}, {"$ref": "#/$defs/b"}, {"type": "null"}]}', ['type' => ['a', 'b']]];
        yield 'models' => [
            '{"type": "array", "items": {"anyOf": [{"$ref": "#/$defs/a"}, {"$ref": "#/$defs/b"}]}}',
            ['type' => ['a', 'b'], 'array' => true],
        ];
        yield 'extensions' => [
            '{"type": "string", "readOnly": true, "x-appwrite": {"sensitive": true, "credential": true, "hidden": true}}',
            ['readOnly' => true, 'sensitive' => true, 'credential' => true, 'hidden' => true],
        ];
    }

    public function testEmptyObjectsAndListsKeepTheirJsonShape(): void
    {
        $this->load('shapes.json', <<<'JSON'
            {
                "$defs": {
                    "testShapes": {
                        "title": "Shapes",
                        "type": "object",
                        "properties": {
                            "object": {"type": "object", "default": {}, "examples": [{}]},
                            "list": {"type": "array", "items": {"type": "string"}, "default": [], "examples": [[]]},
                            "map": {"type": ["object", "null"], "default": null, "examples": [{"key": "value"}]},
                            "nested": {"type": "object", "default": {"metadata": {}}, "examples": [[{}]]}
                        }
                    }
                }
            }
            JSON);

        $rules = (new Model('testShapes'))->getRules();

        $this->assertEquals(new \stdClass(), $rules['object']['default']);
        $this->assertEquals(new \stdClass(), $rules['object']['example']);
        $this->assertSame([], $rules['list']['default']);
        $this->assertSame([], $rules['list']['example']);
        $this->assertNull($rules['map']['default']);
        $this->assertSame(['key' => 'value'], $rules['map']['example']);
        $this->assertEquals(['metadata' => new \stdClass()], $rules['nested']['default']);
        $this->assertEquals([new \stdClass()], $rules['nested']['example']);
    }

    public function testDefaultNowResolvesWhenTheModelIsBuilt(): void
    {
        $this->load('now.json', <<<'JSON'
            {
                "$defs": {
                    "testNow": {
                        "title": "Now",
                        "type": "object",
                        "properties": {
                            "scheduledAt": {"type": "string", "format": "date-time", "x-appwrite": {"defaultNow": true}}
                        }
                    }
                }
            }
            JSON);

        $before = \time();
        $rule = (new Model('testNow'))->getRules()['scheduledAt'];

        $this->assertArrayNotHasKey('defaultNow', $rule);
        $this->assertEqualsWithDelta($before, (new \DateTime($rule['default']))->getTimestamp(), 5);
    }

    /**
     * The loader reads only a reference's last segment, and a rule that is not required renders as
     * null, so neither mistake would show up at runtime.
     */
    public function testShippedSchemasDescribeTheResponse(): void
    {
        $files = [];
        foreach (\glob(__DIR__ . '/../../../../app/config/models/*.json') ?: [] as $path) {
            $files[\basename($path)] = \json_decode((string) \file_get_contents($path), true, 512, JSON_THROW_ON_ERROR)['$defs'];
        }

        $broken = [];
        $types = [];
        foreach ($files as $file => $schemas) {
            foreach ($schemas as $type => $schema) {
                $types[] = $type;
                \array_walk_recursive($schema, function (mixed $value, int|string $key) use ($files, $file, $type, &$broken): void {
                    if ($key !== '$ref') {
                        return;
                    }
                    [$target, $name] = \explode('#/$defs/', $value);
                    if (!isset($files[$target ?: $file][$name])) {
                        $broken[] = "{$type}: {$value}";
                    }
                });

                foreach ($schema['properties'] ?? [] as $key => $property) {
                    $isRule = isset($property['type']) || isset($property['$ref']) || isset($property['oneOf']) || isset($property['anyOf']);
                    $nullable = \in_array('null', (array) ($property['type'] ?? []), true)
                        || \in_array(['type' => 'null'], $property['oneOf'] ?? $property['anyOf'] ?? [], true);
                    if ($isRule && !$nullable && !\in_array($key, $schema['required'] ?? [], true)) {
                        $broken[] = "{$type}.{$key} is optional but not nullable";
                    }
                }
            }
        }

        $this->assertNotEmpty($types);
        $this->assertSame([], $broken);
        $this->assertSame(\array_unique($types), $types);
    }

    private function load(string $file, string $json): void
    {
        \file_put_contents($this->directory . '/' . $file, $json);
        Model::loadDirectory($this->directory);
    }
}
