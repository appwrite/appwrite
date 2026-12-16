<?php

declare(strict_types=1);

namespace Utopia\Query\Tests\E2E;

use ArrayIterator;
use BackedEnum;
use PHPUnit\Framework\Attributes\Depends;
use PHPUnit\Framework\Attributes\PreserveGlobalState;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use ReflectionClass;
use ReflectionEnum;
use ReflectionMethod;
use RuntimeException;
use stdClass;
use Throwable;
use Utopia\Query;
use Utopia\Query\AST;
use Utopia\Query\Builder;
use Utopia\Query\Builder\ClickHouse\Format;
use Utopia\Query\StringLiteral;
use Utopia\Query\Tokenizer\Token;
use Utopia\Query\Tokenizer\Tokenizer;
use Utopia\Query\Tokenizer\TokenType;

final class QueryTypesIntegrationTest extends IntegrationTestCase
{
    private static string|false $original;

    public static function setUpBeforeClass(): void
    {
        // PHP registers the types at module startup. Give PHPUnit's isolated
        // process the opposite selection without changing the parent's classes.
        self::$original = getenv('_APP_EXTENSION_LIBRARIES');
        $libraries = array_diff(array_map(trim(...), explode(',', (string) self::$original)), ['', 'query-types']);
        if (!new ReflectionEnum(StringLiteral::class)->isInternal()) {
            $libraries[] = 'query-types';
        }
        self::assertTrue(putenv('_APP_EXTENSION_LIBRARIES=' . implode(',', $libraries)));
    }

    public static function tearDownAfterClass(): void
    {
        putenv(self::$original === false ? '_APP_EXTENSION_LIBRARIES' : '_APP_EXTENSION_LIBRARIES=' . self::$original);
    }

    /** @return array{bool, array<mixed>, array<mixed>, array<mixed>} */
    #[RunInSeparateProcess]
    #[PreserveGlobalState(false)]
    public function testIsolatedQueryTypes(): array
    {
        self::assertTrue(new ReflectionClass(Query\NativeQuery::class)->isInternal());
        $internal = new ReflectionEnum(StringLiteral::class)->isInternal();
        return [$internal, self::queryTypes($internal), self::literals(), self::formats()];
    }

    /** @param array{bool, array<mixed>, array<mixed>, array<mixed>} $other */
    #[Depends('testIsolatedQueryTypes')]
    public function testPhpAndExtensionAgree(array $other): void
    {
        [$isolated, $cases, $literals, $formats] = $other;
        self::assertTrue(new ReflectionClass(Query\NativeQuery::class)->isInternal());
        $internal = new ReflectionEnum(StringLiteral::class)->isInternal();
        self::assertNotSame($isolated, $internal, 'Expected one native and one PHP implementation');
        self::assertSame($cases, self::queryTypes($internal));
        self::assertSame($literals, self::literals());
        self::assertSame($formats, self::formats());
    }

    /** @return array<mixed> */
    private static function queryTypes(bool $internal): array
    {
        $results = [];
        $methods = [
            Query\Method::class => ['isFilter', 'isSpatial', 'isVector', 'isJson', 'isNested', 'isAggregate', 'isJoinCondition', 'isJoin', 'sqlFunction'],
            Query\Builder\Case\Operator::class => ['sqlOperator'],
            Query\Builder\LockMode::class => ['toSql'],
            Query\Builder\VectorMetric::class => ['toOperator'],
            Query\Schema\ClickHouse\Engine::class => ['requiresOrderBy'],
            Query\Schema\ForeignKeyAction::class => ['toSql'],
        ];
        $enums = [
            ...array_keys($methods),
            Format::class,
            Query\Builder\Case\Kind::class,
            Query\Builder\ClickHouse\AsofOperator::class,
            Query\Builder\JoinType::class,
            Query\Builder\MongoDB\Operation::class,
            Query\Builder\MongoDB\PipelineStage::class,
            Query\Builder\MongoDB\UpdateOperator::class,
            Query\Builder\UnionType::class,
            Query\CursorDirection::class,
            Query\Hook\Join\Placement::class,
            Query\NullsPosition::class,
            Query\OrderDirection::class,
            Query\Schema\ClickHouse\IndexAlgorithm::class,
            Query\Schema\ColumnType::class,
            Query\Schema\IndexType::class,
            Query\Schema\Order::class,
            Query\Schema\ParameterDirection::class,
            Query\Schema\PartitionType::class,
            Query\Schema\TriggerEvent::class,
            Query\Schema\TriggerTiming::class,
            TokenType::class,
        ];
        foreach ($enums as $enum) {
            self::assertSame($internal, new ReflectionEnum($enum)->isInternal(), $enum);
            foreach ($enum::cases() as $case) {
                $value = $case instanceof BackedEnum ? $case->value : null;
                if ($value !== null) {
                    self::assertSame($case, $enum::from($value));
                    self::assertSame($case, $enum::tryFrom($value));
                }
                $answers = [];
                foreach ($methods[$enum] ?? [] as $method) {
                    $answers[$method] = new ReflectionMethod($case, $method)->invoke($case);
                }
                $results[$enum][$case->name] = [$value, serialize($case), $answers];
            }
        }

        foreach ([Query\Exception::class, Query\Exception\ValidationException::class, Query\Exception\UnsupportedException::class] as $exception) {
            $results[$exception] = self::exceptions($exception, $internal);
        }

        foreach ([
            AST\Expression::class,
            AST\Visitor::class,
            Query\Hook::class,
            Query\Hook\Attribute::class,
            Query\Hook\Filter::class,
            Query\Hook\Join\Filter::class,
            Query\Hook\Write::class,
        ] as $interface) {
            $reflection = new ReflectionClass($interface);
            self::assertTrue($reflection->isInterface());
            self::assertSame($internal, $reflection->isInternal(), $interface);
            $signatures = [$reflection->getInterfaceNames()];
            foreach ($reflection->getMethods() as $method) {
                $parameters = [];
                foreach ($method->getParameters() as $parameter) {
                    $parameters[] = [
                        $parameter->getName(),
                        (string) $parameter->getType(),
                        $parameter->isOptional(),
                        $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null,
                    ];
                }
                $signatures[] = [$method->getName(), (string) $method->getReturnType(), $parameters];
            }
            $results[$interface] = $signatures;
        }

        $column = new AST\Reference\Column('id');
        $literal = new AST\Literal(42);
        $select = new AST\Statement\Select([$column]);
        $window = new AST\Specification\Window();
        $builder = new Builder\MySQL();
        $records = [
            new AST\Call\Func('COUNT', [$column]),
            new AST\Expression\Cast($column, 'DECIMAL(10, 2)'),
            new Query\Schema\CheckConstraint('positive', 'x > 0'),
            $column,
            $literal,
            $window,
            new AST\Definition\Cte('recent', $select),
            new AST\Definition\Window('w', $window),
            new AST\Expression\Aliased($column, 'a'),
            new AST\Expression\Between($column, $literal, $literal),
            new AST\Expression\Binary($column, '=', $literal),
            new AST\Expression\CaseWhen($column, $literal),
            new AST\Expression\Conditional(null, []),
            new AST\Expression\Exists($select),
            new AST\Expression\Subquery($select),
            new AST\Expression\Unary('-', $literal),
            new AST\Expression\Window($column, specification: $window),
            new AST\Placeholder('?'),
            new AST\Raw('1'),
            new AST\Reference\Table('t', schema: 's'),
            new AST\Star(),
            new AST\SubquerySource($select, 't'),
            new Builder\Binding(['key' => null]),
            new Builder\Case\WhenClause(Builder\Case\Kind::Raw, null, null, 3, 'yes'),
            new Builder\Condition('ok'),
            new Builder\CteClause('cte', 'SELECT 1', [], false),
            new Builder\ExistsSubquery($builder, false),
            new Builder\LateralJoin($builder, 'j', Builder\JoinType::Left),
            new Builder\MergeClause('insert', true),
            new Builder\MongoDB\UpdateOperation(Builder\MongoDB\UpdateOperator::Set, ['x' => 1]),
            new Builder\ParsedQuery(distinct: true, offset: 2),
            new Builder\PostgreSQL\DeleteUsing('t'),
            new Builder\PostgreSQL\MergeTarget('t'),
            new Builder\PostgreSQL\UpdateFrom('t'),
            new Builder\SubSelect($builder, 's'),
            new Builder\UnionClause(Builder\UnionType::Union, 'SELECT 1', []),
            new Builder\WhereInSubquery('id', $builder, true),
            new Builder\WindowDefinition('a', null, []),
            new Builder\WindowSelect('COUNT', 'n', [], null),
            new Token(position: -1, value: "\0\xff", type: TokenType::Identifier),
            new Query\Schema\RenameColumn(to: 'new', from: 'old'),
            new Query\Builder\JoinOn(operator: '=', right: 'b.id', left: 'a.id'),
            new Query\Builder\ColumnPredicate(right: 'end', left: 'start', operator: '<'),
        ];
        foreach ($records as $record) {
            $class = new ReflectionClass($record);
            self::assertSame($internal, $class->isInternal(), $class->name);
            self::assertTrue($class->isReadOnly());
            $shape = [];
            $shape['final'] = $class->isFinal();
            $shape['interfaces'] = $class->getInterfaceNames();
            foreach ($class->getProperties() as $property) {
                self::assertTrue($property->isPromoted());
                $shape['properties'][] = [$property->name, (string) $property->getType(), $property->getModifiers()];
            }
            foreach ($class->getMethod('__construct')->getParameters() as $parameter) {
                self::assertTrue($parameter->isPromoted());
                $shape['arguments'][] = [
                    $parameter->name,
                    (string) $parameter->getType(),
                    $parameter->isOptional(),
                    $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null,
                ];
            }
            $copy = clone $record;
            if (isset($copy->subquery) && $copy->subquery instanceof Builder) {
                self::assertSame($builder, $copy->subquery);
                $fields = (array) $copy;
                unset($fields['subquery']);
                $shape['clone'] = serialize($fields);
            } else {
                $shape['clone'] = serialize($copy);
            }
            $results[$class->name] = $shape;
        }
        foreach (['', "a\0b", "bad\xff", '42', 'a;b'] as $bad) {
            foreach ([
                static fn (): \Utopia\Query\AST\Call\Func => new AST\Call\Func($bad),
                static fn (): \Utopia\Query\AST\Expression\Cast => new AST\Expression\Cast($column, $bad),
                static fn (): \Utopia\Query\Schema\CheckConstraint => new Query\Schema\CheckConstraint($bad, 'x > 0'),
            ] as $construct) {
                try {
                    $construct();
                    self::fail('Invalid constructor argument was accepted');
                } catch (Query\Exception\ValidationException $error) {
                    $results['validation'][] = $error->getMessage();
                }
            }
        }
        $results[Token::class]['tokens'] = self::tokens();

        return $results;
    }

    /**
     * @param class-string<Query\Exception> $exception
     * @return array<mixed>
     */
    private static function exceptions(string $exception, bool $internal): array
    {
        $class = new ReflectionClass($exception);
        self::assertSame($internal, $class->isInternal(), $exception);
        $results = ['parent' => get_parent_class($exception)];
        foreach ($class->getMethod('__construct')->getParameters() as $parameter) {
            $results['parameters'][] = [
                $parameter->name,
                (string) $parameter->getType(),
                $parameter->isOptional(),
                $parameter->isDefaultValueAvailable() ? $parameter->getDefaultValue() : null,
            ];
        }
        $previous = new \Error('root cause');
        foreach ([0, PHP_INT_MIN, PHP_INT_MAX, '42', ' -2.7 ', '+2e3', '.1', '123x', '', "1\0", "\xff"] as $code) {
            try {
                throw new $exception(previous: $previous, code: $code, message: "x\0\xff");
            } catch (Query\Exception $error) {
                self::assertSame($previous, $error->getPrevious());
                $results['codes'][] = [$error::class, $error->getCode(), $error->getMessage()];
            }
        }
        $default = new $exception('default');
        $results['default'] = [$default->getCode(), $default->getPrevious()];
        foreach ([[], [[]], ['msg', []], ['msg', 0, new stdClass()]] as $arguments) {
            try {
                $class->newInstanceArgs($arguments);
                self::fail('Invalid exception arguments were accepted');
            } catch (\TypeError $error) {
                $results['invalid'][] = $error::class;
            }
        }

        return $results;
    }

    /** @return array<mixed> */
    private static function tokens(): array
    {
        $results = [];
        $token = new Token(position: -1, value: "\0\xff", type: TokenType::Identifier);
        try {
            $token->__construct(TokenType::Eof, '', 0);
            self::fail('A token cannot be initialized twice');
        } catch (\Error $error) {
            $results['reinitialize'] = [$error::class, $error->getMessage()];
        }
        $child = new readonly class (TokenType::String, 'abc', 7) extends Token {};
        $results['subclass'] = [$child->type->name, $child->value, $child->position];

        // A token crosses the boundary twice. The tokenizer constructs it and
        // filter() reads its enum case back after PHP serialization.
        $tokens = new Tokenizer()->tokenize("SELECT 'é', 42 /* comment */ FROM t");
        $restored = unserialize(serialize($tokens), ['allowed_classes' => [Token::class, TokenType::class]]);
        if (!is_array($restored)) {
            self::fail('Token stream did not round-trip as an array');
        }
        foreach ($restored as $index => $token) {
            if (!$token instanceof Token) {
                self::fail('Token stream contained a non-token');
            }
            self::assertSame($tokens[$index]->type, $token->type);
            self::assertSame($tokens[$index]->value, $token->value);
            self::assertSame($tokens[$index]->position, $token->position);
        }
        self::assertSame(serialize($tokens), serialize($restored));
        $results['roundTrip'] = [serialize($tokens), serialize(Tokenizer::filter($restored))];

        return $results;
    }

    /** @return array<mixed> */
    private static function literals(): array
    {
        $results = [];
        foreach (StringLiteral::cases() as $rules) {
            $results[$rules->name]['properties'] = [$rules->escapePrefix(), $rules->escapesInPlainLiteral(), serialize($rules)];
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
                    $results[$rules->name][$method][] = [bin2hex($input), $result];
                }
            }
        }

        return $results;
    }

    /** @return array<mixed> */
    private static function formats(): array
    {
        $results = [];
        $serialize = new ReflectionMethod(Format::class, 'serialize');
        foreach ($serialize->getParameters() as $parameter) {
            $results['parameters'][] = [$parameter->name, (string) $parameter->getType(), $parameter->isOptional()];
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
                    $results[$format->name][] = bin2hex($format->serialize(rows: $input, columns: $columns));
                }
            }
            foreach ([['a' => "\xff"], ['a' => "À/\u{2028}\n\t"], ['a' => 1, 'b' => [1]], ['a' => new stdClass()], ['a' => new class () {
                public function __toString(): string
                {
                    return "a\tb";
                }
            }]] as $row) {
                try {
                    $results[$format->name][] = bin2hex($format->serialize([$row]));
                } catch (Throwable $e) {
                    $results[$format->name][] = [$e::class, $e->getMessage(), $e->getCode()];
                }
            }
            $throwing = static function () {
                yield ['a' => 1];
                throw new RuntimeException('iteration stopped');
            };
            try {
                $format->serialize($throwing());
            } catch (Throwable $e) {
                $results[$format->name][] = [$e::class, $e->getMessage()];
            }
        }

        return $results;
    }
}
