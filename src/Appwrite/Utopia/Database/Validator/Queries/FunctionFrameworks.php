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
 * The queries a list of function frameworks takes. Frameworks are configuration, not a
 * collection of a database, so what can be queried is declared here.
 */
class FunctionFrameworks extends Queries
{
    public const array ALLOWED_ATTRIBUTES = [
        'key',
        'name',
        'runtimes',
    ];

    public function __construct()
    {
        $attributes = [Attribute::string(key: '$id', size: 128), ...self::attributes()];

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
     * What a framework can be queried by besides its `$id`, which is its key: also the
     * attributes of the collection the frameworks are listed from.
     *
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'key', size: 128),
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'runtimes', size: 128, array: true),
        ];
    }
}
