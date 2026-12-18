<?php

namespace Appwrite\GraphQL\Types;

use GraphQL\Language\AST\Node;
use GraphQL\Language\AST\StringValueNode;

// https://github.com/webonyx/graphql-php/issues/129#issuecomment-309366803
class Assoc extends Json
{
    public string $name = 'Assoc';
    public ?string $description = 'The `Assoc` scalar type represents associative array values.';

    public function serialize($value)
    {
        if (\is_string($value)) {
            return $value;
        }

        return \json_encode($value);
    }

    public function parseValue($value)
    {
        if (\is_array($value)) {
            return $value;
        }

        // A variable of `{}` reaches here as an object, which json_decode() would reject.
        if ($value instanceof \stdClass) {
            return self::fromObject($value);
        }

        return \json_decode($value, true);
    }

    /**
     * The object as an array, keeping the objects inside it that are empty, so `{"nested": {}}`
     * stays an object when it is sent on as JSON.
     *
     * @return array<string, mixed>
     */
    private static function fromObject(\stdClass $object): array
    {
        $array = [];
        foreach (\get_object_vars($object) as $key => $item) {
            $array[$key] = $item instanceof \stdClass && \get_object_vars($item) !== []
                ? self::fromObject($item)
                : $item;
        }

        return $array;
    }

    public function parseLiteral(Node $valueNode, ?array $variables = null)
    {
        if ($valueNode instanceof StringValueNode) {
            return \json_decode($valueNode->value, true);
        }

        return parent::parseLiteral($valueNode, $variables);
    }
}
