<?php

namespace Appwrite\Utopia\Response\Model;

use Appwrite\Utopia\Response\Model;
use Utopia\Database\DateTime;

class SchemaModel extends Model
{
    private const DEFAULT_FILES = [
        'models.json',
        'attributes.json',
        'columns.json',
        'policies.json',
        'oauth2.json',
    ];

    /**
     * @var array<string, array<string, mixed>>|null
     */
    private static ?array $schemas = null;

    protected string $type;

    protected string $name;

    public function __construct(string $type)
    {
        $schema = self::resolve($type);

        $this->type = $type;
        $this->name = $schema['name'];
        $this->public = $schema['public'] ?? true;
        $this->any = $schema['any'] ?? false;
        $this->none = $schema['none'] ?? false;
        $this->conditions = $schema['conditions'] ?? [];

        foreach ($schema['rules'] ?? [] as $key => $rule) {
            if ($rule['defaultNow'] ?? false) {
                unset($rule['defaultNow']);
                $rule['default'] = DateTime::now();
            }

            $this->addRule($key, $rule);
        }
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getType(): string
    {
        return $this->type;
    }

    /**
     * @return array<string, array<string, mixed>>
     */
    public static function allSchemas(): array
    {
        if (self::$schemas !== null) {
            return self::$schemas;
        }

        self::$schemas = [];
        $baseDir = __DIR__ . '/../../../../../app/config/models/';
        foreach (self::DEFAULT_FILES as $file) {
            self::loadFile($baseDir . $file);
        }

        return self::$schemas;
    }

    public static function loadFile(string $path): void
    {
        if (self::$schemas === null) {
            self::allSchemas();
        }

        /** @var \stdClass $raw */
        $raw = \json_decode((string) \file_get_contents($path), false, 512, JSON_THROW_ON_ERROR);
        foreach (\get_object_vars($raw) as $type => $def) {
            /** @var array<string, mixed> $entry */
            $entry = \json_decode(\json_encode($def, JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), true, 512, JSON_THROW_ON_ERROR);
            if ($def instanceof \stdClass && isset($def->rules) && $def->rules instanceof \stdClass) {
                foreach (\get_object_vars($def->rules) as $key => $rule) {
                    if ($rule instanceof \stdClass) {
                        foreach (['default', 'example'] as $field) {
                            if (\property_exists($rule, $field) && $rule->{$field} instanceof \stdClass && (array) $rule->{$field} === []) {
                                $entry['rules'][$key][$field] = new \stdClass();
                            }
                        }
                    }
                }
            }

            self::$schemas[$type] = $entry;
        }
    }

    /**
     * @return array<string, mixed>
     */
    private static function resolve(string $type): array
    {
        $schemas = self::allSchemas();
        $schema = $schemas[$type];

        if (isset($schema['extends'])) {
            $parent = self::resolve($schema['extends']);
            $schema['rules'] = \array_merge($parent['rules'] ?? [], $schema['rules'] ?? []);
            $schema['conditions'] = \array_merge($parent['conditions'] ?? [], $schema['conditions'] ?? []);
        }

        return $schema;
    }
}
