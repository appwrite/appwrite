<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Scopes extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'description',
        'category',
        'deprecated',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'description', size: 2048),
            Attribute::string(key: 'category', size: 128),
            Attribute::boolean(key: 'deprecated'),
        ];
    }
}
