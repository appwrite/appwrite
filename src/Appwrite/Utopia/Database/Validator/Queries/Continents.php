<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Continents extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'name',
        'code',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'code', size: 8),
        ];
    }
}
