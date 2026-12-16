<?php

namespace Tests\Compat\Query;

use Tests\Compat\Fault;
use Utopia\Query\Builder\ClickHouse\Format;
use Utopia\Query\Exception;
use Utopia\Query\Exception\ValidationException;
use Utopia\Query\Method;
use Utopia\Query\StringLiteral;

final class Adapter implements \Tests\Compat\Adapter, \Tests\Compat\Benchmarks
{
    private static function rules(string $name): StringLiteral
    {
        foreach (StringLiteral::cases() as $rules) {
            if ($rules->name === $name) {
                return $rules;
            }
        }
        throw new Fault("unknown literal rules {$name}");
    }

    public function operations(): array
    {
        return [
            'exception.code' => static fn (array $args) => (new Exception('test', $args['code']))->getCode(),
            'format.serialize' => static fn (array $args) => Format::from($args['format'])->serialize($args['rows'], $args['columns'] ?? null),
            'method.describe' => static function (array $args): array {
                $method = Method::from($args['value']);
                return [
                    'isFilter' => $method->isFilter(),
                    'isSpatial' => $method->isSpatial(),
                    'isVector' => $method->isVector(),
                    'isJson' => $method->isJson(),
                    'isNested' => $method->isNested(),
                    'isAggregate' => $method->isAggregate(),
                    'isJoinCondition' => $method->isJoinCondition(),
                    'isJoin' => $method->isJoin(),
                    'sqlFunction' => $method->sqlFunction(),
                ];
            },
            'literal.quote' => static fn (array $args) => self::rules($args['rules'])->quote($args['input']),
            'literal.unquote' => static fn (array $args) => self::rules($args['rules'])->unquote($args['input']),
        ];
    }

    public function benchmarks(): array
    {
        $rules = StringLiteral::Extended;
        $value = "O'Brien\\notes";
        $quoted = "E'O''Brien\\\\notes'";
        $cases = [
            'literal_quote' => ['Quote a PostgreSQL literal', static fn () => $rules->quote($value), $quoted],
            'literal_unquote' => ['Read a PostgreSQL literal', static fn () => $rules->unquote($quoted), $value],
            'literal_invalid' => ['Reject a malformed literal', static function () use ($rules) {
                try {
                    return $rules->unquote("'unfinished");
                } catch (ValidationException $error) {
                    return $error->getMessage();
                }
            }, 'Malformed string literal'],
        ];
        $methods = Method::cases();
        $benchmarks = [
            'classify_method' => ['Classify every query method', static fn () => static function () use ($methods) {
                foreach ($methods as $method) {
                    $method->isFilter();
                    $method->isJoin();
                    $method->isAggregate();
                }
            }],
            'sql_function' => ['Look up every query SQL function', static fn () => static function () use ($methods) {
                foreach ($methods as $method) {
                    $method->sqlFunction();
                }
            }],
        ];
        foreach (Format::cases() as $format) {
            foreach ([1, 50] as $size) {
                $rows = array_fill(0, $size, ['name' => "a\tb", 'n' => 7, 'flag' => false]);
                $unit = $size === 1 ? 'row' : 'rows';
                $benchmarks[$format->name . '_' . $size] = [
                    "Serialize {$size} {$unit} as {$format->name}",
                    static fn () => static fn () => $format->serialize($rows),
                ];
            }
        }
        foreach ($cases as $name => [$description, $run, $expected]) {
            $benchmarks[$name] = [$description, static function () use ($run, $expected) {
                if ($run() !== $expected) {
                    throw new Fault('Unexpected literal result');
                }
                return $run;
            }];
        }
        return $benchmarks;
    }
}
