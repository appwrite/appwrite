<?php

namespace Appwrite\Utopia\Response;

use Utopia\Database\DateTime;
use Utopia\Database\Document;

class Model
{
    public const TYPE_STRING = 'string';
    public const TYPE_INTEGER = 'integer';
    public const TYPE_FLOAT = 'double';
    public const TYPE_BOOLEAN = 'boolean';
    public const TYPE_JSON = 'json';
    public const TYPE_DATETIME = 'datetime';
    public const TYPE_DATETIME_EXAMPLE = '2020-10-15T06:38:00.000+00:00';
    public const TYPE_RELATIONSHIP = 'relationship';
    public const TYPE_ARRAY = 'array';
    public const TYPE_ENUM = 'enum';
    public const TYPE_ID = 'id';

    /**
     * JSON Schema types and formats whose rule type has another name.
     */
    private const array TYPES = [
        'number' => self::TYPE_FLOAT,
        'object' => self::TYPE_JSON,
    ];

    private const array FORMATS = [
        'date-time' => self::TYPE_DATETIME,
        'id' => self::TYPE_ID,
    ];

    /**
     * JSON Schema keywords copied to a rule option. JSON Schema has no keyword for what `x-` describes.
     */
    private const array KEYWORDS = [
        'description' => 'description',
        'default' => 'default',
        'readOnly' => 'readOnly',
        'x-credential' => 'credential',
        'x-default-now' => 'defaultNow',
        'x-filters' => 'filters',
        'x-hidden' => 'hidden',
        'x-omit-when-null' => 'omitWhenNull',
        'x-sensitive' => 'sensitive',
    ];

    /**
     * @var array<string, array<string, mixed>>|null
     */
    private static ?array $schemas = null;

    /**
     * @var array<string, array<string, mixed>>
     */
    private static array $bases = [];

    protected string $type = '';

    protected string $name = '';

    /**
     * @var bool
     */
    protected bool $none = false;

    /**
     * @var bool
     */
    protected bool $any = false;

    /**
     * @var bool
     */
    protected bool $public = true;

    /**
     * @var array
     */
    protected array $rules = [];

    /**
     * @var array
     */
    public array $conditions = [];

    public function __construct(?string $type = null)
    {
        if ($type === null) {
            return;
        }

        $schema = self::resolve($type);

        $this->type = $type;
        $this->name = $schema['name'];
        $this->public = $schema['public'];
        $this->any = $schema['any'];
        $this->none = $schema['none'];
        $this->conditions = $schema['conditions'];

        $this->applyRules($schema['rules']);
    }

    /**
     * Filter Document Structure
     * @param Document $document Document to apply filter on
     *
     * @return Document
     */
    public function filter(Document $document): Document
    {
        return $document;
    }

    /**
     * Whether a document of a union rule is rendered with this model.
     * A model without conditions never matches.
     */
    public function matches(Document $document): bool
    {
        if ($this->conditions === []) {
            return false;
        }

        foreach ($this->conditions as $attribute => $expected) {
            $actual = $document->getAttribute($attribute);
            if ($actual instanceof \BackedEnum) {
                $actual = $actual->value;
            }

            $matched = \is_array($expected) ? \in_array($actual, $expected) : $actual === $expected;
            if (!$matched) {
                return false;
            }
        }

        return true;
    }

    /**
     * Shape a document as this model for an event payload published outside a response,
     * such as from a worker: the model filter, only the model's keys, and datetimes in
     * the same ISO 8601 format the response renders.
     *
     * @return array<string, mixed>
     */
    public function payload(Document $document): array
    {
        $rules = $this->getRules();
        $payload = $this->filter(new Document($document->getArrayCopy()))
            ->only(\array_keys($rules));

        foreach ($rules as $key => $rule) {
            if ($rule['type'] !== self::TYPE_DATETIME || !\array_key_exists($key, $payload)) {
                continue;
            }

            $payload[$key] = $rule['array'] && \is_array($payload[$key])
                ? \array_map(self::formatDatetime(...), $payload[$key])
                : self::formatDatetime($payload[$key]);
        }

        return $payload;
    }

    /**
     * Datetimes created in memory (never read back through the database `datetime` filter)
     * are in the database format `Y-m-d H:i:s.v`. Normalise them to the documented
     * ISO 8601 format with timezone. Values already carrying the `T` separator and
     * empty values are returned unchanged.
     */
    public static function formatDatetime(mixed $value): mixed
    {
        if (!\is_string($value) || $value === '' || ($value[10] ?? '') !== ' ') {
            return $value;
        }

        return DateTime::formatTz($value);
    }

    /**
     * Get Name
     *
     * @return string
     */
    public function getName(): string
    {
        return $this->name;
    }

    /**
     * Get Collection
     *
     * @return string
     */
    public function getType(): string
    {
        return $this->type;
    }

    /**
     * Get Rules
     *
     * @return array
     */
    public function getRules(): array
    {
        return $this->rules;
    }

    /**
     * Add a New Rule
     * If rule is an array of documents with varying models
     *
     * @param string $key
     * @param array $options
     * @return Model
     */
    protected function addRule(string $key, array $options): self
    {
        $this->rules[$key] = array_merge([
            'required' => true,
            'array' => false,
            'description' => '',
            'example' => '',
            'sensitive' => false,
            'credential' => false,
            'readOnly' => false
        ], $options);

        return $this;
    }

    /**
     * Apply rules from a named schema onto this model (used by downstream overlay subclasses).
     */
    protected function applySchema(string $type): void
    {
        $this->applyRules(self::resolve($type)['rules']);
    }

    /**
     * @param array<string, array<string, mixed>> $rules
     */
    private function applyRules(array $rules): void
    {
        foreach ($rules as $key => $rule) {
            if ($rule['defaultNow'] ?? false) {
                unset($rule['defaultNow']);
                $rule['default'] = DateTime::now();
            }

            $this->addRule($key, $rule);
        }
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
        self::loadDirectory(__DIR__ . '/../../../../app/config/models');

        return self::$schemas;
    }

    public static function loadDirectory(string $directory): void
    {
        if (self::$schemas === null) {
            self::allSchemas();
        }

        $basesFile = $directory . '/bases.json';
        if (\is_file($basesFile)) {
            self::loadFile($basesFile, base: true);
        }

        $files = \glob($directory . '/*.json') ?: [];
        \sort($files);
        foreach ($files as $file) {
            $name = \basename($file);
            if ($name === 'bases.json') {
                continue;
            }

            self::loadFile($file);
        }
    }

    public static function loadFile(string $path, bool $base = false): void
    {
        if (self::$schemas === null) {
            self::allSchemas();
        }

        /** @var \stdClass $raw */
        $raw = \json_decode((string) \file_get_contents($path), false, 512, JSON_THROW_ON_ERROR);
        foreach (\get_object_vars($raw->{'$defs'}) as $type => $def) {
            $entry = self::decodeDefinition($def);
            if ($base) {
                self::$bases[$type] = $entry;
            } else {
                self::$schemas[$type] = $entry;
            }
        }
    }

    /**
     * Read a model from its JSON Schema. A property that only has `const` or `enum` is a condition
     * on an attribute, not a rule.
     *
     * @return array<string, mixed>
     */
    private static function decodeDefinition(\stdClass $def): array
    {
        $required = \array_flip($def->required ?? []);
        $rules = [];
        $conditions = [];
        foreach (\get_object_vars($def->properties ?? new \stdClass()) as $key => $property) {
            $isRule = isset($property->type) || isset($property->{'$ref'}) || isset($property->anyOf);
            if ($isRule) {
                $rules[$key] = self::decodeRule($property, isset($required[$key]));
            }
            if (isset($property->const)) {
                $conditions[$key] = $property->const;
            } elseif (!$isRule) {
                $conditions[$key] = $property->enum;
            }
        }

        $entry = [
            'name' => $def->title,
            'public' => $def->{'x-public'} ?? true,
            'any' => $def->additionalProperties ?? false,
            'none' => $def->type === 'null',
            'conditions' => $conditions,
            'rules' => $rules,
        ];
        if (isset($def->allOf)) {
            $entry['extends'] = self::referencedType($def->allOf[0]->{'$ref'});
        }

        return $entry;
    }

    /**
     * @return array<string, mixed>
     */
    private static function decodeRule(\stdClass $property, bool $required): array
    {
        $rule = ['required' => $required];
        foreach (self::KEYWORDS as $keyword => $option) {
            if (\property_exists($property, $keyword)) {
                $rule[$option] = self::decodeValue($property->{$keyword});
            }
        }
        if (isset($property->examples)) {
            $rule['example'] = self::decodeValue($property->examples[0]);
        }

        $value = $property;
        if (isset($property->items)) {
            $rule['array'] = true;
            $value = $property->items;
        }

        $rule['type'] = self::decodeType($value);
        if (isset($value->format) && !isset(self::FORMATS[$value->format])) {
            $rule['format'] = $value->format;
        }
        if (isset($value->enum)) {
            $rule['enum'] = \array_values(\array_filter($value->enum, static fn (mixed $item): bool => $item !== null));
        }
        if (isset($value->{'x-enum-name'})) {
            $rule['enumSDKName'] = $value->{'x-enum-name'};
        }

        return $rule;
    }

    /**
     * The rule type of a value. `null` is left out: a rule that is not required already renders as null.
     *
     * @return string|list<string>
     */
    private static function decodeType(\stdClass $value): string|array
    {
        if (isset($value->{'$ref'})) {
            return self::referencedType($value->{'$ref'});
        }

        if (isset($value->anyOf)) {
            $types = [];
            foreach ($value->anyOf as $option) {
                if (isset($option->{'$ref'})) {
                    $types[] = self::referencedType($option->{'$ref'});
                }
            }

            return \count($types) === 1 ? $types[0] : $types;
        }

        if (isset($value->enum)) {
            return self::TYPE_ENUM;
        }

        $type = \is_array($value->type) ? $value->type[0] : $value->type;

        return self::FORMATS[$value->format ?? ''] ?? self::TYPES[$type] ?? $type;
    }

    /**
     * `compute.json#/$defs/deployment` is the model `deployment`: a type is unique across the files.
     */
    private static function referencedType(string $reference): string
    {
        return \substr($reference, \strrpos($reference, '/') + 1);
    }

    /**
     * Objects become arrays, except empty ones, which would otherwise render as a list.
     */
    private static function decodeValue(mixed $value): mixed
    {
        if ($value instanceof \stdClass) {
            $value = \get_object_vars($value);
            if ($value === []) {
                return new \stdClass();
            }
        }

        return \is_array($value) ? \array_map(self::decodeValue(...), $value) : $value;
    }

    /**
     * @return array<string, mixed>
     */
    private static function resolve(string $type): array
    {
        $schemas = self::allSchemas();
        $schema = $schemas[$type] ?? self::$bases[$type];

        if (isset($schema['extends'])) {
            $parent = self::resolve($schema['extends']);
            $schema['rules'] = \array_merge($parent['rules'], $schema['rules']);
            $schema['conditions'] = \array_merge($parent['conditions'], $schema['conditions']);
        }

        return $schema;
    }

    /**
     * @return array
     */
    public function getRequired(): array
    {
        $list = [];

        foreach ($this->rules as $key => $rule) {
            // A hidden rule is left out of the schema, so it cannot be required by it either.
            if (($rule['required'] ?? false) && !($rule['hidden'] ?? false)) {
                $list[] = $key;
            }
        }

        return $list;
    }

    /**
     * Is None
     *
     * Use to check if response is empty
     *
     * @return bool
     */
    public function isNone(): bool
    {
        return $this->none;
    }

    /**
     * Is Any
     *
     * Use to check if response is a wildcard
     *
     * @return bool
     */
    public function isAny(): bool
    {
        return $this->any;
    }

    /**
     * Is Public
     *
     * Should this model be publicly available in docs and spec files?
     *
     * @return bool
     */
    public function isPublic(): bool
    {
        return $this->public;
    }
}
