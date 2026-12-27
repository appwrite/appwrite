<?php

namespace Appwrite\Utopia\Database\Validator\Queries;

use Utopia\Database\Attribute;

class LocaleCodes extends StaticQueries
{
    public const array ALLOWED_ATTRIBUTES = [
        'code',
        'name',
    ];

    /**
     * @return list<Attribute>
     */
    public static function attributes(): array
    {
        return [
            Attribute::string(key: 'code', size: 16),
            Attribute::string(key: 'name', size: 128),
        ];
    }
}
