<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class Languages extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'name',
        'code',
        'nativeName',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'name', size: 128),
            Attribute::string(key: 'code', size: 8),
            Attribute::string(key: 'nativeName', size: 128),
        ];
    }
}
