<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;
use Utopia\Database\Validator\Queries\Base as Queries;
use Utopia\Database\Validator\Query\Cursor;
use Utopia\Database\Validator\Query\Filter;
use Utopia\Database\Validator\Query\Limit;
use Utopia\Database\Validator\Query\Offset;
use Utopia\Database\Validator\Query\Order;
use Utopia\Query\Schema\ColumnType;

/**
 * Queries for a list held in a StaticList. It has no collection to read the queryable
 * attributes from, so each list declares them in attributes(); the same list defines
 * the in-memory collection, which keeps the two in step.
 */
abstract class StaticQueries extends Queries
{
    public function __construct()
    {
        $attributes = [Attribute::string(key: '$id', size: 128), ...static::attributes()];

        parent::__construct([
            new Limit(),
            new Offset(),
            new Cursor(),
            new Filter(
                attributes: $attributes,
                idAttributeType: ColumnType::String->value,
                maxValuesCount: APP_DATABASE_QUERY_MAX_VALUES,
            ),
            new Order($attributes),
        ]);
    }

    /**
     * @return list<Attribute>
     */
    abstract public static function attributes(): array;
}
