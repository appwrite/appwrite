<?php

declare(strict_types=1);

namespace Tests\Unit\Utopia\Response;

use Appwrite\Utopia\Response\Model;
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
                "testBase": {
                    "name": "Base",
                    "conditions": {"kind": "base", "region": "fra"},
                    "rules": {
                        "$id": {"type": "string", "description": "Base ID."},
                        "enabled": {"type": "boolean", "description": "Base flag.", "default": false}
                    }
                }
            }
            JSON);
        $this->load('children.json', <<<'JSON'
            {
                "testChild": {
                    "name": "Child",
                    "extends": "testBase",
                    "conditions": {"kind": "child"},
                    "rules": {
                        "enabled": {"type": "boolean", "description": "Child flag.", "default": true, "required": false},
                        "secret": {"type": "string", "description": "Child secret."}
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
        $this->assertSame(['kind' => 'child', 'region' => 'fra'], $model->conditions);
        $this->assertArrayNotHasKey('testBase', Model::allSchemas());
    }

    public function testEmptyObjectsAndListsKeepTheirJsonShape(): void
    {
        $this->load('shapes.json', <<<'JSON'
            {
                "testShapes": {
                    "name": "Shapes",
                    "rules": {
                        "object": {"type": "json", "default": {}, "example": {}},
                        "list": {"type": "string", "array": true, "default": [], "example": []},
                        "map": {"type": "json", "default": null, "example": {"key": "value"}},
                        "nested": {"type": "json", "default": {"metadata": {}}, "example": [{}]}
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
                "testNow": {
                    "name": "Now",
                    "rules": {
                        "scheduledAt": {"type": "datetime", "defaultNow": true}
                    }
                }
            }
            JSON);

        $before = \time();
        $rule = (new Model('testNow'))->getRules()['scheduledAt'];

        $this->assertArrayNotHasKey('defaultNow', $rule);
        $this->assertEqualsWithDelta($before, (new \DateTime($rule['default']))->getTimestamp(), 5);
    }

    private function load(string $file, string $json): void
    {
        \file_put_contents($this->directory . '/' . $file, $json);
        Model::loadDirectory($this->directory);
    }
}
