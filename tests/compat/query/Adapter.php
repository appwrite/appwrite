<?php

namespace Tests\Compat\Query;

use Tests\Compat\Fault;
use Utopia\Query\Exception\ValidationException;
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
        $benchmarks = [];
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
