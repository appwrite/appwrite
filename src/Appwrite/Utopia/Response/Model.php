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
        $this->public = $schema['public'] ?? true;
        $this->any = $schema['any'] ?? false;
        $this->none = $schema['none'] ?? false;
        $this->conditions = $schema['conditions'] ?? [];

        $this->applyRules($schema['rules'] ?? []);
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
        $this->applyRules(self::resolve($type)['rules'] ?? []);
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
            if ($name === 'bases.json' || $name === 'lists.json') {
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
        foreach (\get_object_vars($raw) as $type => $def) {
            /** @var array<string, mixed> $entry */
            $entry = self::decodeDefinition($def);
            if ($base) {
                self::$bases[$type] = $entry;
            } else {
                self::$schemas[$type] = $entry;
            }
        }
    }

    /**
     * @return array<string, mixed>
     */
    private static function decodeDefinition(mixed $def): array
    {
        /** @var array<string, mixed> $entry */
        $entry = self::toArray($def);
        if ($def instanceof \stdClass && isset($def->rules) && $def->rules instanceof \stdClass) {
            foreach (\get_object_vars($def->rules) as $key => $rule) {
                if (!$rule instanceof \stdClass) {
                    continue;
                }

                foreach (['default', 'example'] as $field) {
                    if (\property_exists($rule, $field)) {
                        $entry['rules'][$key][$field] = self::toArray($rule->{$field}, preserveEmptyObject: true);
                    }
                }
            }
        }

        return $entry;
    }

    private static function toArray(mixed $value, bool $preserveEmptyObject = false): mixed
    {
        if ($value instanceof \stdClass) {
            $vars = \get_object_vars($value);
            if ($vars === [] && $preserveEmptyObject) {
                return new \stdClass();
            }

            return \array_map(static fn (mixed $v): mixed => self::toArray($v, $preserveEmptyObject), $vars);
        }

        if (\is_array($value)) {
            return \array_map(static fn (mixed $v): mixed => self::toArray($v, $preserveEmptyObject), $value);
        }

        return $value;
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
            $schema['rules'] = \array_merge($parent['rules'] ?? [], $schema['rules'] ?? []);
            $schema['conditions'] = \array_merge($parent['conditions'] ?? [], $schema['conditions'] ?? []);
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
