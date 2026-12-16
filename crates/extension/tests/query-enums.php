<?php

declare(strict_types=1);

use Utopia\Query\Builder\ClickHouse\Format;
use Utopia\Query\StringLiteral;

$src = __DIR__ . '/../../../packages/query/src';
require_once $src . '/Exception.php';
require_once $src . '/Exception/ValidationException.php';
if (!enum_exists(StringLiteral::class, false)) {
    require_once $src . '/StringLiteral.php';
}
$enabled = in_array('query-enums', explode(',', (string) getenv('_APP_EXTENSION_LIBRARIES')), true);
if ((new ReflectionEnum(StringLiteral::class))->isInternal() !== $enabled) {
    throw new RuntimeException('Unexpected StringLiteral implementation');
}

$methods = [
    Utopia\Query\Method::class => ['isFilter', 'isSpatial', 'isVector', 'isJson', 'isNested', 'isAggregate', 'isJoinCondition', 'isJoin', 'sqlFunction'],
    Utopia\Query\Builder\Case\Operator::class => ['sqlOperator'],
    Utopia\Query\Builder\LockMode::class => ['toSql'],
    Utopia\Query\Builder\VectorMetric::class => ['toOperator'],
    Utopia\Query\Schema\ClickHouse\Engine::class => ['requiresOrderBy'],
    Utopia\Query\Schema\ForeignKeyAction::class => ['toSql'],
];
$enums = [
    ...array_keys($methods),
    Format::class,
    Utopia\Query\Builder\Case\Kind::class,
    Utopia\Query\Builder\ClickHouse\AsofOperator::class,
    Utopia\Query\Builder\JoinType::class,
    Utopia\Query\Builder\MongoDB\Operation::class,
    Utopia\Query\Builder\MongoDB\PipelineStage::class,
    Utopia\Query\Builder\MongoDB\UpdateOperator::class,
    Utopia\Query\Builder\UnionType::class,
    Utopia\Query\CursorDirection::class,
    Utopia\Query\Hook\Join\Placement::class,
    Utopia\Query\NullsPosition::class,
    Utopia\Query\OrderDirection::class,
    Utopia\Query\Schema\ClickHouse\IndexAlgorithm::class,
    Utopia\Query\Schema\ColumnType::class,
    Utopia\Query\Schema\IndexType::class,
    Utopia\Query\Schema\Order::class,
    Utopia\Query\Schema\ParameterDirection::class,
    Utopia\Query\Schema\PartitionType::class,
    Utopia\Query\Schema\TriggerEvent::class,
    Utopia\Query\Schema\TriggerTiming::class,
    Utopia\Query\Tokenizer\TokenType::class,
];
foreach ($enums as $enum) {
    if (!enum_exists($enum, false)) {
        require_once $src . '/' . str_replace('\\', '/', substr($enum, strlen('Utopia\\Query\\'))) . '.php';
    }
    if ((new ReflectionEnum($enum))->isInternal() !== $enabled) {
        throw new RuntimeException("Unexpected implementation of {$enum}");
    }
    foreach ($enum::cases() as $case) {
        $value = $case instanceof BackedEnum ? $case->value : null;
        if ($value !== null && ($enum::from($value) !== $case || $enum::tryFrom($value) !== $case)) {
            throw new RuntimeException("Unexpected lookup result for {$enum}");
        }
        $answers = [];
        foreach ($methods[$enum] ?? [] as $method) {
            $answers[$method] = $case->$method();
        }
        echo json_encode([$enum, $case->name, $value, serialize($case), $answers], JSON_THROW_ON_ERROR), "\n";
    }
}

foreach (StringLiteral::cases() as $rules) {
    echo json_encode([$rules->name, $rules->escapePrefix(), $rules->escapesInPlainLiteral(), serialize($rules)], JSON_THROW_ON_ERROR), "\n";
    $inputs = ['', "a'b", "\\", "a\\b", "é", "é\\", "\0", "\xff", "''", "'a''b'", "E'\\u00e9'", "e'\\U0001F642'", "E'\\uD800'", "E'\\400'", "'\\x41'", "'\\'"];
    for ($i = 0; $i <= 255; ++$i) {
        $inputs[] = chr($i) . "\\";
        $inputs[] = "'\\" . chr($i) . "'";
    }
    foreach ($inputs as $input) {
        foreach (['quote', 'unquote'] as $method) {
            try {
                $output = $rules->$method($input);
                $result = ['ok', bin2hex($output)];
            } catch (Throwable $e) {
                $result = [$e::class, $e->getMessage()];
            }
            echo json_encode([$rules->name, $method, bin2hex($input), $result], JSON_THROW_ON_ERROR), "\n";
        }
    }
}

$serialize = new ReflectionMethod(Format::class, 'serialize');
foreach ($serialize->getParameters() as $parameter) {
    echo json_encode([$parameter->name, (string) $parameter->getType(), $parameter->isOptional()], JSON_THROW_ON_ERROR), "\n";
}
foreach (Format::cases() as $format) {
    $rows = [['a' => "é\t\\\n", 'b' => 3], ['b' => null, 'a' => false], ['a' => 2.5]];
    foreach ([null, ['b', 'a', 'missing'], ['a', 'a'], []] as $columns) {
        $generator = static function () use ($rows) {
            foreach ($rows as $row) {
                yield 0 => $row;
            }
        };
        foreach ([$rows, $generator(), new ArrayIterator($rows), []] as $input) {
            echo bin2hex($format->serialize(rows: $input, columns: $columns)), "\n";
        }
    }
    foreach ([['a' => "\xff"], ['a' => "À/\u{2028}\n\t"], ['a' => 1, 'b' => [1]], [new stdClass()], [new class () {
        public function __toString(): string
        {
            return "a\tb";
        }
    }]] as $row) {
        try {
            echo bin2hex($format->serialize([$row])), "\n";
        } catch (Throwable $e) {
            echo json_encode([$e::class, $e->getMessage(), $e->getCode()], JSON_THROW_ON_ERROR), "\n";
        }
    }
    $throwing = static function () {
        yield ['a' => 1];
        throw new RuntimeException('iteration stopped');
    };
    try {
        $format->serialize($throwing());
    } catch (Throwable $e) {
        echo json_encode([$e::class, $e->getMessage()], JSON_THROW_ON_ERROR), "\n";
    }
}
